//! Real, disposable storage proof only. No .abs business invocation or
//! public API; run sequentially with the separate migration role.
use absoluta_postgres_poc::migration::{
    MigrationError, MigrationOutcome, connect_from_fixture_env,
};
use absoluta_postgres_poc::{reservation_schema, schema};
use absoluta_postgres_port::{FixtureConfig, FixtureScope};
use postgres::{Client, Config, GenericClient, NoTls, error::SqlState};
use std::time::Duration;

fn checked<T>(result: Result<T, postgres::Error>) -> T {
    result.unwrap_or_else(|error| {
        panic!(
            "reservation fixture: SQLSTATE {:?}",
            error.code().map(SqlState::code)
        )
    })
}

fn migrator() -> Client {
    connect_from_fixture_env().expect("disposable migration role required")
}

fn application() -> Client {
    let settings = FixtureConfig::from_fixture_env().unwrap();
    let mut db = checked(
        Config::new()
            .host("127.0.0.1")
            .port(settings.fixture_port())
            .user("abs_probe_app")
            .dbname("abs_probe")
            .password(settings.fixture_password())
            .connect_timeout(Duration::from_secs(3))
            .connect(NoTls),
    );
    reservation_schema::verify_application(&mut db, FixtureScope::A).unwrap();
    db
}

fn rejected<T>(result: Result<T, postgres::Error>, expected: &SqlState) {
    match result {
        Ok(_) => panic!("unexpected successful fixture operation"),
        Err(error) => assert_eq!(error.code(), Some(expected)),
    }
}

fn insert(
    db: &mut impl GenericClient,
    scope: i64,
    product: i64,
    id: i64,
    ordinal: i64,
    qty: i64,
    active: bool,
) -> Result<u64, postgres::Error> {
    db.execute("INSERT INTO abs_probe_reservation.hold(scope_id,product_id,id,ordinal,quantity,active) VALUES($1,$2,$3,$4,$5,$6)", &[&scope,&product,&id,&ordinal,&qty,&active])
}

fn reset_fixture(db: &mut Client) {
    // Only the disposable migrator performs fixture cleanup between tests.
    checked(db.execute(
        "DELETE FROM abs_probe_reservation.hold WHERE scope_id IN (1,2)",
        &[],
    ));
}

fn snapshot(db: &mut impl GenericClient, scope: i64) -> Vec<(i64, i64, i64, bool)> {
    checked(db.query("SELECT id,ordinal,quantity,active FROM abs_probe_reservation.hold WHERE scope_id=$1 AND product_id=1 ORDER BY ordinal LIMIT 33", &[&scope])).into_iter().map(|row| (checked(row.try_get(0)),checked(row.try_get(1)),checked(row.try_get(2)),checked(row.try_get(3)))).collect()
}

fn lock(db: &mut impl GenericClient, scope: i64) -> Result<i64, postgres::Error> {
    db.query_one("SELECT total FROM abs_probe_reservation.stock WHERE scope_id=$1 AND product_id=1 FOR UPDATE", &[&scope]).and_then(|row| row.try_get(0))
}

#[test]
#[ignore = "requires disposable reservation schema and migration role"]
fn migration_noop_preserves_rows_and_original_gateway_schema() {
    let mut ddl = migrator();
    let mut app = application();
    reset_fixture(&mut ddl);
    checked(insert(&mut app, 1, 1, i64::MAX, 0, i64::MAX, false));
    assert_eq!(
        reservation_schema::apply(&mut ddl),
        Ok(MigrationOutcome::AlreadyCurrent)
    );
    assert_eq!(snapshot(&mut app, 1), vec![(i64::MAX, 0, i64::MAX, false)]);
    assert_eq!(
        reservation_schema::verify_application(&mut app, FixtureScope::B),
        Ok(())
    );
    assert_eq!(
        schema::verify_application(&mut app, FixtureScope::A),
        Ok(())
    );
    reset_fixture(&mut ddl);
}

#[test]
#[ignore = "requires disposable reservation schema and migration role"]
fn identity_ordinal_quantity_constraints_and_retained_history() {
    let mut ddl = migrator();
    let mut app = application();
    reset_fixture(&mut ddl);
    checked(insert(&mut app, 1, 1, 1, 0, 2, true));
    checked(insert(&mut app, 2, 1, 1, 0, 3, true));
    rejected(
        insert(&mut app, 1, 1, 1, 1, 1, true),
        &SqlState::UNIQUE_VIOLATION,
    );
    rejected(
        insert(&mut app, 1, 1, 2, 0, 1, true),
        &SqlState::UNIQUE_VIOLATION,
    );
    for (id, ordinal, qty) in [(0, 1, 1), (2, -1, 1), (2, 32, 1), (2, 1, 0), (2, 1, -1)] {
        rejected(
            insert(&mut app, 1, 1, id, ordinal, qty, true),
            &SqlState::CHECK_VIOLATION,
        );
    }
    rejected(
        insert(&mut app, 3, 1, 3, 0, 1, true),
        &SqlState::FOREIGN_KEY_VIOLATION,
    );
    rejected(
        insert(&mut app, 1, 2, 3, 1, 1, true),
        &SqlState::FOREIGN_KEY_VIOLATION,
    );
    assert_eq!(checked(app.execute("UPDATE abs_probe_reservation.hold SET active=false WHERE scope_id=1 AND product_id=1 AND id=1",&[])),1);
    rejected(
        insert(&mut app, 1, 1, 1, 1, 2, true),
        &SqlState::UNIQUE_VIOLATION,
    );
    for ordinal in 1..32 {
        checked(insert(&mut app, 1, 1, ordinal + 1, ordinal, 1, false));
    }
    assert_eq!(snapshot(&mut app, 1).len(), 32);
    assert_eq!(snapshot(&mut app, 1)[0], (1, 0, 2, false));
    rejected(
        insert(&mut app, 1, 1, 33, 32, 1, false),
        &SqlState::CHECK_VIOLATION,
    );
    assert_eq!(snapshot(&mut app, 2), vec![(1, 0, 3, true)]);
    reset_fixture(&mut ddl);
}

#[test]
#[ignore = "requires disposable reservation schema and migration role"]
fn operational_role_cannot_edit_physical_total_or_erase_ledger() {
    let mut app = application();
    for sql in [
        "CREATE TABLE abs_probe_reservation.forbidden (id int)",
        "UPDATE abs_probe_reservation.stock SET total=999 WHERE scope_id=1",
        "UPDATE abs_probe_reservation.stock SET scope_id=2 WHERE scope_id=1",
        "DELETE FROM abs_probe_reservation.stock WHERE scope_id=1",
        "UPDATE abs_probe_reservation.hold SET quantity=999 WHERE scope_id=1",
        "UPDATE abs_probe_reservation.hold SET id=999 WHERE scope_id=1",
        "UPDATE abs_probe_reservation.hold SET ordinal=31 WHERE scope_id=1",
        "DELETE FROM abs_probe_reservation.hold WHERE scope_id=1",
        "UPDATE abs_probe_reservation.fixture_marker SET version=2",
    ] {
        rejected(app.batch_execute(sql), &SqlState::INSUFFICIENT_PRIVILEGE);
    }
    rejected(
        app.batch_execute("UPDATE abs_probe_reservation.stock SET product_id=2 WHERE scope_id=1"),
        &SqlState::CHECK_VIOLATION,
    );
    assert_eq!(
        reservation_schema::apply(&mut app),
        Err(MigrationError::SchemaRejected)
    );
}

#[test]
#[ignore = "requires disposable reservation schema and migration role"]
fn drift_is_rejected_without_repair_and_old_schema_still_works() {
    let mut ddl = migrator();
    let mut app = application();
    for (change, restore) in [
        (
            "UPDATE abs_probe_reservation.fixture_marker SET version=2",
            "UPDATE abs_probe_reservation.fixture_marker SET version=1",
        ),
        (
            "ALTER TABLE abs_probe_reservation.hold ADD COLUMN unexpected bigint",
            "ALTER TABLE abs_probe_reservation.hold DROP COLUMN unexpected",
        ),
        (
            "GRANT DELETE ON abs_probe_reservation.hold TO abs_probe_app",
            "REVOKE DELETE ON abs_probe_reservation.hold FROM abs_probe_app",
        ),
    ] {
        checked(ddl.batch_execute(change));
        let migrate = reservation_schema::apply(&mut ddl);
        let ready = reservation_schema::verify_application(&mut app, FixtureScope::A);
        let old = schema::verify_application(&mut app, FixtureScope::A);
        checked(ddl.batch_execute(restore));
        assert_eq!(migrate, Err(MigrationError::SchemaRejected));
        assert_eq!(ready, Err(schema::SchemaError::Rejected));
        assert_eq!(old, Ok(()));
        assert_eq!(
            reservation_schema::apply(&mut ddl),
            Ok(MigrationOutcome::AlreadyCurrent)
        );
        assert_eq!(
            reservation_schema::verify_application(&mut app, FixtureScope::A),
            Ok(())
        );
    }
}

#[test]
#[ignore = "requires disposable reservation schema and migration role"]
fn migration_lock_and_stock_lock_are_independent_and_scoped() {
    let mut ddl = migrator();
    let mut competing = migrator();
    let mut app_a = application();
    let mut app_b = application();
    let mut migrate = checked(ddl.transaction());
    checked(migrate.query_one(
        "SELECT pg_catalog.pg_advisory_xact_lock($1)",
        &[&0x4142535245535631_i64],
    ));
    assert_eq!(
        reservation_schema::apply(&mut competing),
        Err(MigrationError::Busy)
    );
    assert_eq!(
        reservation_schema::verify_application(&mut app_a, FixtureScope::A),
        Err(schema::SchemaError::Busy)
    );
    assert_eq!(
        schema::verify_application(&mut app_a, FixtureScope::A),
        Ok(())
    );
    checked(migrate.rollback());
    assert_eq!(
        reservation_schema::apply(&mut competing),
        Ok(MigrationOutcome::AlreadyCurrent)
    );

    reset_fixture(&mut ddl);
    let mut a = checked(app_a.transaction());
    assert_eq!(checked(lock(&mut a, 1)), 10);
    checked(insert(&mut a, 1, 1, 1, 0, 2, true));
    let mut blocked = checked(app_b.transaction());
    rejected(lock(&mut blocked, 1), &SqlState::LOCK_NOT_AVAILABLE);
    checked(blocked.rollback());
    let mut b = checked(app_b.transaction());
    assert_eq!(checked(lock(&mut b, 2)), 20);
    checked(insert(&mut b, 2, 1, 1, 0, 3, true));
    checked(b.commit());
    assert!(snapshot(&mut app_b, 1).is_empty());
    checked(a.commit());
    let mut later = checked(app_b.transaction());
    assert_eq!(checked(lock(&mut later, 1)), 10);
    assert_eq!(snapshot(&mut later, 1), vec![(1, 0, 2, true)]);
    assert_eq!(snapshot(&mut later, 2), vec![(1, 0, 3, true)]);
    checked(later.rollback());
    reset_fixture(&mut ddl);
}
