//! Isolated driver worker; the supervisor and closed protocols are shared
//! with the experimental host without moving the PostgreSQL driver into it.

use crate::schema::{SchemaError, verify_application};
use crate::snapshot::{SnapshotError, SnapshotLimits, read_snapshot};
use absoluta_postgres_port::snapshot_wire::write_snapshot;
use absoluta_postgres_port::{
    INVALID, NAME_LIMIT, REJECTED, ROW_LIMIT, TOTAL_TEXT_LIMIT, UNAVAILABLE, worker_snapshot_limits,
};
use postgres::{Client, Config, NoTls};
use std::time::Duration;

pub use absoluta_postgres_port::{
    CheckOutcome, ConfigError, ConnectionPort, FixtureConfig, FixtureScope, PortCounters, ReadError,
};

/// Internal worker entry. Readiness remains the default. Only the explicit
/// host operation can return a bounded, scoped read-only frame.
#[doc(hidden)]
pub fn worker_exit_code() -> u8 {
    if std::env::args_os().nth(1).is_some() {
        return INVALID;
    }
    let Ok(config) = FixtureConfig::from_fixture_env() else {
        return INVALID;
    };
    let Ok(scope) = FixtureScope::from_wire() else {
        return INVALID;
    };
    let result = match worker_snapshot_limits() {
        Ok(None) => readiness(&config, scope),
        Ok(Some(limits)) => snapshot(&config, scope, limits),
        Err(_) => return INVALID,
    };
    match result {
        Ok(()) => 0,
        Err(code) => code,
    }
}

fn connect(config: &FixtureConfig) -> Result<Client, u8> {
    Config::new()
        .host("127.0.0.1")
        .port(config.fixture_port())
        .user("abs_probe_app")
        .dbname("abs_probe")
        .password(config.fixture_password())
        .connect_timeout(Duration::from_secs(3))
        .application_name("absoluta-postgres-connection-poc")
        .connect(NoTls)
        .map_err(|_| UNAVAILABLE)
}

fn schema_code(error: SchemaError) -> u8 {
    match error {
        SchemaError::Rejected => REJECTED,
        SchemaError::Busy | SchemaError::Unavailable => UNAVAILABLE,
    }
}

fn readiness(config: &FixtureConfig, scope: FixtureScope) -> Result<(), u8> {
    let mut db = connect(config)?;
    verify_application(&mut db, scope).map_err(schema_code)?;
    db.close().map_err(|_| UNAVAILABLE)
}

fn snapshot(config: &FixtureConfig, scope: FixtureScope, limits: SnapshotLimits) -> Result<(), u8> {
    let mut db = connect(config)?;
    let rows = read_snapshot(&mut db, scope, limits).map_err(|error| match error {
        SnapshotError::Schema(error) => schema_code(error),
        SnapshotError::Unavailable => UNAVAILABLE,
        SnapshotError::RowLimit => ROW_LIMIT,
        SnapshotError::NameLimit => NAME_LIMIT,
        SnapshotError::TotalTextLimit => TOTAL_TEXT_LIMIT,
        SnapshotError::InvalidData => REJECTED,
    })?;
    // The read-only transaction already committed. Close the connection
    // before publishing any bytes, and never serialize driver errors.
    db.close().map_err(|_| UNAVAILABLE)?;
    write_snapshot(&mut std::io::stdout().lock(), scope, limits, &rows).map_err(|_| 1)
}
