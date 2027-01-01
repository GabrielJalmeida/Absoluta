//! Operator-only migration for the separate disposable idempotency proof.
use absoluta_postgres_poc::idempotency_schema::apply;
use absoluta_postgres_poc::migration::connect_from_fixture_env;
use std::process::ExitCode;

fn main() -> ExitCode {
    if std::env::args_os().nth(1).is_some() {
        eprintln!("idempotency migration: invalid configuration");
        return ExitCode::FAILURE;
    }
    match connect_from_fixture_env().and_then(|mut db| {
        let outcome = apply(&mut db)?;
        let _ = db.close();
        Ok(outcome)
    }) {
        Ok(outcome) => {
            println!("{outcome:?}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("idempotency migration: {error:?}");
            ExitCode::FAILURE
        }
    }
}
