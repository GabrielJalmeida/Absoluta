//! Isolated driver worker; the supervisor and status protocol are shared
//! with the experimental host without moving the PostgreSQL driver into it.

use absoluta_postgres_port::{INVALID, REJECTED, UNAVAILABLE};
use crate::schema::{SchemaError, verify_application};
use postgres::{Client, Config, NoTls};
use std::time::Duration;

pub use absoluta_postgres_port::{
    CheckOutcome, ConfigError, ConnectionPort, FixtureConfig, FixtureScope, PortCounters,
};

/// Internal worker entry; the fixed exit-code protocol carries no driver
/// errors, credentials, SQL, data or identifiers beyond a status category.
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
    match readiness(&config, scope) {
        Ok(()) => 0,
        Err(code) => code,
    }
}

fn readiness(config: &FixtureConfig, scope: FixtureScope) -> Result<(), u8> {
    let mut db: Client = Config::new()
        .host("127.0.0.1")
        .port(config.fixture_port())
        .user("abs_probe_app")
        .dbname("abs_probe")
        .password(config.fixture_password())
        .connect_timeout(Duration::from_secs(3))
        .application_name("absoluta-postgres-connection-poc")
        .connect(NoTls)
        .map_err(|_| UNAVAILABLE)?;
    verify_application(&mut db, scope).map_err(|error| match error {
        SchemaError::Rejected => REJECTED,
        SchemaError::Busy | SchemaError::Unavailable => UNAVAILABLE,
    })?;
    db.close().map_err(|_| UNAVAILABLE)
}
