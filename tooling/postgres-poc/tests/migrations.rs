//! Run only in the new disposable fixture after the operator applied 0001.
//! Drift mutations are reversible and confined to the synthetic schema.
use absoluta_postgres_poc::connection::{
    CheckOutcome, ConnectionPort, FixtureConfig, FixtureScope,
};
use absoluta_postgres_poc::migration::{
    MigrationError, MigrationOutcome, apply, connect_from_fixture_env,
};
use absoluta_postgres_poc::schema::verify_application;
use postgres::{Client, Config, NoTls, error::SqlState};
use std::{
    path::PathBuf,
    sync::atomic::AtomicBool,
    time::{Duration, Instant},
};

fn checked<T>(result: Result<T, postgres::Error>) -> T {
    result.unwrap_or_else(|error| {
        panic!(
            "fixture operation rejected (SQLSTATE {:?})",
            error.code().map(SqlState::code)
        )
    })
}

fn migrator() -> Client {
    connect_from_fixture_env().expect("disposable migration role required")
}

fn application() -> Client {
    let config = FixtureConfig::from_fixture_env().unwrap();
    let mut db = checked(
        Config::new()
            .host("127.0.0.1")
            .port(config.fixture_port())
            .user("abs_probe_app")
            .dbname("abs_probe")
            .password(config.fixture_password())
            .connect_timeout(Duration::from_secs(3))
            .connect(NoTls),
    );
    verify_application(&mut db, FixtureScope::A).unwrap();
    db
}

fn probe() -> CheckOutcome {
    let config = FixtureConfig::from_fixture_env().unwrap();
    let mut port =
        ConnectionPort::new(PathBuf::from(env!("CARGO_BIN_EXE_abs-pg-connect-worker"))).unwrap();
    let outcome = port.check(
        &config,
        FixtureScope::A,
        Instant::now() + Duration::from_secs(5),
        &AtomicBool::new(false),
    );
    assert!(!port.occupied());
    assert_eq!(port.counters().started, 1);
    assert_eq!(port.counters().reaped, 1);
    outcome
}

fn assert_current(db: &mut Client) {
    assert_eq!(apply(db), Ok(MigrationOutcome::AlreadyCurrent));
    assert_eq!(probe(), CheckOutcome::Ready);
}

// No repair: observe both rejected paths, restore the exact deliberate
// mutation, then verify the original fixture is accepted again.
fn reject_and_restore(db: &mut Client, change: &str, restore: &str) {
    assert_current(db);
    checked(db.batch_execute(change));
    let migration = apply(db);
    let readiness = probe();
    checked(db.batch_execute(restore));
    assert_eq!(migration, Err(MigrationError::SchemaRejected));
    assert_eq!(readiness, CheckOutcome::FixtureRejected);
    assert_current(db);
}

#[test]
#[ignore = "requires new disposable fixture and separate migration role"]
fn reapply_preserves_committed_rows() {
    let mut ddl = migrator();
    let mut app = application();
    // Test runs before business regressions, and deletes only its own row.
    let id = 987654321_i64;
    let bytes = b"versioned\0fixture".as_slice();
    checked(app.execute(
        "INSERT INTO abs_probe.item (scope_id,id,ordinal,name_utf8,quantity) VALUES (1,$1,0,$2,19)",
        &[&id, &bytes],
    ));
    assert_current(&mut ddl);
    let stored: Vec<u8> = checked(
        checked(app.query_one(
            "SELECT name_utf8 FROM abs_probe.item WHERE scope_id=1 AND id=$1",
            &[&id],
        ))
        .try_get(0),
    );
    assert_eq!(stored, bytes);
    assert_eq!(
        checked(app.execute(
            "DELETE FROM abs_probe.item WHERE scope_id=1 AND id=$1",
            &[&id]
        )),
        1
    );
}

#[test]
#[ignore = "requires new disposable fixture and separate migration role"]
fn rejects_unknown_version_and_missing_ledger() {
    let mut ddl = migrator();
    reject_and_restore(
        &mut ddl,
        "UPDATE abs_probe.fixture_marker SET version=2 WHERE version=1",
        "UPDATE abs_probe.fixture_marker SET version=1 WHERE version=2",
    );
    reject_and_restore(
        &mut ddl,
        "ALTER TABLE abs_probe.fixture_marker RENAME TO fixture_marker_unavailable",
        "ALTER TABLE abs_probe.fixture_marker_unavailable RENAME TO fixture_marker",
    );
}

#[test]
#[ignore = "requires new disposable fixture and separate migration role"]
fn rejects_tampered_migration_digest() {
    let mut ddl = migrator();
    assert_current(&mut ddl);
    let original: String = checked(
        checked(ddl.query_one(
            "SELECT migration_sha256 FROM abs_probe.fixture_marker WHERE version=1",
            &[],
        ))
        .try_get(0),
    );
    checked(ddl.execute(
        "UPDATE abs_probe.fixture_marker SET migration_sha256=$1 WHERE version=1",
        &[&"0".repeat(64)],
    ));
    let migration = apply(&mut ddl);
    let readiness = probe();
    checked(ddl.execute(
        "UPDATE abs_probe.fixture_marker SET migration_sha256=$1 WHERE version=1",
        &[&original],
    ));
    assert_eq!(migration, Err(MigrationError::SchemaRejected));
    assert_eq!(readiness, CheckOutcome::FixtureRejected);
    assert_current(&mut ddl);
}

#[test]
#[ignore = "requires new disposable fixture and separate migration role"]
fn rejects_catalog_drift_even_with_unchanged_ledger() {
    let mut ddl = migrator();
    reject_and_restore(
        &mut ddl,
        "ALTER TABLE abs_probe.item ADD COLUMN unexpected bigint",
        "ALTER TABLE abs_probe.item DROP COLUMN unexpected",
    );
    reject_and_restore(
        &mut ddl,
        "ALTER TABLE abs_probe.item DROP CONSTRAINT item_quantity_check",
        "ALTER TABLE abs_probe.item ADD CONSTRAINT item_quantity_check CHECK (quantity >= 0)",
    );
    reject_and_restore(
        &mut ddl,
        "GRANT UPDATE ON abs_probe.fixture_marker TO abs_probe_app",
        "REVOKE UPDATE ON abs_probe.fixture_marker FROM abs_probe_app",
    );
}

#[test]
#[ignore = "requires new disposable fixture and separate migration role"]
fn app_cannot_migrate_or_modify_schema_and_ledger() {
    let mut app = application();
    for sql in [
        "CREATE TABLE abs_probe.forbidden (id int)",
        "CREATE TEMP TABLE forbidden (id int)",
        "ALTER TABLE abs_probe.item ADD COLUMN forbidden int",
        "UPDATE abs_probe.fixture_marker SET version=2",
        "DELETE FROM abs_probe.fixture_marker",
        "SET ROLE abs_probe_migrator",
    ] {
        let error = app
            .batch_execute(sql)
            .expect_err("operational role must not gain DDL privileges");
        assert_eq!(error.code(), Some(&SqlState::INSUFFICIENT_PRIVILEGE));
    }
    assert_eq!(apply(&mut app), Err(MigrationError::SchemaRejected));
    assert_eq!(probe(), CheckOutcome::Ready);
}

#[test]
#[ignore = "requires new disposable fixture and separate migration role"]
fn cooperating_migration_lock_prevents_reentry_and_readiness() {
    let mut owner = migrator();
    let mut contender = migrator();
    assert_current(&mut contender);
    let mut tx = checked(owner.transaction());
    checked(tx.query_one(
        "SELECT pg_catalog.pg_advisory_xact_lock($1)",
        &[&0x41425350474d4947_i64],
    ));
    assert_eq!(apply(&mut contender), Err(MigrationError::Busy));
    assert_eq!(probe(), CheckOutcome::DatabaseUnavailable);
    checked(tx.rollback());
    assert_current(&mut contender);
}
