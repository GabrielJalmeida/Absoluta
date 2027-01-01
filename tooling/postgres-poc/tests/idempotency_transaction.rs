//! Real evidence on a disposable loopback fixture only.
use absoluta_postgres_poc::{
    idempotency_transaction::{IdempotentTransaction, Lookup, reconcile},
    migration::connect_from_fixture_env,
    reservation_transaction::{Hold, ReservationAbort, ReservationOutcome, ReservationSnapshot},
};
use absoluta_postgres_port::{
    FixtureConfig, FixtureScope,
    reservation_receipt::{
        MAX_RECEIPTS, ReservationCommand, ReservationEvaluation, ReservationRejection,
    },
};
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

const A: FixtureScope = FixtureScope::A;
const B: FixtureScope = FixtureScope::B;
fn reserve(id: i64, quantity: i64) -> ReservationCommand {
    ReservationCommand::Reserve { id, quantity }
}
fn reset() {
    let mut db = connect_from_fixture_env().expect("disposable migrator required");
    db.batch_execute("BEGIN; DELETE FROM abs_probe_outbox.intent WHERE scope_id IN (1,2); DELETE FROM abs_probe_idem.receipt WHERE scope_id IN (1,2); DELETE FROM abs_probe_reservation.hold WHERE scope_id IN (1,2); COMMIT;").unwrap_or_else(|_|panic!("disposable cleanup failed"));
}

fn commit_reserve(
    db: &mut Client,
    scope: FixtureScope,
    key: i64,
    id: i64,
    quantity: i64,
) -> ReservationEvaluation {
    let tx = IdempotentTransaction::begin(db, scope, key, reserve(id, quantity)).unwrap();
    assert_eq!(tx.lookup(), &Lookup::Missing);
    let receipt = ReservationEvaluation::Candidate(append(tx.snapshot(), id, quantity));
    let staged = tx.stage(&receipt).unwrap();
    assert_eq!(staged.receipt(), &receipt);
    assert_eq!(staged.commit(), ReservationOutcome::CommitConfirmed);
    receipt
}

#[test]
#[ignore = "requires disposable idempotency schema and migration role"]
fn exact_replay_after_cancel_and_fresh_connection_with_scope_and_conflict() {
    reset();
    let first = commit_reserve(&mut app(), A, 1, 9, 7);
    let mut reopened = app();
    assert_eq!(
        reconcile(&mut reopened, A, 1, reserve(9, 7)),
        Ok(Lookup::Replay(first.clone()))
    );
    assert_eq!(
        reconcile(&mut reopened, A, 1, reserve(9, 8)),
        Ok(Lookup::Conflict)
    );
    assert_eq!(
        reconcile(&mut reopened, B, 1, reserve(9, 7)),
        Ok(Lookup::Missing)
    );
    let independent = commit_reserve(&mut reopened, B, 1, 9, 7);
    assert_ne!(first, independent);
    let tx =
        IdempotentTransaction::begin(&mut reopened, A, 2, ReservationCommand::Cancel { id: 9 })
            .unwrap();
    let mut after = tx.snapshot().clone();
    after.holds[0].active = false;
    assert_eq!(after.available(), Ok(10));
    let cancelled = ReservationEvaluation::Candidate(after.clone());
    assert_eq!(
        tx.stage(&cancelled).unwrap().commit(),
        ReservationOutcome::CommitConfirmed
    );
    let replay = IdempotentTransaction::begin(&mut reopened, A, 1, reserve(9, 7)).unwrap();
    assert_eq!(replay.snapshot(), &after);
    assert_eq!(replay.finish_lookup(), Ok(Lookup::Replay(first)));
    assert_eq!(
        reconcile(&mut reopened, A, 2, ReservationCommand::Cancel { id: 9 }),
        Ok(Lookup::Replay(cancelled))
    );
    // Simulate operator corruption in this disposable fixture only. A valid
    // receipt without its exact intent is not considered a successful replay.
    let mut operator = connect_from_fixture_env().unwrap();
    operator
        .execute(
            "DELETE FROM abs_probe_outbox.intent WHERE scope_id=1 AND request_key=1",
            &[],
        )
        .unwrap();
    assert_eq!(
        reconcile(&mut reopened, A, 1, reserve(9, 7)),
        Err(ReservationOutcome::RollbackConfirmed(
            ReservationAbort::ReadbackMismatch
        ))
    );
    drop(operator);
    reset();
}

#[test]
#[ignore = "requires disposable idempotency schema and migration role"]
fn rollback_of_stock_and_receipt_and_rejection_replay() {
    reset();
    let mut first = app();
    let mut observer = app();
    let tx = IdempotentTransaction::begin(&mut first, A, 1, reserve(1, 7)).unwrap();
    let result = ReservationEvaluation::Candidate(append(tx.snapshot(), 1, 7));
    let staged = tx.stage(&result).unwrap();
    let count: i64 = observer
        .query_one(
            "SELECT count(*) FROM abs_probe_idem.receipt WHERE scope_id=1",
            &[],
        )
        .unwrap()
        .get(0);
    let stock: i64 = observer
        .query_one(
            "SELECT count(*) FROM abs_probe_reservation.hold WHERE scope_id=1",
            &[],
        )
        .unwrap()
        .get(0);
    let intents: i64 = observer
        .query_one(
            "SELECT count(*) FROM abs_probe_outbox.intent WHERE scope_id=1",
            &[],
        )
        .unwrap()
        .get(0);
    assert_eq!((stock, count, intents), (0, 0, 0));
    assert_eq!(
        reconcile(&mut observer, A, 1, reserve(1, 7)),
        Err(ReservationOutcome::RollbackConfirmed(
            ReservationAbort::StockBusy
        ))
    );
    assert_eq!(
        staged.rollback(),
        ReservationOutcome::RollbackConfirmed(ReservationAbort::ExplicitRollback)
    );
    assert_eq!(
        reconcile(&mut observer, A, 1, reserve(1, 7)),
        Ok(Lookup::Missing)
    );
    let committed = commit_reserve(&mut first, A, 1, 1, 7);
    let tx = IdempotentTransaction::begin(&mut observer, A, 2, reserve(2, 7)).unwrap();
    assert_eq!(tx.snapshot().available(), Ok(3));
    let rejected = ReservationEvaluation::Rejected(ReservationRejection::InsufficientStock);
    assert_eq!(
        tx.stage(&rejected).unwrap().commit(),
        ReservationOutcome::CommitConfirmed
    );
    let tx = IdempotentTransaction::begin(&mut first, A, 3, ReservationCommand::Cancel { id: 1 })
        .unwrap();
    let mut cancelled = tx.snapshot().clone();
    cancelled.holds[0].active = false;
    assert_eq!(
        tx.stage(&ReservationEvaluation::Candidate(cancelled))
            .unwrap()
            .commit(),
        ReservationOutcome::CommitConfirmed
    );
    assert_eq!(
        reconcile(&mut app(), A, 2, reserve(2, 7)),
        Ok(Lookup::Replay(rejected))
    );
    assert_eq!(
        reconcile(&mut app(), A, 1, reserve(1, 7)),
        Ok(Lookup::Replay(committed))
    );
    let events:Vec<(i64,i64)>=observer.query("SELECT request_key,kind FROM abs_probe_outbox.intent WHERE scope_id=1 ORDER BY ordinal",&[]).unwrap().iter().map(|row|(row.get(0),row.get(1))).collect();
    assert_eq!(events, vec![(1, 1), (3, 2)]);
    assert!(
        observer
            .execute("DELETE FROM abs_probe_outbox.intent WHERE scope_id=1", &[])
            .is_err()
    );
    reset();
}

#[test]
#[ignore = "requires disposable idempotency schema and migration role"]
fn rejects_divergent_transition_full_journal_and_mutable_receipt() {
    reset();
    let mut db = app();
    let tx = IdempotentTransaction::begin(&mut db, A, 1, reserve(1, 7)).unwrap();
    let wrong = ReservationEvaluation::Candidate(append(tx.snapshot(), 2, 7));
    assert!(tx.stage(&wrong).is_err());
    assert_eq!(reconcile(&mut db, A, 1, reserve(1, 7)), Ok(Lookup::Missing));
    // Bounded journal; no eviction/reuse on exhaustion. Use closed rejects
    // without allocating holds; no untrusted or arbitrary data is persisted.
    let rejected = ReservationEvaluation::Rejected(ReservationRejection::InvalidCommand);
    for key in 1..=MAX_RECEIPTS {
        let tx = IdempotentTransaction::begin(&mut db, A, key, reserve(0, 1)).unwrap();
        assert_eq!(
            tx.stage(&rejected).unwrap().commit(),
            ReservationOutcome::CommitConfirmed
        );
    }
    assert!(
        IdempotentTransaction::begin(&mut db, A, MAX_RECEIPTS + 1, reserve(1, 1))
            .unwrap()
            .stage(&rejected)
            .is_err()
    );
    assert_eq!(
        reconcile(&mut db, A, 1, reserve(0, 1)),
        Ok(Lookup::Replay(rejected))
    );
    assert!(
        db.execute("DELETE FROM abs_probe_idem.receipt WHERE scope_id=1", &[])
            .is_err()
    );
    assert!(
        db.execute(
            "UPDATE abs_probe_idem.receipt SET result=result WHERE scope_id=1",
            &[]
        )
        .is_err()
    );
    reset();
}

// These two separately executed tests are intentionally not part of the
// reset suite. The CI operator cleans and seeds only disposable fixtures.
#[test]
#[ignore = "requires explicit seed stage with disposable migration role"]
fn recovery_seed() {
    reset();
    let first = commit_reserve(&mut app(), A, 101, 42, 7);
    assert_eq!(
        reconcile(&mut app(), A, 101, reserve(42, 7)),
        Ok(Lookup::Replay(first))
    );
}

#[test]
#[ignore = "requires an existing seeded fixture, no reset or write"]
fn recovery_observe() {
    let mut db = app();
    let tx = IdempotentTransaction::begin(&mut db, A, 101, reserve(42, 7)).unwrap();
    assert_eq!(tx.snapshot().available(), Ok(3));
    assert_eq!(tx.snapshot().holds.len(), 1);
    assert_eq!(tx.snapshot().holds[0].id, 42);
    let expected = ReservationEvaluation::Candidate(tx.snapshot().clone());
    assert_eq!(tx.finish_lookup(), Ok(Lookup::Replay(expected)));
    assert_eq!(
        reconcile(&mut db, A, 101, reserve(42, 8)),
        Ok(Lookup::Conflict)
    );
    assert_eq!(
        reconcile(&mut db, B, 101, reserve(42, 7)),
        Ok(Lookup::Missing)
    );
    let intent:Vec<(i64,i64,i64)>=db.query("SELECT scope_id,request_key,kind FROM abs_probe_outbox.intent ORDER BY scope_id,ordinal",&[]).unwrap().iter().map(|row|(row.get(0),row.get(1),row.get(2))).collect();
    assert_eq!(intent, vec![(1, 101, 1)]);
}
