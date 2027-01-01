//! Read-only fixture identity, version and catalog checks. No database driver
//! or migration capability leaves the isolated proof workspace.
use absoluta_postgres_port::FixtureScope;
use postgres::{Client, GenericClient, IsolationLevel, Transaction};

pub(crate) const VERSION: i32 = 1;
pub(crate) const MIGRATION_SQL: &str = include_str!("../migrations/0001_initial.sql");
pub(crate) const MIGRATION_SHA256: &str =
    "3187f4efe42df04df17fe1aed073a8b857acffa2551fc94458a8e342de2a66f6";
const FINGERPRINT_SQL: &str = include_str!("../migrations/schema_fingerprint.sql");
pub(crate) const MIGRATION_LOCK: i64 = 0x41425350474d4947;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchemaError {
    Rejected,
    Busy,
    Unavailable,
}

pub(crate) fn checked_role(db: &mut impl GenericClient, role: &str) -> Result<(), SchemaError> {
    let row = db.query_one(
        "SELECT current_database()='abs_probe' AND current_user=$1 AND current_setting('server_version_num')::integer=180007
         AND rolcanlogin AND NOT rolsuper AND NOT rolbypassrls AND NOT rolcreatedb AND NOT rolcreaterole
         AND NOT rolreplication AND NOT rolinherit
         AND NOT EXISTS (SELECT 1 FROM pg_catalog.pg_auth_members m WHERE m.member=r.oid)
         FROM pg_catalog.pg_roles r WHERE rolname=current_user",
        &[&role],
    ).map_err(|_| SchemaError::Rejected)?;
    if !row
        .try_get::<_, bool>(0)
        .map_err(|_| SchemaError::Rejected)?
    {
        return Err(SchemaError::Rejected);
    }
    Ok(())
}

pub(crate) fn check_embedded_digest(db: &mut impl GenericClient) -> Result<(), SchemaError> {
    // Pin exact migration bytes, including whitespace. The database computes
    // SHA-256 using its built-in function; no new Rust crypto dependency.
    let digest: String = db
        .query_one(
            "SELECT pg_catalog.encode(pg_catalog.sha256($1::bytea),'hex')",
            &[&MIGRATION_SQL.as_bytes()],
        )
        .and_then(|row| row.try_get(0))
        .map_err(|_| SchemaError::Rejected)?;
    if digest != MIGRATION_SHA256 {
        return Err(SchemaError::Rejected);
    }
    Ok(())
}

pub(crate) fn fingerprint(db: &mut impl GenericClient) -> Result<String, SchemaError> {
    fingerprint_namespace(db, "abs_probe")
}

pub(crate) fn fingerprint_namespace(
    db: &mut impl GenericClient,
    namespace: &str,
) -> Result<String, SchemaError> {
    db.query_one(FINGERPRINT_SQL, &[&namespace])
        .and_then(|row| row.try_get(0))
        .map_err(|_| SchemaError::Rejected)
}

pub(crate) fn verify_schema(db: &mut impl GenericClient) -> Result<(), SchemaError> {
    check_embedded_digest(db)?;
    let owner = db
        .query_one(
            "SELECT pg_catalog.pg_get_userbyid(nspowner)='abs_probe_migrator'
         FROM pg_catalog.pg_namespace WHERE nspname='abs_probe'",
            &[],
        )
        .and_then(|row| row.try_get::<_, bool>(0))
        .map_err(|_| SchemaError::Rejected)?;
    if !owner {
        return Err(SchemaError::Rejected);
    }
    let rows = db
        .query(
            "SELECT version, migration_sha256, schema_sha256 FROM abs_probe.fixture_marker LIMIT 2",
            &[],
        )
        .map_err(|_| SchemaError::Rejected)?;
    let [marker] = rows.as_slice() else {
        return Err(SchemaError::Rejected);
    };
    let version: i32 = marker.try_get(0).map_err(|_| SchemaError::Rejected)?;
    let migration: String = marker.try_get(1).map_err(|_| SchemaError::Rejected)?;
    let recorded: String = marker.try_get(2).map_err(|_| SchemaError::Rejected)?;
    if version != VERSION || migration != MIGRATION_SHA256 || recorded != fingerprint(db)? {
        return Err(SchemaError::Rejected);
    }
    let scopes = db
        .query("SELECT id FROM abs_probe.scope ORDER BY id LIMIT 3", &[])
        .map_err(|_| SchemaError::Rejected)?;
    let ids = scopes
        .iter()
        .map(|row| row.try_get::<_, i64>(0))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| SchemaError::Rejected)?;
    if ids != [1, 2] {
        return Err(SchemaError::Rejected);
    }
    Ok(())
}

fn verify_app_grants(db: &mut impl GenericClient) -> Result<(), SchemaError> {
    let row = db.query_one(
        "SELECT NOT pg_catalog.has_database_privilege(current_user, current_database(), 'CREATE,TEMPORARY')
         AND pg_catalog.has_schema_privilege(current_user,'abs_probe','USAGE')
         AND NOT pg_catalog.has_schema_privilege(current_user,'abs_probe','CREATE')
         AND pg_catalog.has_table_privilege(current_user,'abs_probe.fixture_marker','SELECT')
         AND NOT pg_catalog.has_table_privilege(current_user,'abs_probe.fixture_marker','INSERT,UPDATE,DELETE,TRUNCATE,REFERENCES,TRIGGER')
         AND NOT pg_catalog.has_any_column_privilege(current_user,'abs_probe.fixture_marker','INSERT,UPDATE,REFERENCES')",
        &[],
    ).map_err(|_| SchemaError::Rejected)?;
    if !row
        .try_get::<_, bool>(0)
        .map_err(|_| SchemaError::Rejected)?
    {
        return Err(SchemaError::Rejected);
    }
    Ok(())
}

fn configure_application_session(db: &mut Client) -> Result<(), SchemaError> {
    db.batch_execute("SET search_path=pg_catalog; SET statement_timeout='1500ms'; SET lock_timeout='200ms'; SET idle_in_transaction_session_timeout='5s'; SET transaction_timeout='8s';")
        .map_err(|_| SchemaError::Unavailable)
}

/// Start a read-only repeatable-read fixture transaction; use the same
/// security checks and cooperative migration lock for readiness and reads.
pub(crate) fn begin_application_read(db: &mut Client) -> Result<Transaction<'_>, SchemaError> {
    configure_application_session(db)?;
    db.build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .map_err(|_| SchemaError::Unavailable)
}

/// The writer's first business read must be AFTER acquiring its scope row
/// lock. READ COMMITTED gives that statement a fresh snapshot, even if an
/// earlier cooperating writer committed while we were waiting for the lock.
pub(crate) fn begin_application_write(db: &mut Client) -> Result<Transaction<'_>, SchemaError> {
    configure_application_session(db)?;
    db.build_transaction()
        .isolation_level(IsolationLevel::ReadCommitted)
        .read_only(false)
        .start()
        .map_err(|_| SchemaError::Unavailable)
}

pub(crate) fn verify_application_transaction(
    tx: &mut Transaction<'_>,
    scope: FixtureScope,
) -> Result<(), SchemaError> {
    checked_role(tx, "abs_probe_app")?;
    let locked = tx
        .query_one(
            "SELECT pg_catalog.pg_try_advisory_xact_lock_shared($1)",
            &[&MIGRATION_LOCK],
        )
        .and_then(|row| row.try_get::<_, bool>(0))
        .map_err(|_| SchemaError::Unavailable)?;
    if !locked {
        return Err(SchemaError::Busy);
    }
    verify_schema(tx)?;
    verify_app_grants(tx)?;
    let found = tx
        .query_opt("SELECT id FROM abs_probe.scope WHERE id=$1", &[&scope.id()])
        .map_err(|_| SchemaError::Rejected)?;
    let Some(row) = found else {
        return Err(SchemaError::Rejected);
    };
    if row
        .try_get::<_, i64>(0)
        .map_err(|_| SchemaError::Rejected)?
        != scope.id()
    {
        return Err(SchemaError::Rejected);
    }
    Ok(())
}

/// Application readiness uses a fresh read-only snapshot. A shared advisory
/// transaction lock excludes cooperating migrations; no DDL/write/retry.
pub fn verify_application(db: &mut Client, scope: FixtureScope) -> Result<(), SchemaError> {
    let mut tx = begin_application_read(db)?;
    match verify_application_transaction(&mut tx, scope) {
        Ok(()) => tx.commit().map_err(|_| SchemaError::Unavailable),
        Err(error) => {
            tx.rollback().map_err(|_| SchemaError::Unavailable)?;
            Err(error)
        }
    }
}
