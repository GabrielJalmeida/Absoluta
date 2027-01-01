//! End-to-end synthetic transaction worker tests on Linux and Windows.
use absoluta_postgres_port::reservation::{Hold, ReservationSnapshot};
use absoluta_postgres_port::snapshot::{ProductRow, SnapshotLimits};
use absoluta_postgres_port::{
    CheckOutcome, ConnectionPort, FixtureConfig, FixtureScope, PortCounters, ReservationRequest,
    TransactionFailure, TransactionRequest, TransactionResult,
};
use std::cell::Cell;
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn port() -> ConnectionPort {
    ConnectionPort::new(PathBuf::from(env!("CARGO_BIN_EXE_abs-pg-tx-test-worker"))).unwrap()
}

fn request(config: &FixtureConfig, deadline: Instant) -> TransactionRequest<'_> {
    TransactionRequest {
        config,
        scope: FixtureScope::A,
        limits: SnapshotLimits::default(),
        deadline,
    }
}

fn config(mode: u16) -> FixtureConfig {
    FixtureConfig::new(mode, "synthetic-only".to_owned()).unwrap()
}

fn later() -> Instant {
    Instant::now() + Duration::from_secs(5)
}

fn reaped(port: &ConnectionPort, count: u64) {
    assert!(!port.occupied());
    assert_eq!(
        port.counters(),
        PortCounters {
            started: count,
            reaped: count
        }
    );
}

fn transform(mut rows: Vec<ProductRow>) -> Option<Vec<ProductRow>> {
    assert_eq!(rows[0].quantity, 4);
    assert_eq!(rows[0].name.len(), 256 * 1024);
    rows[0].quantity = 6;
    Some(rows)
}

#[test]
fn full_duplex_large_frames_commit_and_reuse_shared_slot() {
    let mut p = port();
    let result = p.transact_with_cancel(
        request(&config(1), later()),
        || false,
        transform,
        |rows| rows[0].quantity == 6,
    );
    assert_eq!(result, TransactionResult::CommitConfirmed);
    reaped(&p, 1);
    assert_eq!(
        p.check_with_cancel(&config(1), FixtureScope::A, later(), || false),
        CheckOutcome::Ready
    );
    reaped(&p, 2);
}

#[test]
fn early_and_staged_rollback_require_terminal_acknowledgement() {
    let mut p = port();
    assert_eq!(
        p.transact_with_cancel(
            request(&config(1), later()),
            || false,
            |_| None,
            |_| panic!("no stage")
        ),
        TransactionResult::RollbackConfirmed
    );
    assert_eq!(
        p.transact_with_cancel(request(&config(1), later()), || false, transform, |_| false),
        TransactionResult::RollbackConfirmed
    );
    assert!(matches!(
        p.transact_with_cancel(request(&config(3), later()), || false, transform, |_| false),
        TransactionResult::NotCommitted(_)
    ));
    reaped(&p, 3);
}

#[test]
fn mismatched_readback_never_authorizes_commit() {
    let mut p = port();
    assert_eq!(
        p.transact_with_cancel(
            request(&config(2), later()),
            || false,
            transform,
            |_| panic!("mismatch")
        ),
        TransactionResult::NotCommitted(TransactionFailure::StagedMismatch)
    );
    reaped(&p, 1);
}

#[test]
fn commit_without_exact_ack_and_clean_exit_is_never_confirmed() {
    let mut p = port();
    for mode in [3, 5, 6, 7] {
        assert!(matches!(
            p.transact_with_cancel(
                request(&config(mode), later()),
                || false,
                transform,
                |_| true
            ),
            TransactionResult::CommitUnknown(_)
        ));
    }
    reaped(&p, 4);
}

#[test]
fn deadline_after_authorization_is_unknown_and_reaps_worker() {
    let mut p = port();
    let start = Instant::now();
    let result = p.transact_with_cancel(
        request(&config(4), start + Duration::from_secs(3)),
        || false,
        transform,
        |_| true,
    );
    assert_eq!(
        result,
        TransactionResult::CommitUnknown(TransactionFailure::Connection(
            CheckOutcome::DeadlineExceeded
        ))
    );
    assert!(start.elapsed() < Duration::from_secs(6));
    reaped(&p, 1);
}

#[test]
fn cancelled_before_authorization_never_commits_and_preflight_never_spawns() {
    let mut p = port();
    let cancelled = Cell::new(false);
    let result = p.transact_with_cancel(
        request(&config(1), later()),
        || cancelled.get(),
        transform,
        |_| {
            cancelled.set(true);
            true
        },
    );
    assert_eq!(
        result,
        TransactionResult::NotCommitted(TransactionFailure::Connection(CheckOutcome::Cancelled))
    );
    reaped(&p, 1);
    assert_eq!(
        p.transact_with_cancel(
            request(&config(1), later()),
            || true,
            |_| panic!("no start"),
            |_| panic!("no stage")
        ),
        TransactionResult::NotCommitted(TransactionFailure::Connection(CheckOutcome::Cancelled))
    );
    reaped(&p, 1);
}

fn reservation_request(config: &FixtureConfig, deadline: Instant) -> ReservationRequest<'_> {
    ReservationRequest {
        config,
        scope: FixtureScope::A,
        deadline,
    }
}

fn reservation_transform(mut state: ReservationSnapshot) -> Option<ReservationSnapshot> {
    assert_eq!(state.total, 10);
    state.holds.push(Hold {
        id: 1,
        ordinal: 0,
        quantity: 4,
        active: true,
    });
    Some(state)
}

#[test]
fn reservation_commit_rollback_and_shared_slot() {
    let mut p = port();
    assert_eq!(
        p.transact_reservation_with_cancel(
            reservation_request(&config(1), later()),
            || false,
            reservation_transform,
            |s| s.available() == Ok(6)
        ),
        TransactionResult::CommitConfirmed
    );
    assert_eq!(
        p.transact_reservation_with_cancel(
            reservation_request(&config(1), later()),
            || false,
            |_| None,
            |_| panic!("no stage")
        ),
        TransactionResult::RollbackConfirmed
    );
    assert_eq!(
        p.transact_reservation_with_cancel(
            reservation_request(&config(1), later()),
            || false,
            reservation_transform,
            |_| false
        ),
        TransactionResult::RollbackConfirmed
    );
    assert_eq!(
        p.transact_with_cancel(request(&config(1), later()), || false, transform, |_| true),
        TransactionResult::CommitConfirmed
    );
    reaped(&p, 4);
}

#[test]
fn reservation_mismatched_stage_and_loss_never_report_success() {
    let mut p = port();
    assert_eq!(
        p.transact_reservation_with_cancel(
            reservation_request(&config(2), later()),
            || false,
            reservation_transform,
            |_| panic!("no authorize")
        ),
        TransactionResult::NotCommitted(TransactionFailure::StagedMismatch)
    );
    for mode in [3, 5, 6, 7] {
        assert!(matches!(
            p.transact_reservation_with_cancel(
                reservation_request(&config(mode), later()),
                || false,
                reservation_transform,
                |_| true
            ),
            TransactionResult::CommitUnknown(_)
        ));
    }
    reaped(&p, 5);
}

#[test]
fn reservation_original_deadline_and_cancellation() {
    let mut p = port();
    let cancel = Cell::new(false);
    assert_eq!(
        p.transact_reservation_with_cancel(
            reservation_request(&config(1), later()),
            || cancel.get(),
            reservation_transform,
            |_| {
                cancel.set(true);
                true
            }
        ),
        TransactionResult::NotCommitted(TransactionFailure::Connection(CheckOutcome::Cancelled))
    );
    assert!(matches!(
        p.transact_reservation_with_cancel(
            reservation_request(&config(4), Instant::now() + Duration::from_secs(3)),
            || false,
            reservation_transform,
            |_| true
        ),
        TransactionResult::CommitUnknown(TransactionFailure::Connection(
            CheckOutcome::DeadlineExceeded
        ))
    ));
    reaped(&p, 2);
}
