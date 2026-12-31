//! Print a generated F6d.4 candidate artifact.
//!
//! Usage: `candidate_contract openapi` or `candidate_contract client`.

use std::env;
use std::process::ExitCode;

use absoluta_server::contract::{candidate_openapi_json, candidate_typescript_client};

fn main() -> ExitCode {
    match env::args().nth(1).as_deref() {
        Some("openapi") => {
            print!("{}", candidate_openapi_json());
            ExitCode::SUCCESS
        }
        Some("client") => {
            print!("{}", candidate_typescript_client());
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("usage: candidate_contract <openapi|client>");
            ExitCode::from(2)
        }
    }
}
