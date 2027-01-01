//! Explicit operator-only migration runner for the disposable fixture.
//! Fixed database, role, loopback endpoint and static SQL. No app credentials
//! or arbitrary migration text are accepted by the command.
use crate::schema::{self, MIGRATION_LOCK, MIGRATION_SHA256, MIGRATION_SQL, SchemaError, VERSION};
use absoluta_postgres_port::FixtureConfig;
use postgres::{Client, Config, NoTls, Transaction};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MigrationOutcome {
    Applied,
    AlreadyCurrent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MigrationError {
    InvalidConfiguration,
    Unavailable,
    SchemaRejected,
    Busy,
    ExecutionFailed,
    RollbackUnconfirmed,
    CommitUnconfirmed,
}

impl From<SchemaError> for MigrationError {
    fn from(error: SchemaError) -> Self {
        match error {
            SchemaError::Rejected => Self::SchemaRejected,
            SchemaError::Busy => Self::Busy,
            SchemaError::Unavailable => Self::Unavailable,
        }
    }
}

/// Only the operator runs this on a freshly provisioned, opt-in fixture.
/// No migration secret is read from the application's environment names.
pub fn connect_from_fixture_env() -> Result<Client, MigrationError> {
    if std::env::var("ABS_PG_MIGRATE_ENABLE").as_deref() != Ok("disposable-v1") {
        return Err(MigrationError::InvalidConfiguration);
    }
    let port = std::env::var("ABS_PG_MIGRATE_PORT")
        .map_err(|_| MigrationError::InvalidConfiguration)?
        .parse::<u16>()
        .map_err(|_| MigrationError::InvalidConfiguration)?;
    let password = std::env::var("ABS_PG_MIGRATE_PASSWORD")
        .map_err(|_| MigrationError::InvalidConfiguration)?;
    let config =
        FixtureConfig::new(port, password).map_err(|_| MigrationError::InvalidConfiguration)?;
    let mut db = Config::new()
        .host("127.0.0.1")
        .port(config.fixture_port())
        .user("abs_probe_migrator")
        .dbname("abs_probe")
        .password(config.fixture_password())
        .connect_timeout(Duration::from_secs(3))
        .application_name("absoluta-postgres-migration-poc")
        .connect(NoTls)
        .map_err(|_| MigrationError::Unavailable)?;
    db.batch_execute("SET search_path=pg_catalog; SET statement_timeout='5s'; SET lock_timeout='1s'; SET idle_in_transaction_session_timeout='5s'; SET transaction_timeout='15s';")
        .map_err(|_| MigrationError::Unavailable)?;
    schema::checked_role(&mut db, "abs_probe_migrator")?;
    Ok(db)
}

fn inside(tx: &mut Transaction<'_>) -> Result<MigrationOutcome, MigrationError> {
    schema::checked_role(tx, "abs_probe_migrator")?;
    let locked = tx
        .query_one(
            "SELECT pg_catalog.pg_try_advisory_xact_lock($1)",
            &[&MIGRATION_LOCK],
        )
        .and_then(|row| row.try_get::<_, bool>(0))
        .map_err(|_| MigrationError::Unavailable)?;
    if !locked {
        return Err(MigrationError::Busy);
    }
    schema::check_embedded_digest(tx)?;
    let exists = tx
        .query_one(
            "SELECT EXISTS (SELECT 1 FROM pg_catalog.pg_namespace WHERE nspname='abs_probe')",
            &[],
        )
        .and_then(|row| row.try_get::<_, bool>(0))
        .map_err(|_| MigrationError::Unavailable)?;
    if exists {
        // Never repair, drop, overwrite or adopt an existing unknown schema.
        schema::verify_schema(tx)?;
        return Ok(MigrationOutcome::AlreadyCurrent);
    }
    tx.batch_execute(MIGRATION_SQL)
        .map_err(|_| MigrationError::ExecutionFailed)?;
    let fingerprint = schema::fingerprint(tx)?;
    tx.execute(
        "INSERT INTO abs_probe.fixture_marker (version,migration_sha256,schema_sha256) VALUES ($1,$2,$3)",
        &[&VERSION, &MIGRATION_SHA256, &fingerprint],
    ).map_err(|_| MigrationError::ExecutionFailed)?;
    schema::verify_schema(tx)?;
    Ok(MigrationOutcome::Applied)
}

/// No retries. An unconfirmed commit is a distinct error, not proof of rollback.
/// An existing compatible schema is a verified no-op, never a destructive reset.
pub fn apply(db: &mut Client) -> Result<MigrationOutcome, MigrationError> {
    db.batch_execute("SET search_path=pg_catalog; SET statement_timeout='5s'; SET lock_timeout='1s'; SET idle_in_transaction_session_timeout='5s'; SET transaction_timeout='15s';")
        .map_err(|_| MigrationError::Unavailable)?;
    let mut tx = db.transaction().map_err(|_| MigrationError::Unavailable)?;
    match inside(&mut tx) {
        Ok(outcome) => {
            tx.commit().map_err(|_| MigrationError::CommitUnconfirmed)?;
            Ok(outcome)
        }
        Err(error) => {
            tx.rollback()
                .map_err(|_| MigrationError::RollbackUnconfirmed)?;
            Err(error)
        }
    }
}
