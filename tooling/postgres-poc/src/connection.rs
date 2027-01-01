//! Isolated driver worker; the supervisor and status protocol are shared
//! with the experimental host without moving the PostgreSQL driver into it.

use absoluta_postgres_port::{INVALID, REJECTED, UNAVAILABLE};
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
    db.batch_execute("SET statement_timeout='1500ms'; SET lock_timeout='200ms'; SET idle_in_transaction_session_timeout='5s'; SET transaction_timeout='8s';").map_err(|_| UNAVAILABLE)?;
    let role = db.query_one("SELECT current_database()='abs_probe' AND current_user='abs_probe_app' AND NOT rolsuper AND NOT rolbypassrls AND NOT rolcreatedb AND NOT rolcreaterole FROM pg_roles WHERE rolname=current_user", &[]).map_err(|_| REJECTED)?;
    if !role.try_get::<_, bool>(0).map_err(|_| REJECTED)? {
        return Err(REJECTED);
    }
    let marker = db
        .query_one("SELECT version FROM abs_probe.fixture_marker", &[])
        .map_err(|_| REJECTED)?;
    if marker.try_get::<_, i32>(0).map_err(|_| REJECTED)? != 1 {
        return Err(REJECTED);
    }
    let found = db
        .query_opt("SELECT id FROM abs_probe.scope WHERE id=$1", &[&scope.id()])
        .map_err(|_| REJECTED)?;
    let Some(row) = found else {
        return Err(REJECTED);
    };
    if row.try_get::<_, i64>(0).map_err(|_| REJECTED)? != scope.id() {
        return Err(REJECTED);
    }
    db.close().map_err(|_| UNAVAILABLE)
}
