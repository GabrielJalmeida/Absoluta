//! Real-driver characterization, not an HTTP adapter or production database API.
//! Run only against the disposable fixture provisioned by this probe's CI.

use absoluta_postgres_poc::connection::FixtureScope;
use absoluta_postgres_poc::schema::{SchemaError, verify_application};
use absoluta_postgres_poc::snapshot::{SnapshotError, SnapshotLimits, read_snapshot};
use postgres::{Client, Config, GenericClient, NoTls, error::SqlState};
use std::time::Duration;

const INSERT: &str =
    "INSERT INTO abs_probe.item (scope_id,id,ordinal,name_utf8,quantity) VALUES ($1,$2,$3,$4,$5)";
const LOCK_SCOPE: &str = "SELECT id FROM abs_probe.scope WHERE id=$1 FOR UPDATE";

#[derive(Clone, Copy)]
enum Scope {
    A,
    B,
}

impl Scope {
    fn id(self) -> i64 {
        match self {
            Self::A => 1,
            Self::B => 2,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Item {
    id: i64,
    ordinal: i64,
    name: String,
    quantity: i64,
}

/// Do not print the driver error or connection configuration: either could
/// contain details which should not escape a later host boundary.
fn checked<T>(result: Result<T, postgres::Error>) -> T {
    match result {
        Ok(value) => value,
        Err(error) => panic!(
            "PostgreSQL probe failed (SQLSTATE {:?})",
            error.code().map(SqlState::code)
        ),
    }
}

fn expect_state<T>(result: Result<T, postgres::Error>, state: &SqlState) {
    match result {
        Ok(_) => panic!("expected SQLSTATE {}", state.code()),
        Err(error) => assert!(
            error.code() == Some(state),
            "unexpected SQLSTATE {:?}",
            error.code().map(SqlState::code)
        ),
    }
}

fn connect() -> Client {
    assert_eq!(
        std::env::var("ABS_PG_PROBE_ENABLE").as_deref(),
        Ok("disposable-v1")
    );
    let port = std::env::var("ABS_PG_PROBE_PORT")
        .expect("fixture port required")
        .parse::<u16>()
        .expect("valid fixture port required");
    assert!(port > 0);
    let password = std::env::var("ABS_PG_PROBE_PASSWORD").expect("fixture secret required");
    assert!(!password.is_empty());
    // No DATABASE_URL, DNS, external address, user-supplied SQL, or default
    // credential fallback. NoTls is restricted to this disposable loopback test.
    let mut client = checked(
        Config::new()
            .host("127.0.0.1")
            .port(port)
            .user("abs_probe_app")
            .dbname("abs_probe")
            .password(password.as_bytes())
            .connect_timeout(Duration::from_secs(3))
            .application_name("absoluta-postgres-poc")
            .connect(NoTls),
    );
    verify_application(&mut client, FixtureScope::A).expect("compatible application fixture");
    client
}

fn reset(db: &mut Client) {
    // Only in the explicit disposable fixture, after checking identity/marker.
    let mut tx = checked(db.transaction());
    for scope in [Scope::A, Scope::B] {
        checked(tx.query_one(LOCK_SCOPE, &[&scope.id()]));
        checked(tx.execute(
            "DELETE FROM abs_probe.item WHERE scope_id=$1",
            &[&scope.id()],
        ));
    }
    checked(tx.commit());
}

fn insert(db: &mut impl GenericClient, scope: Scope, item: &Item) -> Result<u64, postgres::Error> {
    db.execute(
        INSERT,
        &[
            &scope.id(),
            &item.id,
            &item.ordinal,
            &item.name.as_bytes(),
            &item.quantity,
        ],
    )
}

fn snapshot(db: &mut Client, scope: Scope) -> Vec<Item> {
    let scope = match scope {
        Scope::A => FixtureScope::A,
        Scope::B => FixtureScope::B,
    };
    read_snapshot(db, scope, SnapshotLimits::default())
        .expect("bounded fixture snapshot")
        .into_iter()
        .map(|row| Item {
            id: row.id,
            ordinal: row.ordinal,
            name: row.name,
            quantity: row.quantity,
        })
        .collect()
}

fn item(id: i64, ordinal: i64, name: &str, quantity: i64) -> Item {
    Item {
        id,
        ordinal,
        name: name.to_owned(),
        quantity,
    }
}

#[test]
#[ignore = "requires disposable PostgreSQL fixture; CI runs explicitly"]
fn role_and_version() {
    let mut db = connect();
    let version: String = checked(checked(db.query_one("SHOW server_version", &[])).try_get(0));
    assert!(version.starts_with("18.7"), "unexpected PostgreSQL version");
    println!("PostgreSQL server_version={version}");
    expect_state(
        db.batch_execute("CREATE TABLE abs_probe.forbidden (id int)"),
        &SqlState::INSUFFICIENT_PRIVILEGE,
    );
    let one: i32 = checked(checked(db.query_one("SELECT 1", &[])).try_get(0));
    assert_eq!(one, 1);
}

#[test]
#[ignore = "requires disposable PostgreSQL fixture; CI runs explicitly"]
fn exact_roundtrip_and_reconnect() {
    let mut db = connect();
    reset(&mut db);
    let first = item(i64::MAX, 0, "ação '\\ \0 café 🚀  ", i64::MAX);
    let second = item(2, 1, "  ", 0);
    let mut tx = checked(db.transaction());
    checked(tx.query_one(LOCK_SCOPE, &[&Scope::A.id()]));
    assert_eq!(checked(insert(&mut tx, Scope::A, &first)), 1);
    assert_eq!(checked(insert(&mut tx, Scope::A, &second)), 1);
    checked(tx.commit());
    drop(db);
    let mut reopened = connect();
    assert_eq!(snapshot(&mut reopened, Scope::A), vec![first, second]);
}

#[test]
#[ignore = "requires disposable PostgreSQL fixture; CI runs explicitly"]
fn explicit_rollback() {
    let mut db = connect();
    reset(&mut db);
    let original = item(99, 0, "Caderno", 4);
    checked(insert(&mut db, Scope::A, &original));
    let mut tx = checked(db.transaction());
    checked(tx.query_one(LOCK_SCOPE, &[&Scope::A.id()]));
    checked(tx.execute(
        "DELETE FROM abs_probe.item WHERE scope_id=$1",
        &[&Scope::A.id()],
    ));
    checked(insert(&mut tx, Scope::A, &item(2, 0, "Caneta", 12)));
    checked(tx.rollback());
    assert_eq!(snapshot(&mut db, Scope::A), vec![original]);
}

#[test]
#[ignore = "requires disposable PostgreSQL fixture; CI runs explicitly"]
fn constraints_and_transaction_failure() {
    let mut db = connect();
    reset(&mut db);
    let original = item(1, 0, "Produto", 3);
    checked(insert(&mut db, Scope::A, &original));
    expect_state(
        insert(&mut db, Scope::A, &item(1, 1, "dup", 1)),
        &SqlState::UNIQUE_VIOLATION,
    );
    expect_state(
        insert(&mut db, Scope::A, &item(2, 0, "dup ordinal", 1)),
        &SqlState::UNIQUE_VIOLATION,
    );
    for invalid in [
        item(0, 1, "id", 1),
        item(2, 1000, "ord", 1),
        item(2, 1, "empty", -1),
        item(2, 1, "", 1),
    ] {
        expect_state(
            insert(&mut db, Scope::A, &invalid),
            &SqlState::CHECK_VIOLATION,
        );
    }
    expect_state(
        db.execute(INSERT, &[&3_i64, &2_i64, &0_i64, &b"x".as_slice(), &1_i64]),
        &SqlState::FOREIGN_KEY_VIOLATION,
    );
    let mut tx = checked(db.transaction());
    checked(tx.execute(
        "UPDATE abs_probe.item SET quantity=$1 WHERE scope_id=$2 AND id=$3",
        &[&9_i64, &Scope::A.id(), &1_i64],
    ));
    expect_state(
        insert(&mut tx, Scope::A, &item(1, 1, "dup", 1)),
        &SqlState::UNIQUE_VIOLATION,
    );
    expect_state(
        tx.query_one("SELECT 1", &[]),
        &SqlState::IN_FAILED_SQL_TRANSACTION,
    );
    checked(tx.rollback());
    assert_eq!(snapshot(&mut db, Scope::A), vec![original]);
}

#[test]
#[ignore = "requires disposable PostgreSQL fixture; CI runs explicitly"]
fn scoped_queries_and_locks() {
    let mut first = connect();
    reset(&mut first);
    let mut second = connect();
    let a = item(7, 0, "A", 4);
    let b = item(7, 0, "B", 6);
    checked(insert(&mut first, Scope::A, &a));
    let mut tx_a = checked(first.transaction());
    checked(tx_a.query_one(LOCK_SCOPE, &[&Scope::A.id()]));
    let mut blocked = checked(second.transaction());
    expect_state(
        blocked.query_one(LOCK_SCOPE, &[&Scope::A.id()]),
        &SqlState::LOCK_NOT_AVAILABLE,
    );
    checked(blocked.rollback());
    // Independent scope lock and write while scope A remains locked.
    let mut tx_b = checked(second.transaction());
    checked(tx_b.query_one(LOCK_SCOPE, &[&Scope::B.id()]));
    checked(insert(&mut tx_b, Scope::B, &b));
    checked(tx_b.commit());
    checked(tx_a.rollback());
    assert_eq!(snapshot(&mut first, Scope::A), vec![a]);
    assert_eq!(snapshot(&mut second, Scope::B), vec![b]);
    checked(first.execute(
        "DELETE FROM abs_probe.item WHERE scope_id=$1 AND id=$2",
        &[&Scope::A.id(), &7_i64],
    ));
    assert!(snapshot(&mut first, Scope::A).is_empty());
    assert_eq!(snapshot(&mut second, Scope::B), vec![item(7, 0, "B", 6)]);
}

#[test]
#[ignore = "requires disposable PostgreSQL fixture; CI runs explicitly"]
fn statement_timeout_and_recovery() {
    let mut db = connect();
    let mut tx = checked(db.transaction());
    expect_state(
        tx.query_one("SELECT pg_sleep(5)", &[]),
        &SqlState::QUERY_CANCELED,
    );
    checked(tx.rollback());
    let one: i32 = checked(checked(db.query_one("SELECT 1", &[])).try_get(0));
    assert_eq!(one, 1);
}

#[test]
#[ignore = "requires disposable PostgreSQL fixture; CI runs explicitly"]
fn named_snapshot_empty_and_tight_budgets() {
    let mut db = connect();
    reset(&mut db);
    let zero = SnapshotLimits::new(0, 0, 0);
    assert!(
        read_snapshot(&mut db, FixtureScope::A, zero)
            .unwrap()
            .is_empty()
    );
    checked(insert(&mut db, Scope::A, &item(2, 2, "é", 2)));
    checked(insert(&mut db, Scope::A, &item(1, 9, "abc", 3)));
    checked(insert(&mut db, Scope::B, &item(2, 0, "isolated", 4)));
    for (limits, expected) in [
        (SnapshotLimits::new(1, 3, 5), SnapshotError::RowLimit),
        (SnapshotLimits::new(2, 2, 5), SnapshotError::NameLimit),
        (SnapshotLimits::new(2, 3, 4), SnapshotError::TotalTextLimit),
    ] {
        assert_eq!(
            read_snapshot(&mut db, FixtureScope::A, limits),
            Err(expected)
        );
    }
    let rows = read_snapshot(&mut db, FixtureScope::A, SnapshotLimits::new(2, 3, 5)).unwrap();
    assert_eq!(rows.iter().map(|row| row.id).collect::<Vec<_>>(), [2, 1]);
    assert_eq!(rows[0].name, "é");
    assert_eq!(rows[1].name, "abc");
    assert_eq!(snapshot(&mut db, Scope::B), vec![item(2, 0, "isolated", 4)]);
}

#[test]
#[ignore = "requires disposable PostgreSQL fixture; CI runs explicitly"]
fn named_snapshot_default_total_budget() {
    let mut db = connect();
    reset(&mut db);
    let name = "x".repeat(1024 * 1024);
    let mut tx = checked(db.transaction());
    for ordinal in 0..8 {
        checked(insert(
            &mut tx,
            Scope::A,
            &item(ordinal + 1, ordinal, &name, 0),
        ));
    }
    checked(tx.commit());
    let limit = SnapshotLimits::default();
    let rows = read_snapshot(&mut db, FixtureScope::A, limit).unwrap();
    assert_eq!(rows.len(), 8);
    assert!(rows.iter().all(|row| row.name == name));
    checked(insert(&mut db, Scope::A, &item(9, 8, "x", 0)));
    assert_eq!(
        read_snapshot(&mut db, FixtureScope::A, limit),
        Err(SnapshotError::TotalTextLimit)
    );
    assert!(snapshot(&mut db, Scope::B).is_empty());
}

#[test]
#[ignore = "requires disposable PostgreSQL fixture; CI runs explicitly"]
fn named_snapshot_capacity_and_scope() {
    let mut db = connect();
    reset(&mut db);
    let mut tx = checked(db.transaction());
    // Provision fixture contents with static SQL, no business write adapter.
    assert_eq!(checked(tx.execute(
        "INSERT INTO abs_probe.item(scope_id,id,ordinal,name_utf8,quantity)
         SELECT $1, n+1, n, pg_catalog.convert_to('x','UTF8'), 0 FROM pg_catalog.generate_series(0::bigint,999::bigint) n",
        &[&Scope::A.id()],
    )), 1000);
    checked(tx.commit());
    checked(insert(&mut db, Scope::B, &item(1, 0, "B", 1)));
    let rows = snapshot(&mut db, Scope::A);
    assert_eq!(rows.len(), 1000);
    assert_eq!(rows.first().unwrap().id, 1);
    assert_eq!(rows.last().unwrap().ordinal, 999);
    assert_eq!(
        read_snapshot(&mut db, FixtureScope::A, SnapshotLimits::new(999, 1, 1000)),
        Err(SnapshotError::RowLimit)
    );
    assert_eq!(snapshot(&mut db, Scope::B), vec![item(1, 0, "B", 1)]);
}

#[test]
#[ignore = "requires disposable PostgreSQL fixture; CI runs explicitly"]
fn named_snapshot_corrupt_utf8_rejected_and_recovery() {
    let mut db = connect();
    reset(&mut db);
    checked(insert(&mut db, Scope::A, &item(1, 0, "valid", 1)));
    checked(db.execute(
        INSERT,
        &[
            &Scope::A.id(),
            &2_i64,
            &1_i64,
            &[0xff_u8].as_slice(),
            &0_i64,
        ],
    ));
    assert_eq!(
        read_snapshot(&mut db, FixtureScope::A, SnapshotLimits::default()),
        Err(SnapshotError::InvalidData)
    );
    checked(db.execute(
        "DELETE FROM abs_probe.item WHERE scope_id=$1 AND id=$2",
        &[&Scope::A.id(), &2_i64],
    ));
    assert_eq!(snapshot(&mut db, Scope::A), vec![item(1, 0, "valid", 1)]);
}

#[test]
#[ignore = "requires disposable PostgreSQL fixture; CI runs explicitly"]
fn named_snapshot_respects_cooperative_migration_lock() {
    let mut reader = connect();
    reset(&mut reader);
    let mut blocker = connect();
    let mut tx = checked(blocker.transaction());
    let locked: bool = checked(
        checked(tx.query_one(
            "SELECT pg_catalog.pg_try_advisory_xact_lock($1)",
            &[&0x41425350474d4947_i64],
        ))
        .try_get(0),
    );
    assert!(locked);
    assert_eq!(
        read_snapshot(&mut reader, FixtureScope::A, SnapshotLimits::default()),
        Err(SnapshotError::Schema(SchemaError::Busy))
    );
    checked(tx.rollback());
    assert!(snapshot(&mut reader, Scope::A).is_empty());
}

#[test]
#[ignore = "requires disposable PostgreSQL fixture; CI runs explicitly"]
fn supervised_named_snapshot_roundtrip_scope_limits_and_corruption() {
    use absoluta_postgres_poc::connection::{
        CheckOutcome, ConnectionPort, FixtureConfig, PortCounters, ReadError,
    };
    use absoluta_postgres_poc::snapshot::ProductRow;
    use std::path::PathBuf;
    use std::time::Instant;
    let mut db = connect();
    reset(&mut db);
    let first = item(i64::MAX, 3, "  ação\0🚀  ", i64::MAX);
    let second = item(2, 9, &"x".repeat(256 * 1024), 0);
    let other = item(i64::MAX, 0, "B", 2);
    checked(insert(&mut db, Scope::A, &first));
    checked(insert(&mut db, Scope::A, &second));
    checked(insert(&mut db, Scope::B, &other));
    let mut port =
        ConnectionPort::new(PathBuf::from(env!("CARGO_BIN_EXE_abs-pg-connect-worker"))).unwrap();
    let config = FixtureConfig::from_fixture_env().unwrap();
    let later = || Instant::now() + Duration::from_secs(5);
    let rows = port
        .read_with_cancel(
            &config,
            FixtureScope::A,
            SnapshotLimits::default(),
            later(),
            || false,
        )
        .unwrap();
    assert_eq!(
        rows,
        vec![
            ProductRow {
                id: first.id,
                ordinal: first.ordinal,
                name: first.name,
                quantity: first.quantity
            },
            ProductRow {
                id: second.id,
                ordinal: second.ordinal,
                name: second.name,
                quantity: second.quantity
            },
        ]
    );
    let rows = port
        .read_with_cancel(
            &config,
            FixtureScope::B,
            SnapshotLimits::default(),
            later(),
            || false,
        )
        .unwrap();
    assert_eq!(
        rows,
        vec![ProductRow {
            id: other.id,
            ordinal: other.ordinal,
            name: other.name,
            quantity: other.quantity
        }]
    );
    for (limits, error) in [
        (
            SnapshotLimits::new(1, 1024 * 1024, 8 * 1024 * 1024),
            ReadError::RowLimit,
        ),
        (
            SnapshotLimits::new(2, 16, 8 * 1024 * 1024),
            ReadError::NameLimit,
        ),
        (
            SnapshotLimits::new(2, 1024 * 1024, 16),
            ReadError::TotalTextLimit,
        ),
    ] {
        assert_eq!(
            port.read_with_cancel(&config, FixtureScope::A, limits, later(), || false),
            Err(error)
        );
    }
    checked(db.execute(
        INSERT,
        &[
            &Scope::B.id(),
            &2_i64,
            &1_i64,
            &[0xff_u8].as_slice(),
            &0_i64,
        ],
    ));
    assert_eq!(
        port.read_with_cancel(
            &config,
            FixtureScope::B,
            SnapshotLimits::default(),
            later(),
            || false
        ),
        Err(ReadError::Connection(CheckOutcome::FixtureRejected))
    );
    checked(db.execute(
        "DELETE FROM abs_probe.item WHERE scope_id=$1 AND id=$2",
        &[&Scope::B.id(), &2_i64],
    ));
    assert_eq!(
        port.read_with_cancel(
            &config,
            FixtureScope::B,
            SnapshotLimits::default(),
            later(),
            || false
        )
        .unwrap()
        .len(),
        1
    );
    assert_eq!(
        port.counters(),
        PortCounters {
            started: 7,
            reaped: 7
        }
    );
    assert!(!port.occupied());
}
