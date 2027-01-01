//! Host-owned checked idempotency and explicit reconciliation. No HTTP,
//! automatic retry, persistent global latch, or new .abs syntax.
use super::{
    ReservationCommand, ReservationEvaluation, ReservationEvaluationError, ReservationEvaluator,
};
use absoluta_core::{
    RuntimeLimits,
    backend_control::{CancellationToken, ControlExit},
};
use absoluta_postgres_port::{
    ConnectionPort, FixtureConfig, FixtureScope, IdempotencyRequest, TransactionFailure,
    TransactionResult, idempotency_wire::Frame,
};
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdempotencyError {
    WritesBlocked,
    InvalidKey,
    Conflict,
    Control(ControlExit),
    Evaluation(ReservationEvaluationError),
    NotCommitted(TransactionFailure),
    CommitUnknown(TransactionFailure),
    InconsistentResolution,
    ReconciliationUnresolved,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReceiptLookup {
    Missing,
    Replay(ReservationEvaluation),
    Conflict,
}

struct Pending {
    key: i64,
    command: ReservationCommand,
    expected: ReservationEvaluation,
}

/// One scope, one supervised slot, a local uncertainty latch. A fresh process
/// must explicitly supply a known key and command to query the durable result.
/// No claim of a global latch or exactly-once across arbitrary restores.
pub struct IdempotentReservationProbe<'a> {
    evaluator: ReservationEvaluator<'a>,
    port: ConnectionPort,
    config: FixtureConfig,
    scope: FixtureScope,
    blocked: bool,
    pending: Option<Pending>,
}

impl<'a> IdempotentReservationProbe<'a> {
    pub fn new(
        evaluator: ReservationEvaluator<'a>,
        port: ConnectionPort,
        config: FixtureConfig,
        scope: FixtureScope,
    ) -> Self {
        Self {
            evaluator,
            port,
            config,
            scope,
            blocked: false,
            pending: None,
        }
    }

    pub fn writes_blocked(&self) -> bool {
        self.blocked
    }

    fn check(
        key: i64,
        token: &CancellationToken,
        deadline: Instant,
    ) -> Result<Instant, IdempotencyError> {
        if key <= 0 {
            return Err(IdempotencyError::InvalidKey);
        }
        let deadline = ConnectionPort::transaction_deadline(deadline);
        if token.is_cancelled() {
            return Err(IdempotencyError::Control(ControlExit::Cancelled));
        }
        if Instant::now() >= deadline {
            return Err(IdempotencyError::Control(ControlExit::DeadlineExceeded));
        }
        Ok(deadline)
    }

    pub fn execute(
        &mut self,
        key: i64,
        command: ReservationCommand,
        runtime: RuntimeLimits,
        token: &CancellationToken,
        deadline: Instant,
    ) -> Result<ReservationEvaluation, IdempotencyError> {
        if self.blocked {
            return Err(IdempotencyError::WritesBlocked);
        }
        let deadline = Self::check(key, token, deadline)?;
        let evaluator = &self.evaluator;
        let scope = self.scope;
        let mut proposed = None;
        let mut replay = None;
        let mut error = None;
        let resolution = self.port.transact_idempotent_with_cancel(
            IdempotencyRequest {
                config: &self.config,
                scope,
                deadline,
                key,
                command,
                observe_only: false,
            },
            || token.is_cancelled(),
            |initial| match initial {
                Frame::New(snapshot) => {
                    match evaluator.evaluate(&snapshot, command, runtime, token, deadline) {
                        Ok(result) => {
                            proposed = Some(result.clone());
                            Some(Frame::Stage(result))
                        }
                        Err(reason) => {
                            error = Some(IdempotencyError::Evaluation(reason));
                            None
                        }
                    }
                }
                Frame::Replay(receipt) => {
                    if let ReservationEvaluation::Candidate(snapshot) = &receipt
                        && (snapshot.scope != scope
                            || snapshot.available().is_err()
                            || snapshot.holds.len()
                                > runtime.max_list_items.min(runtime.max_total_list_items))
                    {
                        error = Some(IdempotencyError::InconsistentResolution);
                    } else {
                        replay = Some(receipt);
                    }
                    None
                }
                Frame::Conflict => {
                    error = Some(IdempotencyError::Conflict);
                    None
                }
                Frame::Stage(_) => {
                    error = Some(IdempotencyError::InconsistentResolution);
                    None
                }
            },
            |staged| matches!(staged, Frame::Stage(_)),
        );
        match resolution {
            TransactionResult::CommitConfirmed => {
                if let Some(receipt) = proposed {
                    return Ok(receipt);
                }
                self.blocked = true;
                Err(IdempotencyError::InconsistentResolution)
            }
            TransactionResult::RollbackConfirmed => {
                if let Some(reason) = error {
                    return Err(reason);
                }
                replay.ok_or(IdempotencyError::InconsistentResolution)
            }
            TransactionResult::NotCommitted(reason) => Err(IdempotencyError::NotCommitted(reason)),
            TransactionResult::CommitUnknown(reason) => {
                self.blocked = true;
                self.pending = proposed.map(|expected| Pending {
                    key,
                    command,
                    expected,
                });
                Err(IdempotencyError::CommitUnknown(reason))
            }
        }
    }

    /// Observe only. No stage is sent; the worker independently refuses stage
    /// on this operation. Return only after rollback, EOF and reaping.
    pub fn lookup(
        &mut self,
        key: i64,
        command: ReservationCommand,
        token: &CancellationToken,
        deadline: Instant,
    ) -> Result<ReceiptLookup, IdempotencyError> {
        let deadline = Self::check(key, token, deadline)?;
        let mut lookup = None;
        let resolution = self.port.transact_idempotent_with_cancel(
            IdempotencyRequest {
                config: &self.config,
                scope: self.scope,
                deadline,
                key,
                command,
                observe_only: true,
            },
            || token.is_cancelled(),
            |initial| {
                lookup = match initial {
                    Frame::New(_) => Some(ReceiptLookup::Missing),
                    Frame::Replay(receipt) => Some(ReceiptLookup::Replay(receipt)),
                    Frame::Conflict => Some(ReceiptLookup::Conflict),
                    Frame::Stage(_) => None,
                };
                None
            },
            |_| false,
        );
        match resolution {
            TransactionResult::RollbackConfirmed => {
                lookup.ok_or(IdempotencyError::InconsistentResolution)
            }
            TransactionResult::NotCommitted(reason) => Err(IdempotencyError::NotCommitted(reason)),
            _ => {
                self.blocked = true;
                Err(IdempotencyError::InconsistentResolution)
            }
        }
    }

    /// Match the exact expected durable receipt, not merely a key, before
    /// unblocking. Missing, conflict, loss of read confirmation and mismatched
    /// history leave the latch closed. No resubmission even after absence.
    pub fn reconcile_pending(
        &mut self,
        token: &CancellationToken,
        deadline: Instant,
    ) -> Result<ReservationEvaluation, IdempotencyError> {
        let Some(pending) = &self.pending else {
            return Err(IdempotencyError::ReconciliationUnresolved);
        };
        let (key, command, expected) = (pending.key, pending.command, pending.expected.clone());
        match self.lookup(key, command, token, deadline)? {
            ReceiptLookup::Replay(receipt) if receipt == expected => {
                self.pending = None;
                self.blocked = false;
                Ok(receipt)
            }
            _ => Err(IdempotencyError::ReconciliationUnresolved),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use absoluta_core::backend_project::ModuleProject;
    use std::{path::PathBuf, time::Duration};
    const SOURCE: &str = include_str!("../../fixtures/stock_reservation_poc.abs");
    fn project() -> ModuleProject {
        ModuleProject::load_with(
            "reservas",
            &["reservar", "cancelar", "disponivel"],
            |name, max| {
                (name == "reservas.abs" && SOURCE.len() <= max).then(|| SOURCE.as_bytes().to_vec())
            },
        )
        .unwrap()
    }
    fn owner<'a>(
        project: &'a ModuleProject,
        scope: FixtureScope,
        worker_env: &str,
    ) -> IdempotentReservationProbe<'a> {
        let worker = PathBuf::from(std::env::var_os(worker_env).expect("trusted fixture worker"));
        IdempotentReservationProbe::new(
            ReservationEvaluator::new(project).unwrap(),
            ConnectionPort::new(worker).unwrap(),
            FixtureConfig::from_fixture_env().unwrap(),
            scope,
        )
    }
    fn deadline() -> Instant {
        Instant::now() + Duration::from_secs(10)
    }
    fn run(
        owner: &mut IdempotentReservationProbe<'_>,
        key: i64,
        command: ReservationCommand,
    ) -> Result<ReservationEvaluation, IdempotencyError> {
        owner.execute(
            key,
            command,
            RuntimeLimits::default(),
            &CancellationToken::new(),
            deadline(),
        )
    }
    fn reserve(id: i64, quantity: i64) -> ReservationCommand {
        ReservationCommand::Reserve { id, quantity }
    }
    #[test]
    #[ignore = "requires disposable journal and normal/lost-ack workers"]
    fn real_idempotent_checked_commit_loss_reconciled_without_duplicate() {
        use super::super::ReservationRejection;
        let p = project();
        let mut loss = owner(&p, FixtureScope::A, "ABS_PG_HOST_IDEM_LOSS_WORKER");
        assert!(matches!(
            run(&mut loss, 11, reserve(1, 7)),
            Err(IdempotencyError::CommitUnknown(_))
        ));
        assert!(loss.writes_blocked());
        assert_eq!(
            run(&mut loss, 12, reserve(2, 1)),
            Err(IdempotencyError::WritesBlocked)
        );
        let original = loss
            .reconcile_pending(&CancellationToken::new(), deadline())
            .unwrap();
        let ReservationEvaluation::Candidate(snapshot) = &original else {
            panic!("expected exact stored success")
        };
        assert_eq!(snapshot.holds.len(), 1);
        assert_eq!(snapshot.available(), Ok(3));
        assert!(!loss.writes_blocked());
        let mut normal = owner(&p, FixtureScope::A, "ABS_PG_HOST_WORKER");
        assert_eq!(run(&mut normal, 11, reserve(1, 7)), Ok(original.clone()));
        assert_eq!(
            run(&mut normal, 11, reserve(1, 8)),
            Err(IdempotencyError::Conflict)
        );
        let failed = ReservationEvaluation::Rejected(ReservationRejection::InsufficientStock);
        assert_eq!(run(&mut normal, 12, reserve(2, 7)), Ok(failed.clone()));
        let ReservationEvaluation::Candidate(cancelled) =
            run(&mut normal, 13, ReservationCommand::Cancel { id: 1 }).unwrap()
        else {
            panic!("expected checked cancellation")
        };
        assert_eq!(cancelled.available(), Ok(10));
        assert_eq!(run(&mut normal, 11, reserve(1, 7)), Ok(original));
        assert_eq!(run(&mut normal, 12, reserve(2, 7)), Ok(failed));
        // Deliberately simulated unresolved pending identity; no real lost
        // commit is claimed for missing/conflict. They must leave writes blocked.
        let mut unresolved = owner(&p, FixtureScope::A, "ABS_PG_HOST_WORKER");
        unresolved.blocked = true;
        unresolved.pending = Some(Pending {
            key: 99,
            command: reserve(9, 3),
            expected: ReservationEvaluation::Rejected(ReservationRejection::InvalidCommand),
        });
        assert_eq!(
            unresolved.reconcile_pending(&CancellationToken::new(), deadline()),
            Err(IdempotencyError::ReconciliationUnresolved)
        );
        assert!(unresolved.writes_blocked());
        unresolved.pending.as_mut().unwrap().key = 11;
        assert_eq!(
            unresolved.reconcile_pending(&CancellationToken::new(), deadline()),
            Err(IdempotencyError::ReconciliationUnresolved)
        );
        assert!(unresolved.writes_blocked());

        // Same key and payload on independent owners. Winner's durable
        // result must be replayed; explicit separate lookup if lock busy.
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
        let outcomes = std::thread::scope(|scope| {
            let handles = [0, 1].map(|_| {
                let barrier = barrier.clone();
                scope.spawn(move || {
                    let p = project();
                    let mut owner = owner(&p, FixtureScope::A, "ABS_PG_HOST_WORKER");
                    barrier.wait();
                    run(&mut owner, 14, reserve(3, 5))
                })
            });
            handles.map(|h| h.join().unwrap())
        });
        let ReceiptLookup::Replay(durable) = normal
            .lookup(14, reserve(3, 5), &CancellationToken::new(), deadline())
            .unwrap()
        else {
            panic!("receipt missing")
        };
        let ReservationEvaluation::Candidate(state) = &durable else {
            panic!("expected success")
        };
        assert_eq!(state.holds.len(), 2);
        assert_eq!(state.available(), Ok(5));
        assert!(outcomes.iter().any(|r| r == &Ok(durable.clone())));
        for observed in outcomes {
            match observed {
                Ok(result) => assert_eq!(result, durable),
                Err(IdempotencyError::NotCommitted(_)) => {}
                other => panic!("unexpected same-key race result: {other:?}"),
            }
        }
        let mut independent = owner(&p, FixtureScope::B, "ABS_PG_HOST_WORKER");
        assert_eq!(
            independent.lookup(11, reserve(1, 7), &CancellationToken::new(), deadline()),
            Ok(ReceiptLookup::Missing)
        );
        assert!(matches!(
            run(&mut independent, 11, reserve(1, 7)),
            Ok(ReservationEvaluation::Candidate(_))
        ));
    }
}
