//! Synthetic worker for transaction IPC; never connects to PostgreSQL.
use absoluta_postgres_port::reservation::ReservationSnapshot;
use absoluta_postgres_port::reservation_wire as rw;
use absoluta_postgres_port::snapshot::ProductRow;
use absoluta_postgres_port::transaction_wire::{self as wire, Candidate, Decision, Resolution};
use absoluta_postgres_port::{
    FixtureConfig, FixtureScope, INVALID, UNAVAILABLE, worker_reservation_requested,
    worker_snapshot_limits, worker_transaction_requested,
};
use std::io::Write;
use std::process::ExitCode;
use std::time::Duration;

fn run() -> Result<(), u8> {
    let config = FixtureConfig::from_fixture_env().map_err(|_| INVALID)?;
    let scope = FixtureScope::from_wire().map_err(|_| INVALID)?;
    if worker_reservation_requested() {
        return reservation(scope, config.fixture_port());
    }
    let Some(limits) = worker_snapshot_limits().map_err(|_| INVALID)? else {
        return Ok(());
    };
    if !worker_transaction_requested() {
        return Err(INVALID);
    }
    let mode = config.fixture_port();
    let mut input = std::io::stdin().lock();
    let mut output = std::io::stdout().lock();
    let initial = vec![ProductRow {
        id: 5,
        ordinal: 0,
        name: "x".repeat(256 * 1024),
        quantity: 4,
    }];
    wire::write_initial(&mut output, scope, limits, &initial).map_err(|_| 1_u8)?;
    let action = wire::read_candidate(&mut input, scope, limits).map_err(|_| INVALID)?;
    let decision = match action {
        Candidate::Rollback => Decision::Rollback,
        Candidate::Stage(mut rows) => {
            if mode == 2 {
                rows[0].quantity += 1;
            }
            wire::write_staged(&mut output, scope, limits, &rows).map_err(|_| 1_u8)?;
            wire::read_decision(&mut input).map_err(|_| INVALID)?
        }
    };
    if mode == 3 {
        return Err(UNAVAILABLE);
    } // received decision, no ACK
    if mode == 4 {
        std::thread::sleep(Duration::from_secs(20));
    }
    let result = match decision {
        Decision::Commit => Resolution::Committed,
        Decision::Rollback => Resolution::RolledBack,
    };
    if mode == 5 {
        wire::write_resolution(&mut output, Resolution::Uncertain).map_err(|_| 1_u8)?;
    } else {
        wire::write_resolution(&mut output, result).map_err(|_| 1_u8)?;
    }
    if mode == 6 {
        output
            .write_all(b"extra")
            .and_then(|()| output.flush())
            .map_err(|_| 1_u8)?;
    }
    if mode == 7 {
        return Err(UNAVAILABLE);
    }
    Ok(())
}

fn main() -> ExitCode {
    ExitCode::from(run().err().unwrap_or(0))
}

fn reservation(scope: FixtureScope, mode: u16) -> Result<(), u8> {
    let initial = ReservationSnapshot {
        scope,
        product_id: 1,
        total: 10,
        holds: vec![],
    };
    let mut input = std::io::stdin().lock();
    let mut output = std::io::stdout().lock();
    rw::write_initial(&mut output, scope, &initial).map_err(|_| 1_u8)?;
    let decision = match rw::read_candidate(&mut input, scope).map_err(|_| INVALID)? {
        rw::Candidate::Rollback => Decision::Rollback,
        rw::Candidate::Stage(mut state) => {
            if mode == 2 {
                state.holds[0].quantity += 1;
            }
            rw::write_staged(&mut output, scope, &state).map_err(|_| 1_u8)?;
            rw::read_decision(&mut input).map_err(|_| INVALID)?
        }
    };
    if mode == 3 {
        return Err(UNAVAILABLE);
    }
    if mode == 4 {
        std::thread::sleep(Duration::from_secs(20));
    }
    let result = match (mode, decision) {
        (5, _) => Resolution::Uncertain,
        (_, Decision::Commit) => Resolution::Committed,
        (_, Decision::Rollback) => Resolution::RolledBack,
    };
    rw::write_resolution(&mut output, result).map_err(|_| 1_u8)?;
    if mode == 6 {
        output
            .write_all(b"extra")
            .and_then(|()| output.flush())
            .map_err(|_| 1_u8)?;
    }
    if mode == 7 {
        return Err(UNAVAILABLE);
    }
    Ok(())
}
