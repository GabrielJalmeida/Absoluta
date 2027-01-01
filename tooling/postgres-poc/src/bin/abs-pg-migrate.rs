//! Disposable operator-only migration executable; never invoked by the gateway.
use absoluta_postgres_poc::migration::{apply, connect_from_fixture_env};
use std::process::ExitCode;

fn main() -> ExitCode {
    if std::env::args_os().nth(1).is_some() {
        eprintln!("migration: invalid configuration");
        return ExitCode::FAILURE;
    }
    match connect_from_fixture_env().and_then(|mut db| {
        let outcome = apply(&mut db)?;
        // Once COMMIT is confirmed, a close failure cannot turn it into a
        // rollback. This process owns only a disposable operator connection.
        let _ = db.close();
        Ok(outcome)
    }) {
        Ok(outcome) => {
            println!("{outcome:?}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("migration: {error:?}");
            ExitCode::FAILURE
        }
    }
}
