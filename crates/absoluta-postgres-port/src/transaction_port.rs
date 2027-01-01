//! Host-only coordinator for the experimental direct child. The original
//! deadline bounds all pipe/process waits. Trusted CPU callbacks must be
//! cooperative, bounded and non-panicking; no arbitrary user code or effects.
use super::*;
use crate::transaction_wire::{self as wire, Decision, Resolution};
use std::process::{ChildStdin, ChildStdout};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransactionFailure {
    Connection(CheckOutcome),
    Protocol(WireError),
    StagedMismatch,
    UnconfirmedResolution,
}

#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransactionResult {
    CommitConfirmed,
    RollbackConfirmed,
    /// The host never authorized COMMIT. This does not claim a rollback ACK.
    NotCommitted(TransactionFailure),
    /// COMMIT authorization may have reached the worker. Never retry blindly.
    CommitUnknown(TransactionFailure),
}

pub struct TransactionRequest<'a> {
    pub config: &'a FixtureConfig,
    pub scope: FixtureScope,
    pub limits: SnapshotLimits,
    pub deadline: Instant,
}

enum Action {
    Stage(Vec<ProductRow>),
    Resolve(Decision),
}

enum Event {
    Initial(Vec<ProductRow>),
    Staged(Vec<ProductRow>),
}

pub(super) type TransactionIo = thread::JoinHandle<Result<Resolution, TransactionFailure>>;

fn protocol(error: WireError) -> TransactionFailure {
    TransactionFailure::Protocol(error)
}
fn worker_failed() -> TransactionFailure {
    TransactionFailure::Connection(CheckOutcome::WorkerFailed)
}

struct PipeSession {
    input: ChildStdin,
    output: ChildStdout,
    scope: FixtureScope,
    limits: SnapshotLimits,
    actions: Receiver<Action>,
    events: Sender<Event>,
}

impl PipeSession {
    fn run(mut self) -> Result<Resolution, TransactionFailure> {
        let initial =
            wire::read_initial(&mut self.output, self.scope, self.limits).map_err(protocol)?;
        self.events
            .send(Event::Initial(initial))
            .map_err(|_| worker_failed())?;
        let decision = match self.actions.recv().map_err(|_| worker_failed())? {
            Action::Resolve(Decision::Rollback) => Decision::Rollback,
            Action::Stage(candidate) => {
                wire::write_candidate(&mut self.input, self.scope, self.limits, &candidate)
                    .map_err(protocol)?;
                let staged = wire::read_staged(&mut self.output, self.scope, self.limits)
                    .map_err(protocol)?;
                if staged != candidate {
                    return Err(TransactionFailure::StagedMismatch);
                }
                self.events
                    .send(Event::Staged(staged))
                    .map_err(|_| worker_failed())?;
                match self.actions.recv().map_err(|_| worker_failed())? {
                    Action::Resolve(decision) => decision,
                    Action::Stage(_) => return Err(worker_failed()),
                }
            }
            Action::Resolve(Decision::Commit) => return Err(worker_failed()),
        };
        wire::write_decision(&mut self.input, decision).map_err(protocol)?;
        drop(self.input); // EOF is part of the authorization, not optional.
        wire::read_resolution(&mut self.output).map_err(protocol)
    }
}

impl ConnectionPort {
    /// Share the supervisor's ceiling with cooperative domain work before
    /// opening the child, so callbacks never receive a renewed budget.
    pub fn transaction_deadline(deadline: Instant) -> Instant {
        deadline.min(Instant::now() + MAX_OPERATION)
    }

    /// Open the fixed scope, transform its locked snapshot, verify the exact
    /// staged readback, and authorize COMMIT only at the last host checkpoint.
    /// Returning None from transition or false from authorize requests rollback.
    /// Callbacks are trusted, CPU-only and must honor the original deadline
    /// and cancellation; this does not preempt arbitrary Rust callbacks.
    pub fn transact_with_cancel(
        &mut self,
        request: TransactionRequest<'_>,
        cancelled: impl Fn() -> bool,
        transition: impl FnOnce(Vec<ProductRow>) -> Option<Vec<ProductRow>>,
        authorize: impl FnOnce(Vec<ProductRow>) -> bool,
    ) -> TransactionResult {
        if self.occupied() {
            return TransactionResult::NotCommitted(TransactionFailure::Connection(
                CheckOutcome::CleanupUnconfirmed,
            ));
        }
        let deadline = Self::transaction_deadline(request.deadline);
        if let Some(reason) = stop_reason(deadline, &cancelled) {
            return TransactionResult::NotCommitted(TransactionFailure::Connection(reason));
        }
        let mut command = self.command(request.config, request.scope);
        command
            .env(OPERATION, TRANSACTION)
            .env(ROWS, request.limits.rows().to_string())
            .env(NAME_BYTES, request.limits.name_bytes().to_string())
            .env(TOTAL_BYTES, request.limits.total_bytes().to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(_) => {
                return TransactionResult::NotCommitted(TransactionFailure::Connection(
                    stop_reason(deadline, &cancelled).unwrap_or(CheckOutcome::SpawnFailed),
                ));
            }
        };
        let pipes = child.stdin.take().zip(child.stdout.take());
        self.child = Some(child);
        self.counters.started += 1;
        let Some((input, output)) = pipes else {
            return self.failed_transaction(false, worker_failed());
        };
        let (action_send, action_receive) = mpsc::channel();
        let (event_send, event_receive) = mpsc::channel();
        let session = PipeSession {
            input,
            output,
            scope: request.scope,
            limits: request.limits,
            actions: action_receive,
            events: event_send,
        };
        let io = thread::Builder::new()
            .name("abs-pg-transaction-io".to_owned())
            .spawn(move || session.run());
        match io {
            Ok(handle) => self.transaction_io = Some(handle),
            Err(_) => return self.failed_transaction(false, worker_failed()),
        }

        let mut commit_authorized = false;
        let mut transition = Some(transition);
        let mut authorize = Some(authorize);
        let mut worker_status = None;
        let mut resolution = None;
        let result = loop {
            if let Some(reason) = stop_reason(deadline, &cancelled) {
                break Err(TransactionFailure::Connection(reason));
            }
            if worker_status.is_none() {
                match self.poll_child() {
                    Ok(value) => worker_status = value,
                    Err(()) => break Err(worker_failed()),
                }
            }
            if self
                .transaction_io
                .as_ref()
                .is_some_and(thread::JoinHandle::is_finished)
                && let Some(io) = self.transaction_io.take()
            {
                match io.join() {
                    Ok(Ok(value)) => resolution = Some(value),
                    Ok(Err(error)) => break Err(error),
                    Err(_) => break Err(worker_failed()),
                }
            }
            if let (Some(status), Some(value)) = (worker_status, resolution) {
                if let Some(reason) = stop_reason(deadline, &cancelled) {
                    break Err(TransactionFailure::Connection(reason));
                }
                if !status.success() {
                    break Err(TransactionFailure::Connection(decode(status)));
                }
                break match (commit_authorized, value) {
                    (true, Resolution::Committed) => Ok(TransactionResult::CommitConfirmed),
                    (false, Resolution::RolledBack) => Ok(TransactionResult::RollbackConfirmed),
                    _ => Err(TransactionFailure::UnconfirmedResolution),
                };
            }
            match event_receive.try_recv() {
                Ok(Event::Initial(rows)) => {
                    let Some(next) = transition.take() else {
                        break Err(worker_failed());
                    };
                    if worker_status.is_some() {
                        break Err(worker_failed());
                    }
                    let action = match next(rows) {
                        Some(candidate) => Action::Stage(candidate),
                        None => Action::Resolve(Decision::Rollback),
                    };
                    if let Some(reason) = stop_reason(deadline, &cancelled) {
                        break Err(TransactionFailure::Connection(reason));
                    }
                    if action_send.send(action).is_err() {
                        break Err(worker_failed());
                    }
                }
                Ok(Event::Staged(rows)) => {
                    let Some(check) = authorize.take() else {
                        break Err(worker_failed());
                    };
                    if worker_status.is_some() {
                        break Err(worker_failed());
                    }
                    let approved = check(rows);
                    if let Some(reason) = stop_reason(deadline, &cancelled) {
                        break Err(TransactionFailure::Connection(reason));
                    }
                    // Once a positive authorization is enqueued, even loss
                    // of the IPC result cannot prove the DB did not commit.
                    commit_authorized = approved;
                    let decision = if approved {
                        Decision::Commit
                    } else {
                        Decision::Rollback
                    };
                    if action_send.send(Action::Resolve(decision)).is_err() {
                        break Err(worker_failed());
                    }
                }
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => {}
            }
            thread::sleep(POLL.min(deadline.saturating_duration_since(Instant::now())));
        };
        // Unblock the I/O thread if it is waiting for a host action, before
        // killing/reaping and joining. Keep the common slot on uncertain cleanup.
        drop(action_send);
        match result {
            Ok(value) => value,
            Err(error) => self.failed_transaction(commit_authorized, error),
        }
    }

    fn failed_transaction(
        &mut self,
        commit_authorized: bool,
        failure: TransactionFailure,
    ) -> TransactionResult {
        let failure = if self.recover() {
            failure
        } else {
            TransactionFailure::Connection(CheckOutcome::CleanupUnconfirmed)
        };
        if commit_authorized {
            TransactionResult::CommitUnknown(failure)
        } else {
            TransactionResult::NotCommitted(failure)
        }
    }
}
