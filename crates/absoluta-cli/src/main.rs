mod load;

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);

    let argument = args.next();
    let parameter = args.next();

    if args.next().is_some() {
        return usage_error("unexpected argument");
    }

    match (argument, parameter) {
        (None, None) => {
            print_help();
            ExitCode::SUCCESS
        }

        (Some(arg), None) if arg == "--help" => {
            print_help();
            ExitCode::SUCCESS
        }

        (Some(arg), None) if arg == "--version" => {
            println!("Absoluta CLI {}", env!("CARGO_PKG_VERSION"));
            println!("Absoluta Core {}", absoluta_core::VERSION);
            ExitCode::SUCCESS
        }

        (Some(arg), Some(path)) if arg == "source" => {
            let path = PathBuf::from(path);
            inspect_source(path)
        }

        (Some(arg), None) if arg == "source" => usage_error("missing source file"),

        (Some(_), Some(_)) => usage_error("unexpected argument"),

        _ => usage_error("unknown argument"),
    }
}

fn inspect_source(path: PathBuf) -> ExitCode {
    match load::load_source(&path) {
        Ok(bytes) => {
            if std::str::from_utf8(&bytes).is_err() {
                eprintln!("error[ABS-SRC-002]: invalid UTF-8");
                return ExitCode::from(1);
            }

            println!("Source loaded: {} bytes", bytes.len());
            ExitCode::SUCCESS
        }

        Err(error) => {
            match error {
                load::LoadError::InvalidExtension => {
                    eprintln!("error[ABS-CLI-001]: expected .abs file");
                }

                load::LoadError::Io(error) => {
                    eprintln!("error[ABS-SRC-001]: {error}");
                }

                load::LoadError::TooLarge => {
                    eprintln!("error[ABS-SRC-003]: source too large");
                }
            }

            ExitCode::from(1)
        }
    }
}

fn usage_error(message: &str) -> ExitCode {
    eprintln!("error[ABS-CLI-001]: {message}");
    ExitCode::from(1)
}

fn print_help() {
    println!("Absoluta CLI");
    println!();
    println!("Options:");
    println!("  --help      Show help");
    println!("  --version   Show version");
    println!("  source FILE Read source (development only)");
}
