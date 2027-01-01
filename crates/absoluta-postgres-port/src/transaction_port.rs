//! Host-only coordinator for the experimental direct child. The original
//! deadline bounds all pipe/process waits. Trusted CPU callbacks must be
//! cooperative, bounded and non-panicking; no arbitrary user code or effects.
use super::*;
use crate::idempotency_wire as iw;
use crate::reservation::ReservationSnapshot;
use crate::reservation_receipt::ReservationCommand;
use crate::reservation_wire as rw;
use crate::transaction_wire::{self as wire, Decision, Resolution};
use std::process::Command;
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

/// Exact same direct-child supervision for both closed fixture protocols.
pub struct ReservationRequest<'a> {
    pub config: &'a FixtureConfig,
    pub scope: FixtureScope,
    pub deadline: Instant,
}

pub struct IdempotencyRequest<'a> {
    pub config: &'a FixtureConfig,
    pub scope: FixtureScope,
    pub deadline: Instant,
    pub key: i64,
    pub command: ReservationCommand,
    pub observe_only: bool,
}

trait Protocol: Send + 'static {
    type Snapshot: Send + PartialEq + 'static;
    fn configure(&self, command: &mut Command);
    fn initial(&self, output: &mut ChildStdout) -> Result<Self::Snapshot, WireError>;
    fn candidate(&self, input: &mut ChildStdin, snapshot: &Self::Snapshot)
    -> Result<(), WireError>;
    fn staged(&self, output: &mut ChildStdout) -> Result<Self::Snapshot, WireError>;
    fn decision(&self, input: &mut ChildStdin, decision: Decision) -> Result<(), WireError>;
    fn resolution(&self, output: &mut ChildStdout) -> Result<Resolution, WireError>;
}

struct ProductProtocol {
    scope: FixtureScope,
    limits: SnapshotLimits,
}
impl Protocol for ProductProtocol {
    type Snapshot = Vec<ProductRow>;
    fn configure(&self, command: &mut Command) {
        command
            .env(OPERATION, TRANSACTION)
            .env(ROWS, self.limits.rows().to_string())
            .env(NAME_BYTES, self.limits.name_bytes().to_string())
            .env(TOTAL_BYTES, self.limits.total_bytes().to_string());
    }
    fn initial(&self, output: &mut ChildStdout) -> Result<Self::Snapshot, WireError> {
        wire::read_initial(output, self.scope, self.limits)
    }
    fn candidate(
        &self,
        input: &mut ChildStdin,
        snapshot: &Self::Snapshot,
    ) -> Result<(), WireError> {
        wire::write_candidate(input, self.scope, self.limits, snapshot)
    }
    fn staged(&self, output: &mut ChildStdout) -> Result<Self::Snapshot, WireError> {
        wire::read_staged(output, self.scope, self.limits)
    }
    fn decision(&self, input: &mut ChildStdin, decision: Decision) -> Result<(), WireError> {
        wire::write_decision(input, decision)
    }
    fn resolution(&self, output: &mut ChildStdout) -> Result<Resolution, WireError> {
        wire::read_resolution(output)
    }
}

struct ReservationProtocol {
    scope: FixtureScope,
}
impl Protocol for ReservationProtocol {
    type Snapshot = ReservationSnapshot;
    fn configure(&self, command: &mut Command) {
        command.env(OPERATION, RESERVATION_TRANSACTION);
    }
    fn initial(&self, output: &mut ChildStdout) -> Result<Self::Snapshot, WireError> {
        rw::read_initial(output, self.scope)
    }
    fn candidate(
        &self,
        input: &mut ChildStdin,
        snapshot: &Self::Snapshot,
    ) -> Result<(), WireError> {
        rw::write_candidate(input, self.scope, snapshot)
    }
    fn staged(&self, output: &mut ChildStdout) -> Result<Self::Snapshot, WireError> {
        rw::read_staged(output, self.scope)
    }
    fn decision(&self, input: &mut ChildStdin, decision: Decision) -> Result<(), WireError> {
        rw::write_decision(input, decision)
    }
    fn resolution(&self, output: &mut ChildStdout) -> Result<Resolution, WireError> {
        rw::read_resolution(output)
    }
}

struct IdempotencyProtocol {
    scope: FixtureScope,
    key: i64,
    command: ReservationCommand,
    observe_only: bool,
}
impl Protocol for IdempotencyProtocol {
    type Snapshot = iw::Frame;
    fn configure(&self, child: &mut Command) {
        let (kind, id, quantity) = match self.command {
            ReservationCommand::Reserve { id, quantity } => ("reserve", id, quantity),
            ReservationCommand::Cancel { id } => ("cancel", id, 0),
        };
        child
            .env(
                OPERATION,
                if self.observe_only {
                    IDEM_LOOKUP
                } else {
                    IDEM_TRANSACTION
                },
            )
            .env(REQUEST_KEY, self.key.to_string())
            .env(REQUEST_KIND, kind)
            .env(REQUEST_ID, id.to_string())
            .env(REQUEST_QUANTITY, quantity.to_string());
    }
    fn initial(&self, output: &mut ChildStdout) -> Result<Self::Snapshot, WireError> {
        iw::read_initial(output, self.scope)
    }
    fn candidate(&self, input: &mut ChildStdin, frame: &Self::Snapshot) -> Result<(), WireError> {
        if self.observe_only {
            return Err(WireError::InvalidFrame);
        }
        iw::write_candidate(input, self.scope, frame)
    }
    fn staged(&self, output: &mut ChildStdout) -> Result<Self::Snapshot, WireError> {
        iw::read_staged(output, self.scope)
    }
    fn decision(&self, input: &mut ChildStdin, decision: Decision) -> Result<(), WireError> {
        if self.observe_only && decision == Decision::Commit {
            return Err(WireError::InvalidFrame);
        }
        iw::write_decision(input, decision)
    }
    fn resolution(&self, output: &mut ChildStdout) -> Result<Resolution, WireError> {
        iw::read_resolution(output)
    }
}

struct SessionRequest<'a, P> {
    config: &'a FixtureConfig,
    scope: FixtureScope,
    deadline: Instant,
    protocol: P,
}

enum Action<S> {
    Stage(S),
    Resolve(Decision),
}

enum Event<S> {
    Initial(S),
    Staged(S),
}

pub(super) type TransactionIo = thread::JoinHandle<Result<Resolution, TransactionFailure>>;

fn protocol(error: WireError) -> TransactionFailure {
    TransactionFailure::Protocol(error)
}
fn worker_failed() -> TransactionFailure {
    TransactionFailure::Connection(CheckOutcome::WorkerFailed)
}

struct PipeSession<P: Protocol> {
    input: ChildStdin,
    output: ChildStdout,
    protocol: P,
    actions: Receiver<Action<P::Snapshot>>,
    events: Sender<Event<P::Snapshot>>,
}

impl<P: Protocol> PipeSession<P> {
    fn run(mut self) -> Result<Resolution, TransactionFailure> {
        let initial = self.protocol.initial(&mut self.output).map_err(protocol)?;
        self.events
            .send(Event::Initial(initial))
            .map_err(|_| worker_failed())?;
        let decision = match self.actions.recv().map_err(|_| worker_failed())? {
            Action::Resolve(Decision::Rollback) => Decision::Rollback,
            Action::Stage(candidate) => {
                self.protocol
                    .candidate(&mut self.input, &candidate)
                    .map_err(protocol)?;
                let staged = self.protocol.staged(&mut self.output).map_err(protocol)?;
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
        self.protocol
            .decision(&mut self.input, decision)
            .map_err(protocol)?;
        drop(self.input); // EOF is part of the authorization, not optional.
        self.protocol.resolution(&mut self.output).map_err(protocol)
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
        self.transact_protocol(
            SessionRequest {
                config: request.config,
                scope: request.scope,
                deadline: request.deadline,
                protocol: ProductProtocol {
                    scope: request.scope,
                    limits: request.limits,
                },
            },
            cancelled,
            transition,
            authorize,
        )
    }

    /// Same slot/deadline/EOF/acknowledgement discipline as product
    /// transactions. Only the closed reservation snapshot is exchanged.
    pub fn transact_reservation_with_cancel(
        &mut self,
        request: ReservationRequest<'_>,
        cancelled: impl Fn() -> bool,
        transition: impl FnOnce(ReservationSnapshot) -> Option<ReservationSnapshot>,
        authorize: impl FnOnce(ReservationSnapshot) -> bool,
    ) -> TransactionResult {
        self.transact_protocol(
            SessionRequest {
                config: request.config,
                scope: request.scope,
                deadline: request.deadline,
                protocol: ReservationProtocol {
                    scope: request.scope,
                },
            },
            cancelled,
            transition,
            authorize,
        )
    }

    pub fn transact_idempotent_with_cancel(
        &mut self,
        request: IdempotencyRequest<'_>,
        cancelled: impl Fn() -> bool,
        transition: impl FnOnce(iw::Frame) -> Option<iw::Frame>,
        authorize: impl FnOnce(iw::Frame) -> bool,
    ) -> TransactionResult {
        if request.key <= 0 {
            return TransactionResult::NotCommitted(TransactionFailure::Connection(
                CheckOutcome::InvalidConfiguration,
            ));
        }
        self.transact_protocol(
            SessionRequest {
                config: request.config,
                scope: request.scope,
                deadline: request.deadline,
                protocol: IdempotencyProtocol {
                    scope: request.scope,
                    key: request.key,
                    command: request.command,
                    observe_only: request.observe_only,
                },
            },
            cancelled,
            transition,
            authorize,
        )
    }

    fn transact_protocol<P: Protocol>(
        &mut self,
        request: SessionRequest<'_, P>,
        cancelled: impl Fn() -> bool,
        transition: impl FnOnce(P::Snapshot) -> Option<P::Snapshot>,
        authorize: impl FnOnce(P::Snapshot) -> bool,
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
        request.protocol.configure(&mut command);
        command.stdin(Stdio::piped()).stdout(Stdio::piped());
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
            protocol: request.protocol,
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
