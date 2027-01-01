//! Operator-only immutable idempotency receipt schema for the disposable
//! reservation fixture. Separate schema, same database/stock transaction.
use crate::migration::{MigrationError, MigrationOutcome};
use crate::schema::{self, SchemaError};
use postgres::{Client, GenericClient, Transaction};

const VERSION: i32 = 1;
const NAMESPACE: &str = "abs_probe_idem";
const SQL: &str = include_str!("../migrations/0001_idempotency_probe.sql");
const DIGEST: &str = "392106933e0df8957c38ad9e38b436368af74e1a4141fa356b6438688df805f5";
const LOCK: i64 = 0x4142534944454d31;

fn check_digest(db: &mut impl GenericClient) -> Result<(), SchemaError> {
    let digest: String = db
        .query_one(
            "SELECT pg_catalog.encode(pg_catalog.sha256($1::bytea),'hex')",
            &[&SQL.as_bytes()],
        )
        .and_then(|row| row.try_get(0))
        .map_err(|_| SchemaError::Rejected)?;
    if digest != DIGEST {
        return Err(SchemaError::Rejected);
    }
    Ok(())
}

fn verify_schema(db: &mut impl GenericClient) -> Result<(), SchemaError> {
    check_digest(db)?;
    let owner = db
        .query_one(
            "SELECT pg_catalog.pg_get_userbyid(nspowner)='abs_probe_migrator'
             FROM pg_catalog.pg_namespace WHERE nspname='abs_probe_idem'",
            &[],
        )
        .and_then(|row| row.try_get::<_, bool>(0))
        .map_err(|_| SchemaError::Rejected)?;
    if !owner {
        return Err(SchemaError::Rejected);
    }
    let markers = db
        .query("SELECT version,migration_sha256,schema_sha256 FROM abs_probe_idem.fixture_marker LIMIT 2", &[])
        .map_err(|_| SchemaError::Rejected)?;
    let [marker] = markers.as_slice() else {
        return Err(SchemaError::Rejected);
    };
    let version: i32 = marker.try_get(0).map_err(|_| SchemaError::Rejected)?;
    let migration: String = marker.try_get(1).map_err(|_| SchemaError::Rejected)?;
    let recorded: String = marker.try_get(2).map_err(|_| SchemaError::Rejected)?;
    if version != VERSION
        || migration != DIGEST
        || recorded != schema::fingerprint_namespace(db, NAMESPACE)?
    {
        return Err(SchemaError::Rejected);
    }
    Ok(())
}

fn verify_grants(db: &mut impl GenericClient) -> Result<(), SchemaError> {
    let allowed = db.query_one(
        "SELECT NOT pg_catalog.has_database_privilege(current_user,current_database(),'CREATE,TEMPORARY')
         AND pg_catalog.has_schema_privilege(current_user,'abs_probe_idem','USAGE')
         AND NOT pg_catalog.has_schema_privilege(current_user,'abs_probe_idem','CREATE')
         AND pg_catalog.has_table_privilege(current_user,'abs_probe_idem.fixture_marker','SELECT')
         AND NOT pg_catalog.has_table_privilege(current_user,'abs_probe_idem.fixture_marker','INSERT,UPDATE,DELETE,TRUNCATE,REFERENCES,TRIGGER')
         AND NOT pg_catalog.has_any_column_privilege(current_user,'abs_probe_idem.fixture_marker','INSERT,UPDATE,REFERENCES')
         AND pg_catalog.has_table_privilege(current_user,'abs_probe_idem.receipt','SELECT')
         AND pg_catalog.has_table_privilege(current_user,'abs_probe_idem.receipt','INSERT')
         AND NOT pg_catalog.has_table_privilege(current_user,'abs_probe_idem.receipt','UPDATE,DELETE,TRUNCATE,REFERENCES,TRIGGER')
         AND NOT pg_catalog.has_any_column_privilege(current_user,'abs_probe_idem.receipt','UPDATE,REFERENCES')", &[],
    ).and_then(|row| row.try_get::<_, bool>(0)).map_err(|_| SchemaError::Rejected)?;
    if !allowed {
        return Err(SchemaError::Rejected);
    }
    Ok(())
}

fn inside(tx: &mut Transaction<'_>) -> Result<MigrationOutcome, MigrationError> {
    schema::checked_role(tx, "abs_probe_migrator")?;
    let locked = tx
        .query_one("SELECT pg_catalog.pg_try_advisory_xact_lock($1)", &[&LOCK])
        .and_then(|row| row.try_get::<_, bool>(0))
        .map_err(|_| MigrationError::Unavailable)?;
    if !locked {
        return Err(MigrationError::Busy);
    }
    check_digest(tx)?;
    let exists = tx
        .query_one(
            "SELECT EXISTS (SELECT 1 FROM pg_catalog.pg_namespace WHERE nspname='abs_probe_idem')",
            &[],
        )
        .and_then(|row| row.try_get::<_, bool>(0))
        .map_err(|_| MigrationError::Unavailable)?;
    if exists {
        verify_schema(tx)?;
        return Ok(MigrationOutcome::AlreadyCurrent);
    }
    tx.batch_execute(SQL)
        .map_err(|_| MigrationError::ExecutionFailed)?;
    let fingerprint = schema::fingerprint_namespace(tx, NAMESPACE)?;
    tx.execute("INSERT INTO abs_probe_idem.fixture_marker (version,migration_sha256,schema_sha256) VALUES ($1,$2,$3)", &[&VERSION,&DIGEST,&fingerprint]).map_err(|_| MigrationError::ExecutionFailed)?;
    verify_schema(tx)?;
    Ok(MigrationOutcome::Applied)
}

/// Explicit operator-only migration using the already isolated fixture
/// connection. Never adopts an unknown schema or runs from an HTTP request.
pub fn apply(db: &mut Client) -> Result<MigrationOutcome, MigrationError> {
    db.batch_execute("SET search_path=pg_catalog; SET statement_timeout='5s'; SET lock_timeout='1s'; SET idle_in_transaction_session_timeout='5s'; SET transaction_timeout='15s';").map_err(|_| MigrationError::Unavailable)?;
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

pub(crate) fn verify_transaction(tx: &mut Transaction<'_>) -> Result<(), SchemaError> {
    schema::checked_role(tx, "abs_probe_app")?;
    let locked = tx
        .query_one(
            "SELECT pg_catalog.pg_try_advisory_xact_lock_shared($1)",
            &[&LOCK],
        )
        .and_then(|row| row.try_get::<_, bool>(0))
        .map_err(|_| SchemaError::Unavailable)?;
    if !locked {
        return Err(SchemaError::Busy);
    }
    verify_schema(tx)?;
    verify_grants(tx)?;
    Ok(())
}
