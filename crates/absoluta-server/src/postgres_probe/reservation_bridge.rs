//! Host-only checked reservation transaction composition. Not a public HTTP
//! route, not a new language effect, and not yet durable idempotency.
use super::{
    ReservationCommand, ReservationEvaluation, ReservationEvaluationError, ReservationEvaluator,
};
use absoluta_core::{
    RuntimeLimits,
    backend_control::{CancellationToken, ControlExit},
};
use absoluta_postgres_port::{
    ConnectionPort, FixtureConfig, FixtureScope, ReservationRequest, TransactionFailure,
    TransactionResult,
};
use std::cell::Cell;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReservationBridgeError {
    WritesBlocked,
    Control(ControlExit),
    Evaluation(ReservationEvaluationError),
    NotCommitted(TransactionFailure),
    CommitUnknown(TransactionFailure),
    InconsistentResolution,
}

/// Owns the one scope and the same supervised process slot for its lifetime.
/// Unknown commit latches writes; only the subsequent explicit reconciliation
/// protocol may resolve that state. No automatic retry or fallback.
pub struct ReservationProbe<'a> {
    evaluator: ReservationEvaluator<'a>,
    port: ConnectionPort,
    config: FixtureConfig,
    scope: FixtureScope,
    writes_blocked: bool,
}

impl<'a> ReservationProbe<'a> {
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
            writes_blocked: false,
        }
    }

    pub fn writes_blocked(&self) -> bool {
        self.writes_blocked
    }

    pub fn execute(
        &mut self,
        command: ReservationCommand,
        runtime: RuntimeLimits,
        token: &CancellationToken,
        deadline: Instant,
    ) -> Result<ReservationEvaluation, ReservationBridgeError> {
        if self.writes_blocked {
            return Err(ReservationBridgeError::WritesBlocked);
        }
        let deadline = ConnectionPort::transaction_deadline(deadline);
        if token.is_cancelled() {
            return Err(ReservationBridgeError::Control(ControlExit::Cancelled));
        }
        if Instant::now() >= deadline {
            return Err(ReservationBridgeError::Control(
                ControlExit::DeadlineExceeded,
            ));
        }
        let evaluator = &self.evaluator;
        let scope = self.scope;
        let error = Cell::new(None);
        let mut reply = None;
        let mut has_candidate = false;
        let resolution = self.port.transact_reservation_with_cancel(
            ReservationRequest {
                config: &self.config,
                scope,
                deadline,
            },
            || token.is_cancelled(),
            |initial| {
                if initial.scope != scope {
                    error.set(Some(ReservationBridgeError::InconsistentResolution));
                    return None;
                }
                match evaluator.evaluate(&initial, command, runtime, token, deadline) {
                    Ok(evaluated) => {
                        let candidate = match &evaluated {
                            ReservationEvaluation::Candidate(next) => Some(next.clone()),
                            ReservationEvaluation::Rejected(_) => None,
                        };
                        has_candidate = candidate.is_some();
                        reply = Some(evaluated);
                        candidate
                    }
                    Err(reason) => {
                        error.set(Some(ReservationBridgeError::Evaluation(reason)));
                        None
                    }
                }
            },
            |staged| {
                // Supervisor already compared staged and candidate byte-for-
                // byte in typed form; independently validate stored bounds.
                if staged.scope != scope || staged.available().is_err() {
                    error.set(Some(ReservationBridgeError::InconsistentResolution));
                    false
                } else {
                    true
                }
            },
        );
        match resolution {
            TransactionResult::CommitConfirmed if has_candidate && error.get().is_none() => {
                reply.ok_or(ReservationBridgeError::InconsistentResolution)
            }
            TransactionResult::RollbackConfirmed => {
                if let Some(reason) = error.get() {
                    return Err(reason);
                }
                if has_candidate {
                    Err(ReservationBridgeError::InconsistentResolution)
                } else {
                    reply.ok_or(ReservationBridgeError::InconsistentResolution)
                }
            }
            TransactionResult::NotCommitted(reason) => {
                Err(ReservationBridgeError::NotCommitted(reason))
            }
            TransactionResult::CommitUnknown(reason) => {
                self.writes_blocked = true;
                Err(ReservationBridgeError::CommitUnknown(reason))
            }
            TransactionResult::CommitConfirmed => {
                self.writes_blocked = true;
                Err(ReservationBridgeError::InconsistentResolution)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::postgres_probe::ReservationRejection;
    use absoluta_core::backend_project::ModuleProject;
    use std::path::PathBuf;
    use std::sync::{Arc, Barrier};
    use std::time::Duration;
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
    fn owner(project: &ModuleProject, scope: FixtureScope) -> ReservationProbe<'_> {
        let config = FixtureConfig::from_fixture_env().unwrap();
        let worker =
            PathBuf::from(std::env::var_os("ABS_PG_HOST_WORKER").expect("trusted fixture worker"));
        ReservationProbe::new(
            ReservationEvaluator::new(project).unwrap(),
            ConnectionPort::new(worker).unwrap(),
            config,
            scope,
        )
    }
    fn run(
        owner: &mut ReservationProbe<'_>,
        command: ReservationCommand,
    ) -> Result<ReservationEvaluation, ReservationBridgeError> {
        owner.execute(
            command,
            RuntimeLimits::default(),
            &CancellationToken::new(),
            Instant::now() + Duration::from_secs(10),
        )
    }
    fn approved(result: Result<ReservationEvaluation, ReservationBridgeError>) -> bool {
        matches!(result, Ok(ReservationEvaluation::Candidate(_)))
    }

    #[test]
    #[ignore = "requires disposable real PostgreSQL reservation fixture"]
    fn real_checked_reservation_two_owners_cancel_and_reopen() {
        // Dedicated fixture, run once per profile with explicit test cleanup
        // by the operator outside this host-only bridge.
        let attempts = [
            ReservationCommand::Reserve {
                id: 101,
                quantity: 7,
            },
            ReservationCommand::Reserve {
                id: 102,
                quantity: 7,
            },
        ];
        let barrier = Arc::new(Barrier::new(2));
        let outcomes = std::thread::scope(|scope| {
            let handles = attempts.map(|command| {
                let barrier = barrier.clone();
                scope.spawn(move || {
                    let p = project();
                    let mut owner = owner(&p, FixtureScope::A);
                    barrier.wait();
                    run(&mut owner, command)
                })
            });
            handles.map(|h| h.join().unwrap())
        });
        assert_eq!(
            outcomes
                .iter()
                .filter(|r| matches!(r, Ok(ReservationEvaluation::Candidate(_))))
                .count(),
            1
        );
        let winner = if matches!(outcomes[0], Ok(ReservationEvaluation::Candidate(_))) {
            0
        } else {
            1
        };
        let loser = 1 - winner;
        let p = project();
        let mut reopened = owner(&p, FixtureScope::A);
        match &outcomes[loser] {
            Ok(ReservationEvaluation::Rejected(ReservationRejection::InsufficientStock)) => {}
            Err(ReservationBridgeError::NotCommitted(_)) => {
                // A separate caller decision after a known non-commit; this
                // is not an automatic retry in the owner.
                assert_eq!(
                    run(&mut reopened, attempts[loser]),
                    Ok(ReservationEvaluation::Rejected(
                        ReservationRejection::InsufficientStock
                    ))
                );
            }
            other => panic!("unexpected competing transaction outcome: {other:?}"),
        }
        let mut b = owner(&p, FixtureScope::B);
        let ReservationEvaluation::Candidate(other) = run(
            &mut b,
            ReservationCommand::Reserve {
                id: 101,
                quantity: 7,
            },
        )
        .unwrap() else {
            panic!("B must be independent");
        };
        assert_eq!(other.available(), Ok(13));
        let id = 101 + winner as i64;
        let cancel = ReservationCommand::Cancel { id };
        let barrier = Arc::new(Barrier::new(2));
        let cancelled = std::thread::scope(|scope| {
            let handles = [0, 1].map(|_| {
                let barrier = barrier.clone();
                scope.spawn(move || {
                    let p = project();
                    let mut owner = owner(&p, FixtureScope::A);
                    barrier.wait();
                    run(&mut owner, cancel)
                })
            });
            handles.map(|h| h.join().unwrap())
        });
        assert_eq!(
            cancelled
                .iter()
                .filter(|r| matches!(r, Ok(ReservationEvaluation::Candidate(_))))
                .count(),
            1
        );
        for result in cancelled {
            match result {
                Ok(ReservationEvaluation::Candidate(state)) => {
                    assert_eq!(state.total, 10);
                    assert_eq!(state.available(), Ok(10));
                    assert!(!state.holds[0].active);
                }
                Ok(ReservationEvaluation::Rejected(ReservationRejection::AlreadyCancelled))
                | Err(ReservationBridgeError::NotCommitted(_)) => {}
                other => panic!("unexpected cancellation outcome: {other:?}"),
            }
        }
        assert_eq!(
            run(&mut reopened, cancel),
            Ok(ReservationEvaluation::Rejected(
                ReservationRejection::AlreadyCancelled
            ))
        );
        let ReservationEvaluation::Candidate(full) = run(
            &mut reopened,
            ReservationCommand::Reserve {
                id: 103,
                quantity: 10,
            },
        )
        .unwrap() else {
            panic!("exact stock must remain");
        };
        assert_eq!(full.total, 10);
        assert_eq!(full.available(), Ok(0));
        assert_eq!(full.holds.len(), 2);
        assert!(approved(run(
            &mut reopened,
            ReservationCommand::Cancel { id: 103 }
        )));
        assert!(approved(run(
            &mut b,
            ReservationCommand::Cancel { id: 101 }
        )));
    }
}
