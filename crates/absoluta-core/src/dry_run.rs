//! Strict simulation. This module never accepts, constructs or delegates
//! to a live RuntimeHost. Its only input is explicitly supplied fixture
//! bytes; outputs and file effects exist only in memory.

use crate::ai::runtime::{Authorization, Limits as AiLimits, ReplayProvider, Session, Usage};
use crate::checker::CheckedProgram;
use crate::diag::{Diagnostic, DiagnosticCode};
use crate::effects::{Requirement, analyze_effects};
use crate::file_journal::FileRecord;
use crate::file_sim::FileSimulation;
use crate::host::{CapabilitySet, RuntimeHost};
use crate::input::InputError;
use crate::interpreter::{
    RuntimeLimits, run_program_with_capabilities, run_program_with_simulated_files,
    run_program_with_simulated_host,
};

pub use crate::file_sim::{FileDryRunConfig, FileFixture, FileFixtureEntry};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DryRunStatus {
    Complete,
    Incomplete,
    Failed,
}

impl DryRunStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Complete => "complete",
            Self::Incomplete => "incomplete",
            Self::Failed => "failed",
        }
    }
}

/// A simulated execution, not a grant or an assurance about a future run.
/// Output may contain script data. Callers must label it as simulated
/// and escape it when presenting it to a terminal.
#[derive(Debug)]
pub struct DryRunReport {
    pub status: DryRunStatus,
    pub requirements: Vec<Requirement>,
    pub requirements_complete: bool,
    pub diagnostic: Option<Diagnostic>,
    /// Concatenated simulated writes, including prompts, in execution order.
    pub simulated_output: String,
    pub simulated_writes: usize,
    /// Fixture responses supplied to the evaluator (not necessarily valid).
    pub fixture_responses: usize,
    /// True only if execution actually reached a read with no fixture.
    pub missing_input: bool,
    /// Metadata only; no request or raw response payloads.
    pub ai_replay: Option<AiReplayReport>,
}

/// One fresh session per simulation. No network or live adapter can enter it.
pub struct AiDryRunConfig {
    pub replay: ReplayProvider,
    pub authorization: Authorization,
    pub limits: AiLimits,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AiReplayReport {
    pub usage: Usage,
    pub consumed: usize,
    pub remaining: usize,
    pub missing: bool,
    pub mismatched: bool,
}

/// File effects describe only the virtual execution. Records contain
/// operation IDs and outcomes, not paths or payloads. No real I/O occurred.
#[derive(Debug)]
pub struct FileDryRunReport {
    pub dry_run: DryRunReport,
    pub file_records: Vec<FileRecord>,
    /// True only when execution reached a file operation whose fixture
    /// state was unknown, not when a file was explicitly absent.
    pub missing_file_fixture: bool,
}

struct DryRunHost<'a> {
    fixtures: &'a [Vec<u8>],
    next_fixture: usize,
    simulated_output: String,
    simulated_writes: usize,
    missing_input: bool,
}

impl RuntimeHost for DryRunHost<'_> {
    fn emit_output(&mut self, text: &str) -> Result<(), String> {
        // The interpreter charges the bounded output budget first.
        // Reserve fallibly; do not emit any of these bytes to a real host.
        self.simulated_output
            .try_reserve(text.len())
            .map_err(|_| "unable to reserve simulated output".to_string())?;
        self.simulated_output.push_str(text);
        self.simulated_writes += 1;
        Ok(())
    }

    fn read_input(&mut self, max_bytes: usize) -> Result<Option<Vec<u8>>, InputError> {
        let Some(fixture) = self.fixtures.get(self.next_fixture) else {
            self.missing_input = true;
            return Err(InputError::UnknownFixture);
        };
        // Never clone an unbounded fixture or truncate it into a valid one.
        if fixture.len() > max_bytes {
            return Err(InputError::TooLarge);
        }
        let mut response = Vec::new();
        response
            .try_reserve_exact(fixture.len())
            .map_err(|_| InputError::TooLarge)?;
        response.extend_from_slice(fixture);
        self.next_fixture += 1;
        Ok(Some(response))
    }
}

/// Execute the checked program with only in-memory fixture responses.
/// Missing fixtures are unknown, not EOF or fabricated values. The
/// selected capabilities and limits still apply to simulated operations.
/// No real host can be supplied through this API. Requirements include
/// potential branches; the transcript only describes the simulated path.
pub fn dry_run_program(
    program: &CheckedProgram,
    fixtures: &[Vec<u8>],
    limits: RuntimeLimits,
    capabilities: CapabilitySet,
) -> DryRunReport {
    simulate(program, fixtures, limits, capabilities, Ok(None), None)
}

/// Execute using a fresh, bounded virtual filesystem and simulated console.
/// The trusted Rust caller supplies fixture bytes and independent file grants.
/// Missing entries are unknown unless explicitly absent or under a known
/// unavailable ancestor. No live host, OS adapter or fixture file is accepted.
pub fn dry_run_program_with_files(
    program: &CheckedProgram,
    console_fixtures: &[Vec<u8>],
    limits: RuntimeLimits,
    capabilities: CapabilitySet,
    config: FileDryRunConfig<'_>,
) -> FileDryRunReport {
    simulate_with_files(
        program,
        console_fixtures,
        limits,
        capabilities,
        config,
        None,
    )
}

/// Run AI-aware programs only against an explicit synthetic replay session
/// and the fresh virtual filesystem. Authorization is independent of file
/// grants, console permissions and the checker. No live AI provider is accepted.
pub fn dry_run_program_with_ai(
    program: &CheckedProgram,
    console_fixtures: &[Vec<u8>],
    limits: RuntimeLimits,
    capabilities: CapabilitySet,
    config: FileDryRunConfig<'_>,
    ai: AiDryRunConfig,
) -> FileDryRunReport {
    let mut session = match Session::new(ai.replay, ai.authorization, ai.limits) {
        Ok(session) => session,
        Err(_) => {
            return FileDryRunReport {
                dry_run: simulate(
                    program,
                    console_fixtures,
                    limits,
                    capabilities,
                    Err(Diagnostic::error(
                        DiagnosticCode::InvalidArgument,
                        "invalid AI replay limits",
                        None,
                    )),
                    None,
                ),
                file_records: Vec::new(),
                missing_file_fixture: false,
            };
        }
    };
    simulate_with_files(
        program,
        console_fixtures,
        limits,
        capabilities,
        config,
        Some(&mut session),
    )
}

fn simulate_with_files(
    program: &CheckedProgram,
    console_fixtures: &[Vec<u8>],
    limits: RuntimeLimits,
    capabilities: CapabilitySet,
    config: FileDryRunConfig<'_>,
    ai: Option<&mut Session<ReplayProvider>>,
) -> FileDryRunReport {
    // Bounds apply even to a trusted caller that requests larger limits.
    let defaults = RuntimeLimits::default();
    let limits = RuntimeLimits {
        max_steps: limits.max_steps.min(defaults.max_steps),
        max_text_bytes: limits.max_text_bytes.min(defaults.max_text_bytes),
        max_total_text_bytes: limits
            .max_total_text_bytes
            .min(defaults.max_total_text_bytes),
        max_output_bytes: limits.max_output_bytes.min(defaults.max_output_bytes),
        max_input_bytes: limits.max_input_bytes.min(defaults.max_input_bytes),
        max_total_input_bytes: limits
            .max_total_input_bytes
            .min(defaults.max_total_input_bytes),
        max_list_items: limits.max_list_items.min(defaults.max_list_items),
        max_total_list_items: limits
            .max_total_list_items
            .min(defaults.max_total_list_items),
        max_call_depth: limits.max_call_depth.min(defaults.max_call_depth),
    };
    let mut files = match FileSimulation::from_fixtures(config) {
        Ok(files) => files,
        Err(diagnostic) => {
            return FileDryRunReport {
                dry_run: simulate(
                    program,
                    console_fixtures,
                    limits,
                    capabilities,
                    Err(diagnostic),
                    ai,
                ),
                file_records: Vec::new(),
                missing_file_fixture: false,
            };
        }
    };
    let dry_run = simulate(
        program,
        console_fixtures,
        limits,
        capabilities,
        Ok(Some(&mut files)),
        ai,
    );
    FileDryRunReport {
        dry_run,
        file_records: files.records().to_vec(),
        missing_file_fixture: files.missing_fixture(),
    }
}

fn failed_report(
    requirements: Vec<Requirement>,
    requirements_complete: bool,
    diagnostic: Diagnostic,
) -> DryRunReport {
    DryRunReport {
        status: DryRunStatus::Failed,
        requirements,
        requirements_complete,
        diagnostic: Some(diagnostic),
        simulated_output: String::new(),
        simulated_writes: 0,
        fixture_responses: 0,
        missing_input: false,
        ai_replay: None,
    }
}

fn simulate(
    program: &CheckedProgram,
    fixtures: &[Vec<u8>],
    mut limits: RuntimeLimits,
    capabilities: CapabilitySet,
    files: Result<Option<&mut FileSimulation>, Diagnostic>,
    mut ai: Option<&mut Session<ReplayProvider>>,
) -> DryRunReport {
    let requirements = match analyze_effects(program) {
        Ok(requirements) => requirements,
        Err(diagnostic) => return failed_report(Vec::new(), false, diagnostic),
    };
    let files = match files {
        Ok(files) => files,
        Err(diagnostic) => return failed_report(requirements, true, diagnostic),
    };

    // Bound report memory and counts even for a caller that passes
    // unusually generous limits. CLI policies already only restrict defaults.
    let defaults = RuntimeLimits::default();
    limits.max_steps = limits.max_steps.min(defaults.max_steps);
    limits.max_output_bytes = limits.max_output_bytes.min(defaults.max_output_bytes);

    let mut host = DryRunHost {
        fixtures,
        next_fixture: 0,
        simulated_output: String::new(),
        simulated_writes: 0,
        missing_input: false,
    };
    let (mut diagnostic, missing_file_fixture) = match files {
        Some(files) => {
            let result = match ai.as_deref_mut() {
                Some(session) => run_program_with_simulated_host(
                    program,
                    &mut host,
                    limits,
                    capabilities,
                    files,
                    Some(session),
                ),
                None => run_program_with_simulated_files(
                    program,
                    &mut host,
                    limits,
                    capabilities,
                    files,
                ),
            };
            (result.err(), files.missing_fixture())
        }
        None => (
            run_program_with_capabilities(program, &mut host, limits, capabilities).err(),
            false,
        ),
    };
    let ai_replay = ai.map(|session| AiReplayReport {
        usage: session.usage(),
        consumed: session.provider().consumed(),
        remaining: session.provider().remaining(),
        missing: session.provider().missing(),
        mismatched: session.provider().mismatched(),
    });
    // A transcript must describe this exact execution path. Do not mark
    // a stale replay as complete just because its prefix matched.
    if diagnostic.is_none() && ai_replay.is_some_and(|replay| replay.remaining != 0) {
        diagnostic = Some(Diagnostic::error(
            DiagnosticCode::DryRunIncomplete,
            "AI replay has unused steps; simulated execution is not an exact match",
            program.ai_span(),
        ));
    }
    let status = match diagnostic.as_ref().map(|d| d.code) {
        None => DryRunStatus::Complete,
        Some(DiagnosticCode::DryRunIncomplete)
            if host.missing_input
                || missing_file_fixture
                || ai_replay.is_some_and(|r| r.missing || r.mismatched || r.remaining != 0) =>
        {
            DryRunStatus::Incomplete
        }
        Some(_) => DryRunStatus::Failed,
    };

    DryRunReport {
        status,
        requirements,
        requirements_complete: true,
        diagnostic,
        simulated_output: host.simulated_output,
        simulated_writes: host.simulated_writes,
        fixture_responses: host.next_fixture,
        missing_input: host.missing_input,
        ai_replay,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::intent::Effect;
    use crate::{FileId, SourceFile, check_program, lower_program, parse_program, resolve_program};

    fn checked(text: &str) -> CheckedProgram {
        let source =
            SourceFile::from_bytes(FileId::new(1), "test.abs".into(), text.as_bytes().to_vec())
                .unwrap();
        check_program(resolve_program(lower_program(parse_program(&source).unwrap())).unwrap())
            .unwrap()
    }

    fn simulate(text: &str, fixtures: &[Vec<u8>]) -> DryRunReport {
        dry_run_program(
            &checked(text),
            fixtures,
            RuntimeLimits::default(),
            CapabilitySet::console(),
        )
    }

    #[test]
    fn pure_program_completes_without_effects() {
        let report = simulate("x = 10 + 5", &[]);
        assert_eq!(report.status, DryRunStatus::Complete);
        assert!(report.requirements_complete);
        assert!(report.requirements.is_empty());
        assert!(report.simulated_output.is_empty());
        assert_eq!(report.simulated_writes, 0);
        assert!(report.diagnostic.is_none());
    }

    #[test]
    fn captures_output_in_memory_only() {
        let report = simulate("show 10 + 5\nshow \"ok\"", &[]);
        assert_eq!(report.status, DryRunStatus::Complete);
        assert_eq!(report.simulated_output, "15\nok\n");
        assert_eq!(report.simulated_writes, 2);
        assert_eq!(report.fixture_responses, 0);
        assert!(!report.missing_input);
    }

    #[test]
    fn unknown_input_stops_at_first_missing_response() {
        let report = simulate(
            "show \"antes\"\nask nome = \"Nome? \"\nshow nome\nshow \"depois\"",
            &[],
        );
        assert_eq!(report.status, DryRunStatus::Incomplete);
        assert!(report.requirements_complete);
        assert!(
            report
                .requirements
                .iter()
                .any(|r| r.effect == Effect::ConsoleRead)
        );
        assert!(
            report
                .requirements
                .iter()
                .any(|r| r.effect == Effect::ConsoleWrite)
        );
        assert_eq!(report.simulated_output, "antes\nNome? ");
        assert_eq!(report.simulated_writes, 2);
        assert_eq!(report.fixture_responses, 0);
        assert!(report.missing_input);
        let error = report.diagnostic.unwrap();
        assert_eq!(error.code, DiagnosticCode::DryRunIncomplete);
        assert!(error.primary_span.is_some());
    }

    #[test]
    fn fixtures_drive_execution_without_live_input() {
        let report = simulate(
            "ask int idade = \"Idade? \"\nif idade >= 18:\n    show \"adulto\"\nelse:\n    show \"menor\"",
            &[b"20".to_vec()],
        );
        assert_eq!(report.status, DryRunStatus::Complete);
        assert_eq!(report.simulated_output, "Idade? adulto\n");
        assert_eq!(report.fixture_responses, 1);
        assert!(!report.missing_input);
    }

    #[test]
    fn fixtures_are_consumed_in_order_and_empty_is_a_concrete_response() {
        let report = simulate(
            "ask primeiro\nask segundo\nshow primeiro\nshow segundo",
            &[Vec::new(), b"ok".to_vec()],
        );
        assert_eq!(report.status, DryRunStatus::Complete);
        assert_eq!(report.fixture_responses, 2);
        assert_eq!(report.simulated_output, "\nok\n");
    }

    #[test]
    fn partially_supplied_fixtures_do_not_fake_later_reads() {
        let report = simulate(
            "ask primeiro\nshow primeiro\nask segundo\nshow segundo",
            &[b"ok".to_vec()],
        );
        assert_eq!(report.status, DryRunStatus::Incomplete);
        assert_eq!(report.simulated_output, "ok\n");
        assert_eq!(report.fixture_responses, 1);
    }

    #[test]
    fn skipped_read_is_not_required_to_have_fixture_but_remains_potential() {
        let report = simulate("if false:\n    ask nome\nshow 7", &[]);
        assert_eq!(report.status, DryRunStatus::Complete);
        assert_eq!(report.simulated_output, "7\n");
        assert!(
            report
                .requirements
                .iter()
                .any(|r| r.effect == Effect::ConsoleRead)
        );
        assert!(!report.missing_input);
    }

    #[test]
    fn policy_denial_stops_before_any_simulated_write_or_read() {
        let report = dry_run_program(
            &checked("show 1\nask nome"),
            &[b"ok".to_vec()],
            RuntimeLimits::default(),
            CapabilitySet::none().with(Effect::ConsoleWrite),
        );
        assert_eq!(report.status, DryRunStatus::Failed);
        assert_eq!(
            report.diagnostic.unwrap().code,
            DiagnosticCode::CapabilityDenied
        );
        assert!(report.requirements_complete);
        assert!(report.simulated_output.is_empty());
        assert_eq!(report.fixture_responses, 0);
        assert!(!report.missing_input);
    }

    #[test]
    fn invalid_fixture_is_not_unknown_and_does_not_leak_its_value_in_error() {
        let report = simulate("ask int n\nshow n", &[b"PRIVATE".to_vec()]);
        assert_eq!(report.status, DryRunStatus::Failed);
        let error = report.diagnostic.unwrap();
        assert_eq!(error.code, DiagnosticCode::InvalidInput);
        assert!(!error.message.contains("PRIVATE"));
        assert_eq!(report.fixture_responses, 1);
        assert!(report.simulated_output.is_empty());
    }

    #[test]
    fn oversized_fixture_is_rejected_before_copying() {
        let report = dry_run_program(
            &checked("ask nome"),
            &[b"long".to_vec()],
            RuntimeLimits {
                max_input_bytes: 3,
                ..RuntimeLimits::default()
            },
            CapabilitySet::console(),
        );
        assert_eq!(report.status, DryRunStatus::Failed);
        assert_eq!(
            report.diagnostic.unwrap().code,
            DiagnosticCode::RuntimeLimit
        );
        assert_eq!(report.fixture_responses, 0);
    }

    #[test]
    fn runtime_failure_keeps_only_simulated_prefix() {
        let report = simulate("show 1\nshow 1 / 0\nshow 2", &[]);
        assert_eq!(report.status, DryRunStatus::Failed);
        assert_eq!(
            report.diagnostic.unwrap().code,
            DiagnosticCode::DivisionByZero
        );
        assert_eq!(report.simulated_output, "1\n");
    }

    #[test]
    fn output_budget_applies_to_transcript_and_blocks_partial_write() {
        let report = dry_run_program(
            &checked("show \"a\"\nshow \"bc\""),
            &[],
            RuntimeLimits {
                max_output_bytes: 3,
                ..RuntimeLimits::default()
            },
            CapabilitySet::console(),
        );
        assert_eq!(report.status, DryRunStatus::Failed);
        assert_eq!(
            report.diagnostic.unwrap().code,
            DiagnosticCode::RuntimeLimit
        );
        assert_eq!(report.simulated_output, "a\n");
        assert_eq!(report.simulated_writes, 1);
    }
}
