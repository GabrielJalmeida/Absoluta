//! Test binary only: suppress commit ACK after the real DB has confirmed and
//! closed the session. Read-only reconciliation uses the ordinary receipt ACK.
use absoluta_postgres_poc::connection::fixture_idempotency_session;
use absoluta_postgres_port::{
    FixtureConfig, FixtureScope, INVALID,
    idempotency_wire::{self as wire, Resolution},
    worker_idempotency_request,
};
fn run() -> u8 {
    if std::env::args_os().nth(1).is_some() {
        return INVALID;
    }
    let Ok(config) = FixtureConfig::from_fixture_env() else {
        return INVALID;
    };
    let Ok(scope) = FixtureScope::from_wire() else {
        return INVALID;
    };
    let Ok(Some((key, command, lookup))) = worker_idempotency_request() else {
        return INVALID;
    };
    let result = fixture_idempotency_session(
        &config,
        scope,
        key,
        command,
        lookup,
        &mut std::io::stdin().lock(),
        &mut std::io::stdout().lock(),
    );
    match result {
        Ok(Resolution::Committed) if !lookup => 0,
        Ok(resolution) if lookup => {
            u8::from(wire::write_resolution(&mut std::io::stdout().lock(), resolution).is_err())
        }
        _ => 1,
    }
}
fn main() -> std::process::ExitCode {
    std::process::ExitCode::from(run())
}
