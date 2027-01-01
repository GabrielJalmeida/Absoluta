//! Disposable PostgreSQL test only: execute the same transaction session,
//! but deliberately suppress the terminal host response AFTER the database
//! has acknowledged COMMIT and closed its connection. No fault toggle is
//! available in the real worker, and this binary is outside distribution.
use absoluta_postgres_poc::connection::fixture_transaction_session;
use absoluta_postgres_port::transaction_wire::Resolution;
use absoluta_postgres_port::{
    FixtureConfig, FixtureScope, INVALID, worker_snapshot_limits, worker_transaction_requested,
};

fn run() -> u8 {
    if std::env::args_os().nth(1).is_some() || !worker_transaction_requested() {
        return INVALID;
    }
    let Ok(config) = FixtureConfig::from_fixture_env() else {
        return INVALID;
    };
    let Ok(scope) = FixtureScope::from_wire() else {
        return INVALID;
    };
    let Ok(Some(limits)) = worker_snapshot_limits() else {
        return INVALID;
    };
    let result = fixture_transaction_session(
        &config,
        scope,
        limits,
        &mut std::io::stdin().lock(),
        &mut std::io::stdout().lock(),
    );
    match result {
        Ok(Resolution::Committed) => 0, // Deliberately no terminal ACK.
        _ => 1,
    }
}

fn main() -> std::process::ExitCode {
    std::process::ExitCode::from(run())
}
