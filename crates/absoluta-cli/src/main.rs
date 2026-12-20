mod load;

use absoluta_core::{Diagnostic, DiagnosticCode, FileId, SourceError, SourceFile};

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
            let source =
                SourceFile::from_bytes(FileId::new(0), path.to_string_lossy().into_owned(), bytes);

            match source {
                Ok(source) => {
                    println!("Source loaded: {} bytes", source.len_bytes());
                    ExitCode::SUCCESS
                }

                Err(error) => report_error(Diagnostic::from(error)),
            }
        }

        Err(error) => {
            let diagnostic = match error {
                load::LoadError::InvalidExtension => {
                    Diagnostic::error(DiagnosticCode::InvalidArgument, "expected .abs file", None)
                }

                load::LoadError::Io(error) => {
                    Diagnostic::error(DiagnosticCode::SourceUnavailable, error.to_string(), None)
                }

                load::LoadError::TooLarge => Diagnostic::from(SourceError::TooLarge),
            };

            report_error(diagnostic)
        }
    }
}

fn usage_error(message: &str) -> ExitCode {
    report_error(Diagnostic::error(
        DiagnosticCode::InvalidArgument,
        message,
        None,
    ))
}

fn report_error(diagnostic: Diagnostic) -> ExitCode {
    eprintln!(
        "{}[{}]: {}",
        diagnostic.severity.as_str(),
        diagnostic.code.as_str(),
        diagnostic.message
    );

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
