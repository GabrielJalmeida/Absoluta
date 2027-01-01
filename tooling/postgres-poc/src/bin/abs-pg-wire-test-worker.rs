//! Synthetic subprocess for the isolated transport tests. Never connects
//! to any service; fixture port selects a failure case, not a network port.
use absoluta_postgres_port::snapshot::{ProductRow, SnapshotLimits};
use absoluta_postgres_port::snapshot_wire::write_snapshot;
use absoluta_postgres_port::{
    FixtureConfig, FixtureScope, INVALID, UNAVAILABLE, worker_snapshot_limits,
};
use std::io::Write;
use std::process::ExitCode;
use std::time::Duration;

fn run() -> u8 {
    let Ok(config) = FixtureConfig::from_fixture_env() else {
        return INVALID;
    };
    let Ok(scope) = FixtureScope::from_wire() else {
        return INVALID;
    };
    let Ok(limits) = worker_snapshot_limits() else {
        return INVALID;
    };
    let Some(limits) = limits else {
        return 0;
    };
    let mut output = std::io::stdout().lock();
    let large = || {
        vec![ProductRow {
            id: i64::MAX,
            ordinal: 7,
            name: "x".repeat(256 * 1024),
            quantity: i64::MAX,
        }]
    };
    let emit = |output: &mut std::io::StdoutLock<'_>, scope, limits, rows: &[ProductRow]| {
        write_snapshot(output, scope, limits, rows).is_ok()
    };
    match config.fixture_port() {
        1 => {
            if emit(&mut output, scope, limits, &large()) {
                0
            } else {
                1
            }
        }
        2 => {
            let _ = output.write_all(b"ABSP");
            0
        }
        3 => {
            let other = if scope == FixtureScope::A {
                FixtureScope::B
            } else {
                FixtureScope::A
            };
            if emit(&mut output, other, limits, &[]) {
                0
            } else {
                1
            }
        }
        4 => {
            if !emit(&mut output, scope, limits, &[]) {
                return 1;
            }
            let _ = output.write_all(b"extra");
            let _ = output.flush();
            0
        }
        5 => {
            let _ = output.write_all(b"ABSPG001");
            let _ = output.write_all(&[scope.id() as u8]);
            let _ = output.write_all(&u32::MAX.to_le_bytes());
            let _ = output.write_all(&0_u32.to_le_bytes());
            let _ = output.flush();
            0
        }
        6 => {
            let _ = emit(&mut output, scope, limits, &[]);
            UNAVAILABLE
        }
        7 => {
            let _ = output.write_all(b"ABSP");
            let _ = output.flush();
            std::thread::sleep(Duration::from_secs(20));
            0
        }
        8 => {
            let _ = emit(&mut output, scope, SnapshotLimits::default(), &large());
            std::thread::sleep(Duration::from_secs(20));
            0
        }
        _ => INVALID,
    }
}

fn main() -> ExitCode {
    ExitCode::from(run())
}
