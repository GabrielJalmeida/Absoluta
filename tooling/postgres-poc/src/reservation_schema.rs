//! Operator-only isolated reservation proof. The original product schema,
//! migration and HTTP catalog are separate and retain their existing behavior.
use crate::migration::{MigrationError, MigrationOutcome};
use crate::schema::{self, SchemaError};
use absoluta_postgres_port::FixtureScope;
use postgres::{Client, GenericClient, Transaction};

const VERSION: i32 = 1;
const NAMESPACE: &str = "abs_probe_reservation";
const SQL: &str = include_str!("../migrations/0001_reservation_probe.sql");
const DIGEST: &str = "13d3ab12892ff3d77bbd1484e84809f121636b2316107592e84fb28c1dbfd5af";
const LOCK: i64 = 0x4142535245535631;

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
             FROM pg_catalog.pg_namespace WHERE nspname='abs_probe_reservation'",
            &[],
        )
        .and_then(|row| row.try_get::<_, bool>(0))
        .map_err(|_| SchemaError::Rejected)?;
    if !owner {
        return Err(SchemaError::Rejected);
    }
    let markers = db
        .query("SELECT version,migration_sha256,schema_sha256 FROM abs_probe_reservation.fixture_marker LIMIT 2", &[])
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
    let stocks = db
        .query(
            "SELECT scope_id,product_id FROM abs_probe_reservation.stock ORDER BY scope_id LIMIT 3",
            &[],
        )
        .map_err(|_| SchemaError::Rejected)?;
    let keys = stocks
        .iter()
        .map(|row| Ok((row.try_get::<_, i64>(0)?, row.try_get::<_, i64>(1)?)))
        .collect::<Result<Vec<_>, postgres::Error>>()
        .map_err(|_| SchemaError::Rejected)?;
    if keys != [(1, 1), (2, 1)] {
        return Err(SchemaError::Rejected);
    }
    Ok(())
}

fn verify_grants(db: &mut impl GenericClient) -> Result<(), SchemaError> {
    let allowed = db.query_one(
        "SELECT NOT pg_catalog.has_database_privilege(current_user,current_database(),'CREATE,TEMPORARY')
         AND pg_catalog.has_schema_privilege(current_user,'abs_probe_reservation','USAGE')
         AND NOT pg_catalog.has_schema_privilege(current_user,'abs_probe_reservation','CREATE')
         AND pg_catalog.has_table_privilege(current_user,'abs_probe_reservation.fixture_marker','SELECT')
         AND NOT pg_catalog.has_table_privilege(current_user,'abs_probe_reservation.fixture_marker','INSERT,UPDATE,DELETE,TRUNCATE,REFERENCES,TRIGGER')
         AND NOT pg_catalog.has_any_column_privilege(current_user,'abs_probe_reservation.fixture_marker','INSERT,UPDATE,REFERENCES')
         AND pg_catalog.has_table_privilege(current_user,'abs_probe_reservation.stock','SELECT')
         AND NOT pg_catalog.has_table_privilege(current_user,'abs_probe_reservation.stock','INSERT,UPDATE,DELETE,TRUNCATE,REFERENCES,TRIGGER')
         AND pg_catalog.has_column_privilege(current_user,'abs_probe_reservation.stock','product_id','UPDATE')
         AND NOT pg_catalog.has_column_privilege(current_user,'abs_probe_reservation.stock','total','UPDATE')
         AND NOT pg_catalog.has_column_privilege(current_user,'abs_probe_reservation.stock','scope_id','UPDATE')
         AND pg_catalog.has_table_privilege(current_user,'abs_probe_reservation.hold','SELECT')
         AND pg_catalog.has_table_privilege(current_user,'abs_probe_reservation.hold','INSERT')
         AND NOT pg_catalog.has_table_privilege(current_user,'abs_probe_reservation.hold','UPDATE,DELETE,TRUNCATE,REFERENCES,TRIGGER')
         AND pg_catalog.has_column_privilege(current_user,'abs_probe_reservation.hold','active','UPDATE')
         AND NOT pg_catalog.has_column_privilege(current_user,'abs_probe_reservation.hold','scope_id','UPDATE')
         AND NOT pg_catalog.has_column_privilege(current_user,'abs_probe_reservation.hold','product_id','UPDATE')
         AND NOT pg_catalog.has_column_privilege(current_user,'abs_probe_reservation.hold','id','UPDATE')
         AND NOT pg_catalog.has_column_privilege(current_user,'abs_probe_reservation.hold','ordinal','UPDATE')
         AND NOT pg_catalog.has_column_privilege(current_user,'abs_probe_reservation.hold','quantity','UPDATE')", &[],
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
        .query_one("SELECT EXISTS (SELECT 1 FROM pg_catalog.pg_namespace WHERE nspname='abs_probe_reservation')", &[])
        .and_then(|row| row.try_get::<_, bool>(0))
        .map_err(|_| MigrationError::Unavailable)?;
    if exists {
        verify_schema(tx)?;
        return Ok(MigrationOutcome::AlreadyCurrent);
    }
    tx.batch_execute(SQL)
        .map_err(|_| MigrationError::ExecutionFailed)?;
    let fingerprint = schema::fingerprint_namespace(tx, NAMESPACE)?;
    tx.execute("INSERT INTO abs_probe_reservation.fixture_marker (version,migration_sha256,schema_sha256) VALUES ($1,$2,$3)", &[&VERSION,&DIGEST,&fingerprint]).map_err(|_| MigrationError::ExecutionFailed)?;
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

pub(crate) fn verify_transaction(
    tx: &mut Transaction<'_>,
    scope: FixtureScope,
) -> Result<(), SchemaError> {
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
    let found = tx
        .query_opt(
            "SELECT product_id FROM abs_probe_reservation.stock WHERE scope_id=$1 AND product_id=1",
            &[&scope.id()],
        )
        .map_err(|_| SchemaError::Rejected)?;
    let Some(row) = found else {
        return Err(SchemaError::Rejected);
    };
    if row
        .try_get::<_, i64>(0)
        .map_err(|_| SchemaError::Rejected)?
        != 1
    {
        return Err(SchemaError::Rejected);
    }
    Ok(())
}

/// Fresh readiness only. No data mutation, booking, cancellation or public
/// endpoint yet; the original product gateway never calls this.
pub fn verify_application(db: &mut Client, scope: FixtureScope) -> Result<(), SchemaError> {
    let mut tx = schema::begin_application_read(db)?;
    match verify_transaction(&mut tx, scope) {
        Ok(()) => tx.commit().map_err(|_| SchemaError::Unavailable),
        Err(error) => {
            tx.rollback().map_err(|_| SchemaError::Unavailable)?;
            Err(error)
        }
    }
}
