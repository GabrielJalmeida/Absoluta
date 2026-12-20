mod load;

use absoluta_core::{RuntimeHost, RuntimeLimits, check_program, resolve_program, run_program};

use std::io::Write;

use absoluta_core::{lower_program, parse_program_report};

use absoluta_core::{Diagnostic, DiagnosticCode, FileId, SourceError, SourceFile, lex};

use std::path::{Path, PathBuf};
use std::process::ExitCode;

enum SyntaxMode {
    Ast,
    Lowered,
    Check,
    Run,
}

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);

    let argument = args.next();
    let parameter = args.next();

    if args.next().is_some() {
        return usage_error("unexpected argument");
    }

    match (argument, parameter) {
        (Some(arg), Some(path)) if arg == "run" => {
            inspect_syntax(PathBuf::from(path), SyntaxMode::Run)
        }

        (Some(arg), None) if arg == "run" => usage_error("missing source file"),

        (Some(arg), None)
            if std::path::Path::new(&arg)
                .extension()
                .is_some_and(|ext| ext == "abs") =>
        {
            inspect_syntax(PathBuf::from(arg), SyntaxMode::Run)
        }

        (Some(arg), Some(path)) if arg == "ast" => {
            inspect_syntax(PathBuf::from(path), SyntaxMode::Ast)
        }

        (Some(arg), Some(path)) if arg == "lowered" => {
            inspect_syntax(PathBuf::from(path), SyntaxMode::Lowered)
        }

        (Some(arg), Some(path)) if arg == "check" => {
            inspect_syntax(PathBuf::from(path), SyntaxMode::Check)
        }

        (Some(arg), None) if arg == "ast" || arg == "lowered" || arg == "check" => {
            usage_error("missing source file")
        }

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

        (Some(arg), Some(path)) if arg == "source" => inspect_source(PathBuf::from(path)),

        (Some(arg), None) if arg == "source" => usage_error("missing source file"),

        (Some(arg), Some(path)) if arg == "tokens" => inspect_tokens(PathBuf::from(path)),

        (Some(arg), None) if arg == "tokens" => usage_error("missing source file"),

        (Some(_), Some(_)) => usage_error("unexpected argument"),

        _ => usage_error("unknown argument"),
    }
}

fn load_source_file(path: &Path) -> Result<SourceFile, Diagnostic> {
    let bytes = load::load_source(path).map_err(|error| match error {
        load::LoadError::InvalidExtension => {
            Diagnostic::error(DiagnosticCode::InvalidArgument, "expected .abs file", None)
        }

        load::LoadError::Io(error) => {
            Diagnostic::error(DiagnosticCode::SourceUnavailable, error.to_string(), None)
        }

        load::LoadError::TooLarge => Diagnostic::from(SourceError::TooLarge),
    })?;

    SourceFile::from_bytes(FileId::new(0), path.to_string_lossy().into_owned(), bytes)
        .map_err(Diagnostic::from)
}

fn inspect_source(path: PathBuf) -> ExitCode {
    match load_source_file(&path) {
        Ok(source) => {
            println!("Source loaded: {} bytes", source.len_bytes());
            ExitCode::SUCCESS
        }

        Err(error) => report_error(error),
    }
}

fn inspect_tokens(path: PathBuf) -> ExitCode {
    let source = match load_source_file(&path) {
        Ok(source) => source,
        Err(error) => return report_error(error),
    };

    match lex(&source) {
        Ok(tokens) => {
            for token in tokens {
                let Some(lexeme) = source.slice(token.span) else {
                    return report_diagnostic(
                        Diagnostic::error(
                            DiagnosticCode::InternalError,
                            "invalid token span",
                            None,
                        ),
                        None,
                        5,
                    );
                };

                println!(
                    "{:?} [{}, {}) {:?}",
                    token.kind,
                    token.span.start_byte(),
                    token.span.end_byte(),
                    lexeme,
                );
            }

            ExitCode::SUCCESS
        }

        Err(diagnostic) => {
            let exit_code = if diagnostic.code == DiagnosticCode::InternalError {
                5
            } else {
                2
            };

            report_diagnostic(diagnostic, Some(&source), exit_code)
        }
    }
}

struct StdoutHost;

impl RuntimeHost for StdoutHost {
    fn emit_output(&mut self, text: &str) -> Result<(), String> {
        let mut stdout = std::io::stdout().lock();

        stdout
            .write_all(text.as_bytes())
            .and_then(|()| stdout.flush())
            .map_err(|error| error.to_string())
    }
}

fn inspect_semantics(
    program: absoluta_core::Program,
    source: &SourceFile,
    execute: bool,
) -> ExitCode {
    let lowered = lower_program(program);

    let checked = match resolve_program(lowered).and_then(check_program) {
        Ok(program) => program,

        Err(diagnostic) => {
            let exit = if diagnostic.code == DiagnosticCode::InternalError {
                5
            } else {
                3
            };

            return report_diagnostic(diagnostic, Some(source), exit);
        }
    };

    if !execute {
        println!("Check OK");

        return ExitCode::SUCCESS;
    }

    let mut host = StdoutHost;

    match run_program(&checked, &mut host, RuntimeLimits::default()) {
        Ok(()) => ExitCode::SUCCESS,

        Err(diagnostic) => {
            let exit = if diagnostic.code == DiagnosticCode::InternalError {
                5
            } else {
                4
            };

            report_diagnostic(diagnostic, Some(source), exit)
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
    report_diagnostic(diagnostic, None, 1)
}

fn report_diagnostic(
    diagnostic: Diagnostic,
    source: Option<&SourceFile>,
    exit_code: u8,
) -> ExitCode {
    eprintln!(
        "{}[{}]: {}",
        diagnostic.severity.as_str(),
        diagnostic.code.as_str(),
        diagnostic.message
    );

    if let (Some(source), Some(span)) = (source, diagnostic.primary_span)
        && span.file_id() == source.id()
        && let Some(position) = source.position(span.start_byte())
    {
        eprintln!(
            " --> {:?}:{}:{}",
            source.name(),
            position.line,
            position.column
        );
    }

    ExitCode::from(exit_code)
}

fn inspect_syntax(path: PathBuf, mode: SyntaxMode) -> ExitCode {
    let source = match load_source_file(&path) {
        Ok(source) => source,
        Err(error) => return report_error(error),
    };

    let report = parse_program_report(&source);

    if !report.diagnostics.is_empty() {
        let mut exit_code = 2;

        for diagnostic in report.diagnostics {
            if diagnostic.code == DiagnosticCode::InternalError {
                exit_code = 5;
            }

            let _ = report_diagnostic(diagnostic, Some(&source), exit_code);
        }

        if report.truncated {
            eprintln!("Analysis stopped: diagnostic limit reached");
        }

        return ExitCode::from(exit_code);
    }

    let Some(program) = report.program else {
        return report_diagnostic(
            Diagnostic::error(
                DiagnosticCode::InternalError,
                "missing parsed program",
                None,
            ),
            Some(&source),
            5,
        );
    };

    match mode {
        SyntaxMode::Ast => {
            println!("{program:#?}");

            ExitCode::SUCCESS
        }

        SyntaxMode::Lowered => {
            let lowered = lower_program(program);

            println!("{lowered:#?}");

            ExitCode::SUCCESS
        }

        SyntaxMode::Check => inspect_semantics(program, &source, false),

        SyntaxMode::Run => inspect_semantics(program, &source, true),
    }
}

fn print_help() {
    println!("Absoluta CLI");
    println!();
    println!("Options:");
    println!("  --help      Show help");
    println!("  --version   Show version");
    println!("  source FILE Read source (development only)");
    println!("  tokens FILE Dump tokens (development only)");
    println!("  ast FILE     Inspect AST (development only)");
    println!("  lowered FILE Inspect lowered AST (development only)");
    println!("  check FILE   Validate syntax (syntax only)");
    println!("  check FILE  Validate without execution");
    println!("  run FILE    Execute an Absoluta program");
    println!("  FILE.abs    Execute directly");
}
