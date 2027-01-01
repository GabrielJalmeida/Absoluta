//! Real-driver characterization, not an HTTP adapter or production database API.
//! Run only against the disposable fixture provisioned by this probe's CI.

use postgres::{Client, Config, GenericClient, NoTls, error::SqlState};
use std::time::Duration;

const INSERT: &str =
    "INSERT INTO abs_probe.item (scope_id,id,ordinal,name_utf8,quantity) VALUES ($1,$2,$3,$4,$5)";
const READ: &str = "SELECT id,ordinal,name_utf8,quantity FROM abs_probe.item WHERE scope_id=$1 ORDER BY ordinal LIMIT 1001";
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
    checked(client.batch_execute("SET statement_timeout='1500ms'; SET lock_timeout='200ms'; SET idle_in_transaction_session_timeout='5s'; SET transaction_timeout='8s';"));
    let role = checked(client.query_one("SELECT current_database()='abs_probe' AND current_user='abs_probe_app' AND NOT rolsuper AND NOT rolbypassrls FROM pg_roles WHERE rolname=current_user", &[]));
    assert!(checked(role.try_get::<_, bool>(0)));
    let marker = checked(client.query_one("SELECT version FROM abs_probe.fixture_marker", &[]));
    assert_eq!(checked(marker.try_get::<_, i32>(0)), 1);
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

fn snapshot(db: &mut impl GenericClient, scope: Scope) -> Vec<Item> {
    // Characterization only: at most 1,001 rows. Total bytes/ledger and checked
    // nominal domain reconstruction are additional gates before real adapter use.
    let rows = checked(db.query(READ, &[&scope.id()]));
    assert!(rows.len() <= 1000);
    rows.into_iter()
        .map(|row| {
            let encoded: Vec<u8> = checked(row.try_get(2));
            Item {
                id: checked(row.try_get(0)),
                ordinal: checked(row.try_get(1)),
                name: String::from_utf8(encoded).expect("valid UTF-8 fixture"),
                quantity: checked(row.try_get(3)),
            }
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
