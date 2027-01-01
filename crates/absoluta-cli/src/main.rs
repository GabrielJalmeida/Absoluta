mod ai_profiles;
#[cfg(all(feature = "experimental-files", any(windows, unix)))]
mod files_admin;
#[cfg(all(feature = "experimental-files", any(windows, unix)))]
mod files_run;
mod input;
mod load;
mod policy;
mod render;
mod simulation;

use absoluta_core::{
    FileDryRunReport, InputError, Requirement, RuntimeHost, analyze_effects, check_program,
    check_program_for_ai_simulation, dry_run_program, resolve_program,
    run_program_with_capabilities,
};

use policy::Authority;
use std::ffi::OsString;
use std::io::Write;

use absoluta_core::{lower_program, parse_program_report};

use absoluta_core::{Diagnostic, DiagnosticCode, FileId, SourceError, SourceFile, StmtKind, lex};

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
    DryRun,
}

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let Some(argument) = args.next() else {
        print_help();
        return ExitCode::SUCCESS;
    };

    if let Some(verb @ ("list" | "set" | "show")) = argument.to_str() {
        return ai_profiles::command(verb, args);
    }

    if argument == "files" {
        #[cfg(all(feature = "experimental-files", any(windows, unix)))]
        return files_admin::command(args);
        #[cfg(not(all(feature = "experimental-files", any(windows, unix))))]
        return usage_error("experimental filesystem administration is disabled");
    }

    if argument == "run" || argument == "check" || argument == "simulate" {
        let Some(path) = args.next() else {
            return usage_error("missing source file");
        };
        let mode = if argument == "run" {
            SyntaxMode::Run
        } else if argument == "simulate" {
            SyntaxMode::DryRun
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
    mut mode: SyntaxMode,
    mut args: impl Iterator<Item = OsString>,
) -> ExitCode {
    let mut format = None;
    let mut policy_path = None;
    let mut simulation_path = None;
    #[cfg(all(feature = "experimental-files", any(windows, unix)))]
    let mut file_grants = absoluta_core::file_scope::FileGrants::default();
    #[cfg(all(feature = "experimental-files", any(windows, unix)))]
    let mut grant_count = 0;
    #[cfg(all(feature = "experimental-files", any(windows, unix)))]
    let mut ai_profile = None;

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
            Some("--with") => {
                if simulation_path.is_some() {
                    return usage_error("duplicate simulation file");
                }
                let Some(value) = args.next() else {
                    return usage_error("missing simulation file");
                };
                if value.is_empty() || value.to_string_lossy().starts_with('-') {
                    return usage_error("missing simulation file");
                }
                simulation_path = Some(PathBuf::from(value));
            }
            Some("--dry-run") => {
                if !matches!(mode, SyntaxMode::Run) {
                    return usage_error("--dry-run is only accepted once on run or FILE.abs");
                }
                mode = SyntaxMode::DryRun;
            }
            Some("--ai") => {
                #[cfg(all(feature = "experimental-files", any(windows, unix)))]
                {
                    if ai_profile.is_some() {
                        return usage_error("duplicate AI authorization");
                    }
                    let Some(value) = args.next() else {
                        return usage_error("missing AI provider");
                    };
                    let Some(profile) = value
                        .to_str()
                        .and_then(absoluta_core::ai::profile::Profile::parse)
                    else {
                        return usage_error("unknown AI provider");
                    };
                    ai_profile = Some(profile);
                }
                #[cfg(not(all(feature = "experimental-files", any(windows, unix))))]
                return usage_error("real AI execution is not enabled in this build");
            }
            Some("--read" | "-r" | "--write" | "-w") => {
                #[cfg(all(feature = "experimental-files", any(windows, unix)))]
                {
                    use absoluta_core::file_scope::{FileOperation, MAX_FILE_GRANTS, RelativePath};
                    grant_count += 1;
                    if grant_count > MAX_FILE_GRANTS {
                        return usage_error("too many filesystem grants");
                    }
                    let Some(value) = args.next() else {
                        return usage_error("missing filesystem grant directory");
                    };
                    let Some(value) = value.to_str().filter(|value| !value.starts_with('-')) else {
                        return usage_error("expected a relative UTF-8 grant directory");
                    };
                    let Ok(root) = RelativePath::parse(value) else {
                        return usage_error("invalid filesystem grant directory");
                    };
                    let operation = if matches!(option.to_str(), Some("--read" | "-r")) {
                        FileOperation::Read
                    } else {
                        FileOperation::WriteNew
                    };
                    if file_grants.grant_directory(operation, root).is_err() {
                        return usage_error("invalid filesystem grant set");
                    }
                }
                #[cfg(not(all(feature = "experimental-files", any(windows, unix))))]
                return usage_error("filesystem permissions are not implemented in this build");
            }
            _ => return usage_error("unexpected argument"),
        }
    }

    if simulation_path.is_some() && !matches!(mode, SyntaxMode::DryRun) {
        return usage_error("--with requires simulate");
    }

    #[cfg(all(feature = "experimental-files", any(windows, unix)))]
    if grant_count != 0 || ai_profile.is_some() {
        if !matches!(mode, SyntaxMode::Run) || simulation_path.is_some() {
            return usage_error(if ai_profile.is_some() {
                "AI grants require real experimental run"
            } else {
                "filesystem grants require real experimental run"
            });
        }
        return files_run::execute(
            &path,
            format.unwrap_or(DiagnosticFormat::Human),
            policy_path.as_deref(),
            &file_grants,
            ai_profile,
        );
    }

    inspect_syntax_with_format(
        path,
        mode,
        format.unwrap_or(DiagnosticFormat::Human),
        policy_path.as_deref(),
        simulation_path.as_deref(),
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

struct ExecutionOptions<'a> {
    authority: Authority,
    policy_selected: bool,
    simulation_path: Option<&'a Path>,
}

fn inspect_semantics(
    program: absoluta_core::Program,
    path: &Path,
    source: &SourceFile,
    mode: SyntaxMode,
    format: DiagnosticFormat,
    options: ExecutionOptions<'_>,
) -> ExitCode {
    let ExecutionOptions {
        authority,
        policy_selected,
        simulation_path,
    } = options;
    let lowered = lower_program(program);

    // Static validation uses the non-live checked representation, never a live host.
    let check = if matches!(mode, SyntaxMode::Check)
        || (matches!(mode, SyntaxMode::DryRun) && simulation_path.is_some())
    {
        check_program_for_ai_simulation
    } else {
        check_program
    };
    let checked = match resolve_program(lowered).and_then(check) {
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

    if matches!(mode, SyntaxMode::DryRun) {
        // No live adapter is constructed, and stdin is not a fixture source.
        let mut report = if let Some(simulation_path) = simulation_path {
            let simulation = match simulation::load(simulation_path) {
                Ok(simulation) => simulation,
                Err(error) => {
                    return report_analysis(
                        path,
                        Some(source),
                        vec![error],
                        false,
                        format,
                        mode,
                        &[],
                    );
                }
            };
            simulation.run(
                &checked,
                authority.limits,
                authority.capabilities,
                policy_selected,
            )
        } else {
            // No implicit fixtures or grants, even if a file with a
            // conventional name happens to exist beside the program.
            FileDryRunReport {
                dry_run: dry_run_program(&checked, &[], authority.limits, authority.capabilities),
                file_records: Vec::new(),
                missing_file_fixture: false,
            }
        };
        let diagnostics = report.dry_run.diagnostic.take().into_iter().collect();
        return report_dry_run(
            path,
            Some(source),
            diagnostics,
            false,
            format,
            Some(&report),
        );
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
        | DiagnosticCode::InputUnavailable
        | DiagnosticCode::FileOperationFailed
        | DiagnosticCode::AiOperationFailed => 3,
        DiagnosticCode::InvalidIndentation => 2,
        DiagnosticCode::CapabilityDenied | DiagnosticCode::InvalidPolicy => 4,
        DiagnosticCode::InternalError => 5,
        DiagnosticCode::DryRunIncomplete | DiagnosticCode::FileOutcomeUnknown => 6,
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

fn report_dry_run(
    path: &Path,
    source: Option<&SourceFile>,
    diagnostics: Vec<Diagnostic>,
    truncated: bool,
    format: DiagnosticFormat,
    report: Option<&FileDryRunReport>,
) -> ExitCode {
    let exit_code = diagnostics
        .iter()
        .map(|diagnostic| diagnostic_exit_code(diagnostic.code))
        .max()
        .unwrap_or(0);

    match format {
        DiagnosticFormat::Json => {
            let file = path.to_string_lossy();
            println!(
                "{}",
                render::dry_run_report(file.as_ref(), source, &diagnostics, truncated, report)
            );
        }
        DiagnosticFormat::Human => {
            println!(
                "Simulation: {}",
                report.map_or("failed", |r| r.dry_run.status.as_str())
            );
            println!("No real script effects executed.");
            if let Some(files) = report {
                let report = &files.dry_run;
                if report.requirements_complete {
                    println!("Potential requirements: {}", report.requirements.len());
                    for requirement in &report.requirements {
                        println!(
                            "  {} -> {} ({})",
                            requirement.kind(),
                            requirement.target.as_str(),
                            requirement.condition.as_str()
                        );
                    }
                } else {
                    println!("Potential requirements: unknown");
                }
                println!("Simulated writes: {}", report.simulated_writes);
                println!("Fixture responses: {}", report.fixture_responses);
                println!(
                    "Simulated output (escaped): {}",
                    render::human_message(&report.simulated_output)
                );
                if report.missing_input {
                    println!("Missing simulated input; execution stopped.");
                }
                if !files.file_records.is_empty() {
                    println!("Simulated file operations: {}", files.file_records.len());
                    for record in &files.file_records {
                        println!(
                            "  #{} {}: {}",
                            record.id,
                            render::file_operation_name(record.operation),
                            render::file_outcome_name(record.outcome)
                        );
                    }
                }
                if files.missing_file_fixture {
                    println!("Missing virtual file state; execution stopped.");
                }
                if let Some(ai) = report.ai_replay {
                    println!(
                        "AI replay: {} matched, {} remaining",
                        ai.consumed, ai.remaining
                    );
                    println!("AI simulated calls: {}", ai.usage.calls);
                    println!("AI logical input bytes: {}", ai.usage.input_bytes);
                    println!("AI observed response bytes: {}", ai.usage.response_bytes);
                    if ai.missing {
                        println!("Missing AI replay response; execution stopped.");
                    }
                    if ai.mismatched {
                        println!("AI replay request mismatch; execution stopped.");
                    }
                }
            } else {
                println!("Potential requirements: unknown");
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

fn report_analysis(
    path: &Path,
    source: Option<&SourceFile>,
    diagnostics: Vec<Diagnostic>,
    truncated: bool,
    format: DiagnosticFormat,
    mode: SyntaxMode,
    requirements: &[Requirement],
) -> ExitCode {
    if matches!(mode, SyntaxMode::DryRun) {
        return report_dry_run(path, source, diagnostics, truncated, format, None);
    }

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
    inspect_syntax_with_format(path, mode, DiagnosticFormat::Human, None, None)
}

fn inspect_syntax_with_format(
    path: PathBuf,
    mode: SyntaxMode,
    format: DiagnosticFormat,
    policy_path: Option<&Path>,
    simulation_path: Option<&Path>,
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

    if matches!(
        mode,
        SyntaxMode::Check | SyntaxMode::Run | SyntaxMode::DryRun
    ) && program
        .statements
        .iter()
        .any(|statement| matches!(statement.kind, StmtKind::Use(_)))
    {
        if matches!(mode, SyntaxMode::DryRun) {
            return report_analysis(
                &path,
                Some(&source),
                vec![Diagnostic::error(
                    DiagnosticCode::UnsupportedFeature,
                    "local module project simulation is not supported yet",
                    None,
                )],
                false,
                format,
                mode,
                &[],
            );
        }
        #[cfg(any(windows, unix))]
        {
            return match absoluta_cli::module_adapter::load_module_project(&path, &[]) {
                Ok(loaded) => {
                    let checked = loaded.project.program();
                    let report = |diagnostic: Diagnostic| {
                        let error_source = diagnostic.primary_span.and_then(|span| {
                            loaded
                                .sources
                                .iter()
                                .find(|candidate| candidate.id() == span.file_id())
                        });
                        let label = error_source
                            .map(|source| PathBuf::from(source.name()))
                            .unwrap_or_else(|| path.clone());
                        report_analysis(
                            &label,
                            error_source.or(Some(&source)),
                            vec![diagnostic],
                            false,
                            format,
                            mode,
                            &[],
                        )
                    };
                    match mode {
                        SyntaxMode::Check => match analyze_effects(checked) {
                            Ok(requirements) => {
                                let diagnostics = if policy_path.is_some() {
                                    authority
                                        .capabilities
                                        .preflight(checked)
                                        .err()
                                        .into_iter()
                                        .collect()
                                } else {
                                    Vec::new()
                                };
                                report_analysis(
                                    &path,
                                    Some(&source),
                                    diagnostics,
                                    false,
                                    format,
                                    mode,
                                    &requirements,
                                )
                            }
                            Err(diagnostic) => report(diagnostic),
                        },
                        SyntaxMode::Run => {
                            let mut host = StdoutHost;
                            match run_program_with_capabilities(
                                checked,
                                &mut host,
                                authority.limits,
                                authority.capabilities,
                            ) {
                                Ok(()) => ExitCode::SUCCESS,
                                Err(diagnostic) => report(diagnostic),
                            }
                        }
                        _ => unreachable!(),
                    }
                }
                Err(error) => {
                    let label = error
                        .source
                        .as_ref()
                        .map(|source| PathBuf::from(source.name()))
                        .unwrap_or_else(|| path.clone());
                    report_analysis(
                        &label,
                        error.source.as_ref(),
                        vec![error.diagnostic],
                        false,
                        format,
                        mode,
                        &[],
                    )
                }
            };
        }
        #[cfg(not(any(windows, unix)))]
        {
            return report_analysis(
                &path,
                Some(&source),
                vec![Diagnostic::error(
                    DiagnosticCode::UnsupportedFeature,
                    "local module project check/run is not supported on this platform yet",
                    None,
                )],
                false,
                format,
                mode,
                &[],
            );
        }
    }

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

        SyntaxMode::Check | SyntaxMode::Run | SyntaxMode::DryRun => inspect_semantics(
            program,
            &path,
            &source,
            mode,
            format,
            ExecutionOptions {
                authority,
                policy_selected: policy_path.is_some(),
                simulation_path,
            },
        ),
    }
}

fn print_help() {
    println!("Absoluta CLI");
    println!();
    println!("Options:");
    println!("  --help      Show help");
    println!("  --version   Show version");
    println!("  list ai     List built-in AI profiles");
    println!("  set ai NAME [--model MODEL]   Save AI preference (no execution)");
    println!("  set ai custom --model MODEL --url URL --key-env NAME");
    println!("  show ai     Show current AI preference");
    println!("  source FILE Read source (development only)");
    println!("  tokens FILE Dump tokens (development only)");
    println!("  ast FILE     Inspect AST (development only)");
    println!("  lowered FILE Inspect lowered AST (development only)");
    println!("  check FILE  Validate without execution (local module projects included)");
    println!("  run FILE    Execute an Absoluta program (local module projects included)");
    println!("  FILE.abs    Execute directly");
    println!("  check FILE --format human|json");
    println!("  run FILE --format human|json");
    println!("  FILE.abs --format human|json");
    println!("  --policy FILE, -p FILE   Restrict check/run with an explicit TOML policy");
    println!("  simulate FILE           Simulate without real script effects");
    println!("  simulate FILE --with FILE.toml   Use explicit virtual data and grants");
    println!("  simulate FILE --format human|json");
    println!("  FILE.abs --dry-run       Compatibility alias for simulate");
    #[cfg(all(feature = "experimental-files", any(windows, unix)))]
    {
        println!("  files init FILE.abs     Prepare an experimental local journal");
        println!("  files status FILE.abs   Inspect the journal without execution");
        println!("  files archive FILE.abs  Archive a full sealed batch; preserve originals");
        println!("  FILE.abs -r DIR -w DIR  Experimental controlled local files");
        println!("  --read DIR, --write DIR  Aliases; requires a prepared journal");
        println!(
            "  FILE.abs --ai local|gemini|openai|custom  Explicit experimental AI provider grant"
        );
    }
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
            (DiagnosticCode::FileOperationFailed, 3),
            (DiagnosticCode::CapabilityDenied, 4),
            (DiagnosticCode::InvalidPolicy, 4),
            (DiagnosticCode::InternalError, 5),
            (DiagnosticCode::DryRunIncomplete, 6),
            (DiagnosticCode::FileOutcomeUnknown, 6),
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
