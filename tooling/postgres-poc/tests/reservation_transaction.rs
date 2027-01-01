//! Real disposable fixture tests for trusted Rust-only transition handling.
//! Never execute against user data, production or an external connection.
use absoluta_postgres_poc::migration::connect_from_fixture_env;
use absoluta_postgres_poc::reservation_transaction::{
    Hold, InvalidSnapshot, ReservationAbort, ReservationOutcome, ReservationSnapshot,
    ReservationTransaction,
};
use absoluta_postgres_port::{FixtureConfig, FixtureScope};
use postgres::{Client, Config, NoTls};
use std::time::Duration;

fn app() -> Client {
    let settings = FixtureConfig::from_fixture_env().expect("disposable fixture required");
    Config::new()
        .host("127.0.0.1")
        .port(settings.fixture_port())
        .user("abs_probe_app")
        .dbname("abs_probe")
        .password(settings.fixture_password())
        .connect_timeout(Duration::from_secs(3))
        .connect(NoTls)
        .unwrap_or_else(|_| panic!("disposable application connection failed"))
}

fn reset() {
    let mut db = connect_from_fixture_env().expect("disposable migrator required");
    db.execute(
        "DELETE FROM abs_probe_reservation.hold WHERE scope_id IN (1,2)",
        &[],
    )
    .unwrap_or_else(|_| panic!("disposable cleanup failed"));
}

fn append(snapshot: &ReservationSnapshot, id: i64, quantity: i64) -> ReservationSnapshot {
    let mut candidate = snapshot.clone();
    candidate.holds.push(Hold {
        id,
        ordinal: candidate.holds.len() as i64,
        quantity,
        active: true,
    });
    candidate
}

fn read(db: &mut Client, scope: FixtureScope) -> ReservationSnapshot {
    let tx = ReservationTransaction::begin(db, scope).unwrap();
    let state = tx.snapshot().clone();
    assert_eq!(
        tx.rollback(),
        ReservationOutcome::RollbackConfirmed(ReservationAbort::ExplicitRollback)
    );
    state
}

fn reserve(db: &mut Client, scope: FixtureScope, id: i64, quantity: i64) -> ReservationOutcome {
    let tx = match ReservationTransaction::begin(db, scope) {
        Ok(tx) => tx,
        Err(error) => return error,
    };
    let candidate = append(tx.snapshot(), id, quantity);
    match tx.stage(&candidate) {
        Ok(staged) => staged.commit(),
        Err(error) => error,
    }
}

fn cancel(db: &mut Client, scope: FixtureScope, id: i64) -> ReservationOutcome {
    let tx = match ReservationTransaction::begin(db, scope) {
        Ok(tx) => tx,
        Err(error) => return error,
    };
    let mut candidate = tx.snapshot().clone();
    if let Some(hold) = candidate.holds.iter_mut().find(|hold| hold.id == id) {
        hold.active = false;
    }
    match tx.stage(&candidate) {
        Ok(staged) => staged.commit(),
        Err(error) => error,
    }
}

#[test]
#[ignore = "requires disposable reservation schema and migration role"]
fn commit_and_reopen_cancel_preserves_history_and_total() {
    reset();
    let mut a = app();
    let tx = ReservationTransaction::begin(&mut a, FixtureScope::A).unwrap();
    assert_eq!(tx.snapshot().available(), Ok(10));
    let candidate = append(tx.snapshot(), i64::MAX, 7);
    let staged = tx.stage(&candidate).unwrap();
    assert_eq!(staged.snapshot(), &candidate);
    assert_eq!(staged.commit(), ReservationOutcome::CommitConfirmed);
    drop(a);
    let mut reopened = app();
    assert_eq!(read(&mut reopened, FixtureScope::A), candidate);
    assert_eq!(
        cancel(&mut reopened, FixtureScope::A, i64::MAX),
        ReservationOutcome::CommitConfirmed
    );
    let after = read(&mut reopened, FixtureScope::A);
    assert_eq!(after.total, 10);
    assert_eq!(after.available(), Ok(10));
    assert_eq!(
        after.holds,
        vec![Hold {
            id: i64::MAX,
            ordinal: 0,
            quantity: 7,
            active: false
        }]
    );
    assert_eq!(
        cancel(&mut reopened, FixtureScope::A, i64::MAX),
        ReservationOutcome::RollbackConfirmed(ReservationAbort::InvalidCandidate(
            InvalidSnapshot::Transition
        ))
    );
    assert_eq!(
        reserve(&mut reopened, FixtureScope::A, i64::MAX, 1),
        ReservationOutcome::RollbackConfirmed(ReservationAbort::InvalidCandidate(
            InvalidSnapshot::Structure
        ))
    );
    assert_eq!(read(&mut reopened, FixtureScope::A), after);
    reset();
}

#[test]
#[ignore = "requires disposable reservation schema and migration role"]
fn staged_reserve_and_cancel_rollback_never_visible_to_other_session() {
    reset();
    let mut a = app();
    let mut observer = app();
    let tx = ReservationTransaction::begin(&mut a, FixtureScope::A).unwrap();
    let candidate = append(tx.snapshot(), 1, 5);
    let staged = tx.stage(&candidate).unwrap();
    let count: i64 = observer
        .query_one(
            "SELECT count(*) FROM abs_probe_reservation.hold WHERE scope_id=1 AND product_id=1",
            &[],
        )
        .unwrap()
        .get(0);
    assert_eq!(count, 0);
    assert_eq!(
        staged.rollback(),
        ReservationOutcome::RollbackConfirmed(ReservationAbort::ExplicitRollback)
    );
    assert!(read(&mut observer, FixtureScope::A).holds.is_empty());
    assert_eq!(
        reserve(&mut a, FixtureScope::A, 1, 5),
        ReservationOutcome::CommitConfirmed
    );
    let tx = ReservationTransaction::begin(&mut a, FixtureScope::A).unwrap();
    let mut candidate = tx.snapshot().clone();
    candidate.holds[0].active = false;
    let staged = tx.stage(&candidate).unwrap();
    let active:bool=observer.query_one("SELECT active FROM abs_probe_reservation.hold WHERE scope_id=1 AND product_id=1 AND id=1",&[]).unwrap().get(0);
    assert!(active);
    assert_eq!(
        staged.rollback(),
        ReservationOutcome::RollbackConfirmed(ReservationAbort::ExplicitRollback)
    );
    assert_eq!(read(&mut observer, FixtureScope::A).available(), Ok(5));
    reset();
}

#[test]
#[ignore = "requires disposable reservation schema and migration role"]
fn competing_sessions_scope_busy_then_fresh_committed_stock_rejects_oversell() {
    reset();
    let mut first = app();
    let mut second = app();
    let tx = ReservationTransaction::begin(&mut first, FixtureScope::A).unwrap();
    let candidate = append(tx.snapshot(), 1, 7);
    let staged = tx.stage(&candidate).unwrap();
    // A different connection attempts a transaction while the first owns the
    // row; the fixed lock timeout yields an explicit non-commit outcome.
    assert_eq!(
        reserve(&mut second, FixtureScope::A, 2, 7),
        ReservationOutcome::RollbackConfirmed(ReservationAbort::StockBusy)
    );
    assert_eq!(
        reserve(&mut second, FixtureScope::B, 2, 7),
        ReservationOutcome::CommitConfirmed
    );
    assert_eq!(staged.commit(), ReservationOutcome::CommitConfirmed);
    // This is an explicitly separate attempt, not an automatic retry.
    let tx = ReservationTransaction::begin(&mut second, FixtureScope::A).unwrap();
    assert_eq!(tx.snapshot(), &candidate);
    assert_eq!(tx.snapshot().available(), Ok(3));
    let oversold = append(tx.snapshot(), 2, 7);
    assert_eq!(
        tx.stage(&oversold).err(),
        Some(ReservationOutcome::RollbackConfirmed(
            ReservationAbort::InvalidCandidate(InvalidSnapshot::InsufficientStock)
        ))
    );
    assert_eq!(read(&mut second, FixtureScope::A), candidate);
    let b = read(&mut second, FixtureScope::B);
    assert_eq!(b.total, 20);
    assert_eq!(b.available(), Ok(13));
    assert_eq!(b.holds[0].id, 2);
    reset();
}

#[test]
#[ignore = "requires disposable reservation schema and migration role"]
fn competing_cancel_is_single_transition_and_never_increases_physical_stock() {
    reset();
    let mut first = app();
    let mut second = app();
    assert_eq!(
        reserve(&mut first, FixtureScope::A, 1, 10),
        ReservationOutcome::CommitConfirmed
    );
    let tx = ReservationTransaction::begin(&mut first, FixtureScope::A).unwrap();
    let mut candidate = tx.snapshot().clone();
    candidate.holds[0].active = false;
    let staged = tx.stage(&candidate).unwrap();
    assert_eq!(
        cancel(&mut second, FixtureScope::A, 1),
        ReservationOutcome::RollbackConfirmed(ReservationAbort::StockBusy)
    );
    assert_eq!(staged.commit(), ReservationOutcome::CommitConfirmed);
    assert_eq!(
        cancel(&mut second, FixtureScope::A, 1),
        ReservationOutcome::RollbackConfirmed(ReservationAbort::InvalidCandidate(
            InvalidSnapshot::Transition
        ))
    );
    let after = read(&mut second, FixtureScope::A);
    assert_eq!(after, candidate);
    assert_eq!(after.total, 10);
    assert_eq!(after.available(), Ok(10));
    reset();
}

#[test]
#[ignore = "requires disposable reservation schema and migration role"]
fn rejects_invalid_candidate_without_changes_and_corrupt_stored_state_without_repair() {
    reset();
    let mut a = app();
    assert_eq!(
        reserve(&mut a, FixtureScope::A, 1, 4),
        ReservationOutcome::CommitConfirmed
    );
    let before = read(&mut a, FixtureScope::A);
    for candidate in [
        ReservationSnapshot {
            total: 11,
            ..before.clone()
        },
        ReservationSnapshot {
            scope: FixtureScope::B,
            ..before.clone()
        },
        ReservationSnapshot {
            holds: vec![],
            ..before.clone()
        },
        ReservationSnapshot {
            holds: vec![Hold {
                id: 1,
                ordinal: 0,
                quantity: 3,
                active: true,
            }],
            ..before.clone()
        },
    ] {
        let tx = ReservationTransaction::begin(&mut a, FixtureScope::A).unwrap();
        assert_eq!(
            tx.stage(&candidate).err(),
            Some(ReservationOutcome::RollbackConfirmed(
                ReservationAbort::InvalidCandidate(InvalidSnapshot::Transition)
            ))
        );
        assert_eq!(read(&mut a, FixtureScope::A), before);
    }
    // A trusted role with raw SQL could bypass aggregate invariants. The
    // transaction rejects that state; no repair, fallback or new DML follows.
    a.execute("INSERT INTO abs_probe_reservation.hold(scope_id,product_id,id,ordinal,quantity,active) VALUES(1,1,2,1,7,true)",&[]).unwrap();
    assert_eq!(
        ReservationTransaction::begin(&mut a, FixtureScope::A).err(),
        Some(ReservationOutcome::RollbackConfirmed(
            ReservationAbort::InvalidStored(InvalidSnapshot::InsufficientStock)
        ))
    );
    let count: i64 = a
        .query_one(
            "SELECT count(*) FROM abs_probe_reservation.hold WHERE scope_id=1 AND product_id=1",
            &[],
        )
        .unwrap()
        .get(0);
    assert_eq!(count, 2);
    assert!(read(&mut a, FixtureScope::B).holds.is_empty());
    reset();
}
