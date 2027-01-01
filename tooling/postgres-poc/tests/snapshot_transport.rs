//! Test the closed snapshot IPC across a real subprocess (no PostgreSQL).
use absoluta_postgres_port::snapshot::SnapshotLimits;
use absoluta_postgres_port::snapshot_wire::WireError;
use absoluta_postgres_port::{
    CheckOutcome, ConnectionPort, FixtureConfig, FixtureScope, PortCounters, ReadError,
};
use std::cell::Cell;
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn port() -> ConnectionPort {
    ConnectionPort::new(PathBuf::from(env!("CARGO_BIN_EXE_abs-pg-wire-test-worker"))).unwrap()
}

fn config(mode: u16) -> FixtureConfig {
    FixtureConfig::new(mode, "synthetic-only".to_owned()).unwrap()
}

fn later() -> Instant {
    Instant::now() + Duration::from_secs(5)
}

fn reaped(p: &ConnectionPort, count: u64) {
    assert_eq!(
        p.counters(),
        PortCounters {
            started: count,
            reaped: count
        }
    );
    assert!(!p.occupied());
}

#[test]
fn large_frame_is_drained_while_worker_is_alive_and_slot_is_reusable() {
    let mut p = port();
    let rows = p
        .read_with_cancel(
            &config(1),
            FixtureScope::B,
            SnapshotLimits::default(),
            later(),
            || false,
        )
        .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, i64::MAX);
    assert_eq!(rows[0].ordinal, 7);
    assert_eq!(rows[0].quantity, i64::MAX);
    assert_eq!(rows[0].name, "x".repeat(256 * 1024));
    reaped(&p, 1);
    assert_eq!(
        p.check_with_cancel(&config(1), FixtureScope::A, later(), || false),
        CheckOutcome::Ready
    );
    reaped(&p, 2);
}

#[test]
fn malformed_wrong_scope_trailing_and_oversized_frames_fail_closed() {
    let mut p = port();
    for (mode, error) in [
        (2, WireError::InvalidFrame),
        (3, WireError::ScopeMismatch),
        (4, WireError::InvalidFrame),
        (5, WireError::RowLimit),
    ] {
        assert_eq!(
            p.read_with_cancel(
                &config(mode),
                FixtureScope::A,
                SnapshotLimits::default(),
                later(),
                || false
            ),
            Err(ReadError::Protocol(error))
        );
        reaped(&p, u64::from(mode - 1));
    }
}

#[test]
fn valid_frame_with_nonzero_exit_is_never_success() {
    let mut p = port();
    assert_eq!(
        p.read_with_cancel(
            &config(6),
            FixtureScope::B,
            SnapshotLimits::default(),
            later(),
            || false
        ),
        Err(ReadError::Connection(CheckOutcome::DatabaseUnavailable))
    );
    reaped(&p, 1);
}

#[test]
fn deadline_kills_partial_and_complete_but_unclosed_frames() {
    let mut p = port();
    for (i, mode) in [7, 8].into_iter().enumerate() {
        let started = Instant::now();
        assert_eq!(
            p.read_with_cancel(
                &config(mode),
                FixtureScope::A,
                SnapshotLimits::default(),
                started + Duration::from_secs(2),
                || false
            ),
            Err(ReadError::Connection(CheckOutcome::DeadlineExceeded))
        );
        assert!(started.elapsed() < Duration::from_secs(5));
        reaped(&p, (i + 1) as u64);
    }
    assert_eq!(
        p.check_with_cancel(&config(1), FixtureScope::A, later(), || false),
        CheckOutcome::Ready
    );
    reaped(&p, 3);
}

#[test]
fn cancellation_and_expired_preflight_do_not_admit_another_child() {
    let mut p = port();
    assert_eq!(
        p.read_with_cancel(
            &config(1),
            FixtureScope::A,
            SnapshotLimits::default(),
            Instant::now(),
            || false
        ),
        Err(ReadError::Connection(CheckOutcome::DeadlineExceeded))
    );
    assert_eq!(
        p.read_with_cancel(
            &config(1),
            FixtureScope::A,
            SnapshotLimits::default(),
            later(),
            || true
        ),
        Err(ReadError::Connection(CheckOutcome::Cancelled))
    );
    reaped(&p, 0);
    let polls = Cell::new(0);
    assert_eq!(
        p.read_with_cancel(
            &config(7),
            FixtureScope::B,
            SnapshotLimits::default(),
            later(),
            || {
                polls.set(polls.get() + 1);
                polls.get() > 3
            }
        ),
        Err(ReadError::Connection(CheckOutcome::Cancelled))
    );
    reaped(&p, 1);
    assert!(p.recover());
}
