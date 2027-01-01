//! Isolated driver worker; the supervisor and closed protocols are shared
//! with the experimental host without moving the PostgreSQL driver into it.

use crate::idempotency_transaction::{IdempotentTransaction, Lookup};
use crate::reservation_transaction::{ReservationOutcome, ReservationTransaction};
use crate::schema::{SchemaError, verify_application};
use crate::snapshot::{SnapshotError, SnapshotLimits, read_snapshot};
use crate::transaction::{ProductTransaction, TransactionOutcome};
use absoluta_postgres_port::idempotency_wire as iw;
use absoluta_postgres_port::reservation_receipt::ReservationCommand;
use absoluta_postgres_port::reservation_wire as rw;
use absoluta_postgres_port::snapshot_wire::write_snapshot;
use absoluta_postgres_port::transaction_wire::{self as wire, Candidate, Decision, Resolution};
use absoluta_postgres_port::{
    INVALID, NAME_LIMIT, REJECTED, ROW_LIMIT, TOTAL_TEXT_LIMIT, UNAVAILABLE,
    worker_idempotency_request, worker_reservation_requested, worker_snapshot_limits,
    worker_transaction_requested,
};
use postgres::{Client, Config, NoTls};
use std::io::{Read, Write};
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
    let request = match worker_idempotency_request() {
        Ok(request) => request,
        Err(_) => return INVALID,
    };
    let result = if let Some((key, command, lookup)) = request {
        idempotent_transaction(&config, scope, key, command, lookup)
    } else if worker_reservation_requested() {
        reservation_transaction(&config, scope)
    } else {
        match worker_snapshot_limits() {
            Ok(None) => readiness(&config, scope),
            Ok(Some(limits)) if worker_transaction_requested() => {
                transaction(&config, scope, limits)
            }
            Ok(Some(limits)) => snapshot(&config, scope, limits),
            Err(_) => return INVALID,
        }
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

fn transaction(
    config: &FixtureConfig,
    scope: FixtureScope,
    limits: SnapshotLimits,
) -> Result<(), u8> {
    let mut input = std::io::stdin().lock();
    let mut output = std::io::stdout().lock();
    let resolution = fixture_transaction_session(config, scope, limits, &mut input, &mut output)?;
    wire::write_resolution(&mut output, resolution).map_err(|_| 1)
}

/// Execute the fixed transaction handshake and return only after the driver
/// resolution and connection close. The production worker immediately writes
/// the terminal resolution; the isolated test binary can omit that write.
/// No runtime fault switch is present in the real worker.
#[doc(hidden)]
pub fn fixture_transaction_session(
    config: &FixtureConfig,
    scope: FixtureScope,
    limits: SnapshotLimits,
    input: &mut impl Read,
    output: &mut impl Write,
) -> Result<Resolution, u8> {
    let mut db = connect(config)?;
    let tx = ProductTransaction::begin(&mut db, scope, limits).map_err(|_| UNAVAILABLE)?;
    if wire::write_initial(output, scope, limits, tx.snapshot()).is_err() {
        let _ = tx.rollback();
        return Err(1);
    }
    let outcome = match wire::read_candidate(input, scope, limits) {
        Ok(Candidate::Rollback) => tx.rollback(),
        Ok(Candidate::Stage(candidate)) => {
            let staged = tx.stage(&candidate).map_err(|_| REJECTED)?;
            drop(candidate);
            if wire::write_staged(output, scope, limits, staged.snapshot()).is_err() {
                let _ = staged.rollback();
                return Err(1);
            }
            match wire::read_decision(input) {
                Ok(Decision::Commit) => staged.commit(),
                Ok(Decision::Rollback) => staged.rollback(),
                Err(_) => {
                    let _ = staged.rollback();
                    return Err(INVALID);
                }
            }
        }
        Err(_) => {
            let _ = tx.rollback();
            return Err(INVALID);
        }
    };
    // Successful close is also required before publishing the end result.
    // If transport or cleanup fails, the host must preserve commit ambiguity.
    db.close().map_err(|_| UNAVAILABLE)?;
    Ok(match outcome {
        TransactionOutcome::CommitConfirmed => Resolution::Committed,
        TransactionOutcome::RollbackConfirmed(_) => Resolution::RolledBack,
        _ => Resolution::Uncertain,
    })
}

fn reservation_transaction(config: &FixtureConfig, scope: FixtureScope) -> Result<(), u8> {
    let mut input = std::io::stdin().lock();
    let mut output = std::io::stdout().lock();
    let resolution = fixture_reservation_session(config, scope, &mut input, &mut output)?;
    rw::write_resolution(&mut output, resolution).map_err(|_| 1)
}

/// Closed reservation session; only the fixed stock lock and one candidate.
/// The successful DB acknowledgement and close precede the terminal frame.
#[doc(hidden)]
pub fn fixture_reservation_session(
    config: &FixtureConfig,
    scope: FixtureScope,
    input: &mut impl Read,
    output: &mut impl Write,
) -> Result<Resolution, u8> {
    let mut db = connect(config)?;
    let tx = ReservationTransaction::begin(&mut db, scope).map_err(|_| UNAVAILABLE)?;
    if rw::write_initial(output, scope, tx.snapshot()).is_err() {
        let _ = tx.rollback();
        return Err(1);
    }
    let outcome = match rw::read_candidate(input, scope) {
        Ok(rw::Candidate::Rollback) => tx.rollback(),
        Ok(rw::Candidate::Stage(candidate)) => {
            let staged = tx.stage(&candidate).map_err(|_| REJECTED)?;
            if rw::write_staged(output, scope, staged.snapshot()).is_err() {
                let _ = staged.rollback();
                return Err(1);
            }
            match rw::read_decision(input) {
                Ok(Decision::Commit) => staged.commit(),
                Ok(Decision::Rollback) => staged.rollback(),
                Err(_) => {
                    let _ = staged.rollback();
                    return Err(INVALID);
                }
            }
        }
        Err(_) => {
            let _ = tx.rollback();
            return Err(INVALID);
        }
    };
    db.close().map_err(|_| UNAVAILABLE)?;
    Ok(match outcome {
        ReservationOutcome::CommitConfirmed => Resolution::Committed,
        ReservationOutcome::RollbackConfirmed(_) => Resolution::RolledBack,
        _ => Resolution::Uncertain,
    })
}

fn idempotent_transaction(
    config: &FixtureConfig,
    scope: FixtureScope,
    key: i64,
    command: ReservationCommand,
    lookup_only: bool,
) -> Result<(), u8> {
    let mut input = std::io::stdin().lock();
    let mut output = std::io::stdout().lock();
    let resolution = fixture_idempotency_session(
        config,
        scope,
        key,
        command,
        lookup_only,
        &mut input,
        &mut output,
    )?;
    iw::write_resolution(&mut output, resolution).map_err(|_| 1)
}

/// Separate lookup-only operation refuses any stage in the worker, even if
/// the caller attempts to send one. The host never opens a DB connection.
#[doc(hidden)]
pub fn fixture_idempotency_session(
    config: &FixtureConfig,
    scope: FixtureScope,
    key: i64,
    command: ReservationCommand,
    lookup_only: bool,
    input: &mut impl Read,
    output: &mut impl Write,
) -> Result<Resolution, u8> {
    let mut db = connect(config)?;
    let tx = IdempotentTransaction::begin(&mut db, scope, key, command).map_err(|_| UNAVAILABLE)?;
    let initial = match tx.lookup() {
        Lookup::Missing => iw::Frame::New(tx.snapshot().clone()),
        Lookup::Replay(receipt) => iw::Frame::Replay(receipt.clone()),
        Lookup::Conflict => iw::Frame::Conflict,
    };
    let allow_stage = !lookup_only && matches!(initial, iw::Frame::New(_));
    if iw::write_initial(output, scope, &initial).is_err() {
        let _ = tx.rollback();
        return Err(1);
    }
    let outcome = match iw::read_candidate(input, scope) {
        Ok(None) => tx.rollback(),
        Ok(Some(receipt)) if allow_stage => {
            let staged = tx.stage(&receipt).map_err(|_| REJECTED)?;
            if iw::write_staged(output, scope, staged.receipt()).is_err() {
                let _ = staged.rollback();
                return Err(1);
            }
            match iw::read_decision(input) {
                Ok(Decision::Commit) => staged.commit(),
                Ok(Decision::Rollback) => staged.rollback(),
                Err(_) => {
                    let _ = staged.rollback();
                    return Err(INVALID);
                }
            }
        }
        _ => {
            let _ = tx.rollback();
            return Err(INVALID);
        }
    };
    db.close().map_err(|_| UNAVAILABLE)?;
    Ok(match outcome {
        ReservationOutcome::CommitConfirmed => Resolution::Committed,
        ReservationOutcome::RollbackConfirmed(_) => Resolution::RolledBack,
        _ => Resolution::Uncertain,
    })
}
