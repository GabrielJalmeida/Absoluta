mod input;
mod load;
mod policy;
mod render;

use absoluta_core::{
    InputError, Requirement, RuntimeHost, analyze_effects, check_program, resolve_program,
    run_program_with_capabilities,
};

use policy::Authority;
use std::ffi::OsString;
use std::io::Write;

use absoluta_core::{lower_program, parse_program_report};

use absoluta_core::{Diagnostic, DiagnosticCode, FileId, SourceError, SourceFile, lex};

use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Clone, Copy)]
enum DiagnosticFormat {
    Human,
    Json,
}

#[derive(Clone, Copy)]
enum SyntaxMode {
    Ast,
    Lowered,
    Check,
    Run,
}

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let Some(argument) = args.next() else {
        print_help();
        return ExitCode::SUCCESS;
    };

    if argument == "run" || argument == "check" {
        let Some(path) = args.next() else {
            return usage_error("missing source file");
        };
        let mode = if argument == "run" {
            SyntaxMode::Run
        } else {
            SyntaxMode::Check
        };
        return analysis_command(PathBuf::from(path), mode, args);
    }

    if Path::new(&argument)
        .extension()
        .is_some_and(|ext| ext == "abs")
    {
        return analysis_command(PathBuf::from(argument), SyntaxMode::Run, args);
    }

    let parameter = args.next();
    if args.next().is_some() {
        return usage_error("unexpected argument");
    }

    match (argument.to_str(), parameter) {
        (Some("ast"), Some(path)) => inspect_syntax(PathBuf::from(path), SyntaxMode::Ast),
        (Some("lowered"), Some(path)) => inspect_syntax(PathBuf::from(path), SyntaxMode::Lowered),
        (Some("source"), Some(path)) => inspect_source(PathBuf::from(path)),
        (Some("tokens"), Some(path)) => inspect_tokens(PathBuf::from(path)),
        (Some("ast" | "lowered" | "source" | "tokens"), None) => usage_error("missing source file"),
        (Some("--help"), None) => {
            print_help();
            ExitCode::SUCCESS
        }
        (Some("--version"), None) => {
            println!("Absoluta CLI {}", env!("CARGO_PKG_VERSION"));
            println!("Absoluta Core {}", absoluta_core::VERSION);
            ExitCode::SUCCESS
        }
        (_, Some(_)) => usage_error("unexpected argument"),
        _ => usage_error("unknown argument"),
    }
}

fn analysis_command(
    path: PathBuf,
    mode: SyntaxMode,
    mut args: impl Iterator<Item = OsString>,
) -> ExitCode {
    let mut format = None;
    let mut policy_path = None;

    while let Some(option) = args.next() {
        match option.to_str() {
            Some("--format") => {
                if format.is_some() {
                    return usage_error("duplicate diagnostic format");
                }
                let Some(value) = args.next() else {
                    return usage_error("missing diagnostic format");
                };
                format = match value.to_str() {
                    Some("human") => Some(DiagnosticFormat::Human),
                    Some("json") => Some(DiagnosticFormat::Json),
                    _ => return usage_error("expected diagnostic format: human or json"),
                };
            }
            Some("--policy" | "-p") => {
                if policy_path.is_some() {
                    return usage_error("duplicate policy file");
                }
                let Some(value) = args.next() else {
                    return usage_error("missing policy file");
                };
                if value.is_empty() || value.to_string_lossy().starts_with('-') {
                    return usage_error("missing policy file");
                }
                policy_path = Some(PathBuf::from(value));
            }
            Some("--read" | "-r" | "--write" | "-w") => {
                // Fail closed, rather than accepting a grant that has no
                // corresponding safe filesystem adapter yet.
                return usage_error("filesystem permissions are not implemented yet");
            }
            _ => return usage_error("unexpected argument"),
        }
    }

    inspect_syntax_with_format(
        path,
        mode,
        format.unwrap_or(DiagnosticFormat::Human),
        policy_path.as_deref(),
    )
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

        Err(diagnostic) => report_diagnostic(diagnostic, Some(&source)),
    }
}

struct StdoutHost;

impl RuntimeHost for StdoutHost {
    fn read_input(&mut self, max_bytes: usize) -> Result<Option<Vec<u8>>, InputError> {
        let mut stdin = std::io::stdin().lock();
        input::read_bounded_line(&mut stdin, max_bytes)
    }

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
    path: &Path,
    source: &SourceFile,
    mode: SyntaxMode,
    format: DiagnosticFormat,
    authority: Authority,
    policy_selected: bool,
) -> ExitCode {
    let lowered = lower_program(program);

    let checked = match resolve_program(lowered).and_then(check_program) {
        Ok(program) => program,

        Err(diagnostic) => {
            return report_analysis(
                path,
                Some(source),
                vec![diagnostic],
                false,
                format,
                mode,
                &[],
            );
        }
    };

    if matches!(mode, SyntaxMode::Check) {
        return match analyze_effects(&checked) {
            Ok(requirements) => {
                // A normal check reports requirements without granting anything.
                // With an explicit policy, additionally test its ceiling.
                let diagnostics = if policy_selected {
                    authority
                        .capabilities
                        .preflight(&checked)
                        .err()
                        .into_iter()
                        .collect()
                } else {
                    Vec::new()
                };
                report_analysis(
                    path,
                    Some(source),
                    diagnostics,
                    false,
                    format,
                    mode,
                    &requirements,
                )
            }
            Err(diagnostic) => report_analysis(
                path,
                Some(source),
                vec![diagnostic],
                false,
                format,
                mode,
                &[],
            ),
        };
    }

    let mut host = StdoutHost;

    // Reanalysis and preflight occur in Core; the policy is only a ceiling.
    match run_program_with_capabilities(
        &checked,
        &mut host,
        authority.limits,
        authority.capabilities,
    ) {
        Ok(()) => ExitCode::SUCCESS,

        Err(diagnostic) => report_analysis(
            path,
            Some(source),
            vec![diagnostic],
            false,
            format,
            mode,
            &[],
        ),
    }
}

fn usage_error(message: &str) -> ExitCode {
    report_error(Diagnostic::error(
        DiagnosticCode::InvalidArgument,
        message,
        None,
    ))
}

fn diagnostic_exit_code(code: DiagnosticCode) -> u8 {
    match code {
        DiagnosticCode::InvalidArgument
        | DiagnosticCode::SourceUnavailable
        | DiagnosticCode::InvalidUtf8
        | DiagnosticCode::SourceTooLarge => 1,

        DiagnosticCode::InvalidCharacter
        | DiagnosticCode::UnterminatedString
        | DiagnosticCode::TokenLimit
        | DiagnosticCode::UnexpectedSyntax
        | DiagnosticCode::UndefinedName
        | DiagnosticCode::NameConflict
        | DiagnosticCode::InvalidSignature
        | DiagnosticCode::TypeMismatch
        | DiagnosticCode::UnsupportedFeature => 2,

        DiagnosticCode::ArithmeticOverflow
        | DiagnosticCode::DivisionByZero
        | DiagnosticCode::RuntimeLimit
        | DiagnosticCode::IndexOutOfBounds
        | DiagnosticCode::InvalidInput
        | DiagnosticCode::EndOfInput
        | DiagnosticCode::InputUnavailable => 3,
        DiagnosticCode::InvalidIndentation => 2,
        DiagnosticCode::CapabilityDenied | DiagnosticCode::InvalidPolicy => 4,
        DiagnosticCode::InternalError => 5,
    }
}

fn report_error(diagnostic: Diagnostic) -> ExitCode {
    report_diagnostic(diagnostic, None)
}

fn report_diagnostic(diagnostic: Diagnostic, source: Option<&SourceFile>) -> ExitCode {
    let exit_code = diagnostic_exit_code(diagnostic.code);

    eprintln!(
        "{}[{}]: {}",
        diagnostic.severity.as_str(),
        diagnostic.code.as_str(),
        render::human_message(&diagnostic.message)
    );

    if let (Some(source), Some(span)) = (source, diagnostic.primary_span)
        && span.file_id() == source.id()
        && let Some(position) = source.position(span.start_byte())
    {
        eprintln!(
            " --> {}:{}:{}",
            render::human_message(&format!("{:?}", source.name())),
            position.line,
            position.column
        );
    }

    ExitCode::from(exit_code)
}

fn report_analysis(
    path: &Path,
    source: Option<&SourceFile>,
    diagnostics: Vec<Diagnostic>,
    truncated: bool,
    format: DiagnosticFormat,
    mode: SyntaxMode,
    requirements: &[Requirement],
) -> ExitCode {
    let exit_code = diagnostics
        .iter()
        .map(|diagnostic| diagnostic_exit_code(diagnostic.code))
        .max()
        .unwrap_or(0);

    match (format, mode) {
        (DiagnosticFormat::Json, SyntaxMode::Check) => {
            let file = path.to_string_lossy();

            let report =
                render::check_report(file.as_ref(), source, &diagnostics, truncated, requirements);

            println!("{report}");
        }

        (DiagnosticFormat::Json, SyntaxMode::Run) => {
            let file = path.to_string_lossy();
            let count = diagnostics.len();

            for (index, diagnostic) in diagnostics.iter().enumerate() {
                let report = render::run_diagnostic(
                    file.as_ref(),
                    source,
                    diagnostic,
                    truncated && index + 1 == count,
                );

                eprintln!("{report}");
            }
        }

        _ => {
            if diagnostics.is_empty() && matches!(mode, SyntaxMode::Check) {
                println!("Check OK");
            }

            for diagnostic in diagnostics {
                let _ = report_diagnostic(diagnostic, source);
            }

            if truncated {
                eprintln!("Analysis stopped: diagnostic limit reached");
            }
        }
    }

    ExitCode::from(exit_code)
}

fn inspect_syntax(path: PathBuf, mode: SyntaxMode) -> ExitCode {
    inspect_syntax_with_format(path, mode, DiagnosticFormat::Human, None)
}

fn inspect_syntax_with_format(
    path: PathBuf,
    mode: SyntaxMode,
    format: DiagnosticFormat,
    policy_path: Option<&Path>,
) -> ExitCode {
    let base = Authority::console();
    let authority = if let Some(policy_path) = policy_path {
        match policy::load(policy_path) {
            Ok(policy) => policy.restrict(base),
            Err(error) => {
                return report_analysis(&path, None, vec![error], false, format, mode, &[]);
            }
        }
    } else {
        base
    };

    let source = match load_source_file(&path) {
        Ok(source) => source,

        Err(error) => {
            return report_analysis(&path, None, vec![error], false, format, mode, &[]);
        }
    };

    let report = parse_program_report(&source);

    if !report.diagnostics.is_empty() {
        return report_analysis(
            &path,
            Some(&source),
            report.diagnostics,
            report.truncated,
            format,
            mode,
            &[],
        );
    }

    let Some(program) = report.program else {
        return report_analysis(
            &path,
            Some(&source),
            vec![Diagnostic::error(
                DiagnosticCode::InternalError,
                "missing parsed program",
                None,
            )],
            false,
            format,
            mode,
            &[],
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

        SyntaxMode::Check | SyntaxMode::Run => inspect_semantics(
            program,
            &path,
            &source,
            mode,
            format,
            authority,
            policy_path.is_some(),
        ),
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
    println!("  check FILE  Validate without execution");
    println!("  run FILE    Execute an Absoluta program");
    println!("  FILE.abs    Execute directly");
    println!("  check FILE --format human|json");
    println!("  run FILE --format human|json");
    println!("  FILE.abs --format human|json");
    println!("  --policy FILE, -p FILE   Restrict check/run with an explicit TOML policy");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_diagnostic_exit_codes() {
        let cases = [
            (DiagnosticCode::InvalidArgument, 1),
            (DiagnosticCode::SourceUnavailable, 1),
            (DiagnosticCode::InvalidUtf8, 1),
            (DiagnosticCode::SourceTooLarge, 1),
            (DiagnosticCode::InvalidCharacter, 2),
            (DiagnosticCode::UnterminatedString, 2),
            (DiagnosticCode::TokenLimit, 2),
            (DiagnosticCode::UnexpectedSyntax, 2),
            (DiagnosticCode::UndefinedName, 2),
            (DiagnosticCode::NameConflict, 2),
            (DiagnosticCode::InvalidSignature, 2),
            (DiagnosticCode::TypeMismatch, 2),
            (DiagnosticCode::UnsupportedFeature, 2),
            (DiagnosticCode::ArithmeticOverflow, 3),
            (DiagnosticCode::DivisionByZero, 3),
            (DiagnosticCode::RuntimeLimit, 3),
            (DiagnosticCode::IndexOutOfBounds, 3),
            (DiagnosticCode::InvalidInput, 3),
            (DiagnosticCode::EndOfInput, 3),
            (DiagnosticCode::InputUnavailable, 3),
            (DiagnosticCode::CapabilityDenied, 4),
            (DiagnosticCode::InvalidPolicy, 4),
            (DiagnosticCode::InternalError, 5),
        ];

        for (code, expected) in cases {
            assert_eq!(
                diagnostic_exit_code(code),
                expected,
                "incorrect exit code for {code:?}"
            );
        }
    }
}
