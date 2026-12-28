use absoluta_core::ai::runtime::{
    Authorization, FixtureStep, Limits, ProviderFailure, REPLAY_VERSION, ReplayProvider,
    ReplayStep, Session,
};
use absoluta_core::ai::{CLASSIFY, ClassifyOptions};
use absoluta_core::file_scope::{FileGrants, FileOperation, RelativePath};
use absoluta_core::table::{Cell, ColumnSpec, Schema, Separator, read_csv};
use absoluta_core::{
    AiDryRunConfig, CapabilitySet, CheckedProgram, Condition, DiagnosticCode, DryRunStatus, Effect,
    EffectTarget, FileDryRunConfig, FileDryRunReport, FileFixture, FileFixtureEntry, FileId,
    RuntimeHost, RuntimeLimits, ScalarType, SourceFile, analyze_effects,
    check_program_for_ai_simulation, dry_run_program, dry_run_program_with_ai,
    dry_run_program_with_files, lower_program, parse_program, resolve_program, run_program,
};

const READ: &str =
    "read tickets from: \"entrada/tickets.csv\" columns:\n    text id\n    text texto\n";
const CLASSIFY_LINE: &str = "classified = ai.classify tickets column: \"texto\" into: [\"Financeiro\", \"Suporte\", \"Outros\"] as: \"categoria\" fallback: \"Outros\"\n";
const CSV: &[u8] = b"id,texto\n001,Boleto\n002,Erro\n003,\n";
const OUTPUT: &str = "save classified to: \"saida/result.csv\"\n";
const SOURCE: &str = "entrada/tickets.csv";

fn checked(text: &str) -> CheckedProgram {
    let source =
        SourceFile::from_bytes(FileId::new(1), "ai.abs".into(), text.as_bytes().to_vec()).unwrap();
    check_program_for_ai_simulation(
        resolve_program(lower_program(parse_program(&source).unwrap())).unwrap(),
    )
    .unwrap()
}

fn categories() -> Vec<String> {
    ["Financeiro", "Suporte", "Outros"]
        .into_iter()
        .map(str::to_owned)
        .collect()
}

fn step(text: &str, response: &str) -> ReplayStep {
    ReplayStep {
        text: text.into(),
        categories: categories(),
        outcome: FixtureStep::Reply(response.as_bytes().to_vec()),
    }
}

fn normal_steps() -> Vec<ReplayStep> {
    vec![
        step("Boleto", r#"{"category":"Financeiro"}"#),
        step("Erro", r#"{"category":"Suporte"}"#),
    ]
}

fn fixture() -> Vec<FileFixture<'static>> {
    vec![
        FileFixture {
            path: "entrada",
            entry: FileFixtureEntry::Directory,
        },
        FileFixture {
            path: "saida",
            entry: FileFixtureEntry::Directory,
        },
        FileFixture {
            path: SOURCE,
            entry: FileFixtureEntry::File(CSV),
        },
        FileFixture {
            path: "saida/result.csv",
            entry: FileFixtureEntry::Absent,
        },
    ]
}

fn grants() -> FileGrants {
    let mut g = FileGrants::default();
    for (op, path) in [
        (FileOperation::Read, "entrada"),
        (FileOperation::Read, "saida"),
        (FileOperation::WriteNew, "saida"),
    ] {
        g.grant_directory(op, RelativePath::parse(path).unwrap())
            .unwrap();
    }
    g
}

fn run(
    text: &str,
    steps: Vec<ReplayStep>,
    authorization: Authorization,
    ai_limits: Limits,
    capabilities: CapabilitySet,
    file_grants: &FileGrants,
) -> FileDryRunReport {
    dry_run_program_with_ai(
        &checked(text),
        &[],
        RuntimeLimits::default(),
        capabilities,
        FileDryRunConfig {
            fixtures: &fixture(),
            grants: file_grants,
            ceiling: None,
        },
        AiDryRunConfig {
            replay: ReplayProvider::new(REPLAY_VERSION, CLASSIFY.id, steps).unwrap(),
            authorization,
            limits: ai_limits,
        },
    )
}

fn simulate(text: &str, steps: Vec<ReplayStep>) -> FileDryRunReport {
    run(
        text,
        steps,
        Authorization::FixtureOnly,
        Limits::default(),
        CapabilitySet::console(),
        &grants(),
    )
}

fn diagnostic(report: &FileDryRunReport) -> DiagnosticCode {
    report.dry_run.diagnostic.as_ref().unwrap().code
}

#[test]
fn read_classify_filter_save_reread_and_show() {
    let text = format!(
        "{READ}{CLASSIFY_LINE}financeiros = filter classified where categoria == \"Financeiro\"\nshow len(financeiros)\n{OUTPUT}read again from: \"saida/result.csv\" columns:\n    text id\n    text texto\n    text categoria\n    text categoria_status\n    text categoria_reason\nshow again\n"
    );
    let result = simulate(&text, normal_steps());
    assert_eq!(
        result.dry_run.status,
        DryRunStatus::Complete,
        "{:?}",
        result.dry_run.diagnostic
    );
    assert_eq!(
        result.dry_run.simulated_output,
        "1\nid\ttexto\tcategoria\tcategoria_status\tcategoria_reason\n\"001\"\t\"Boleto\"\t\"Financeiro\"\t\"valid\"\t\"none\"\n\"002\"\t\"Erro\"\t\"Suporte\"\t\"valid\"\t\"none\"\n\"003\"\t\"\"\t\"Outros\"\t\"fallback\"\t\"empty_input\"\nRows: 3 (showing 3)\n"
    );
    assert_eq!(result.file_records.len(), 3);
    assert!(
        result
            .file_records
            .iter()
            .all(|r| r.outcome == Some(absoluta_core::file_journal::FileOutcome::Confirmed))
    );
    let ai = result.dry_run.ai_replay.unwrap();
    assert_eq!(ai.consumed, 2);
    assert_eq!(ai.remaining, 0);
    assert_eq!(ai.usage.calls, 2);
    assert!(!ai.missing && !ai.mismatched);
}

#[test]
fn effects_identifies_ai_intent_and_potential_branch() {
    let program = checked(&format!("{READ}if false:\n    {CLASSIFY_LINE}"));
    assert!(program.requires_ai());
    let effects = analyze_effects(&program).unwrap();
    let intent = effects
        .iter()
        .find(|r| r.effect == Effect::AiInvoke)
        .unwrap();
    assert_eq!(intent.target, EffectTarget::AiClassify);
    assert_eq!(intent.condition, Condition::May);
    assert_eq!(intent.kind(), "ai.invoke");
    assert_eq!(intent.target.as_str(), "classify@1");
    assert!(
        !CapabilitySet::console()
            .with(Effect::AiInvoke)
            .allows(Effect::AiInvoke)
    );
}

#[test]
fn denial_even_unselected_before_any_console_or_files() {
    let text = format!("show \"before\"\n{READ}if false:\n    {CLASSIFY_LINE}");
    let result = run(
        &text,
        normal_steps(),
        Authorization::Denied,
        Limits::default(),
        CapabilitySet::console(),
        &grants(),
    );
    assert_eq!(diagnostic(&result), DiagnosticCode::CapabilityDenied);
    assert!(result.dry_run.simulated_output.is_empty());
    assert!(result.file_records.is_empty());
    assert_eq!(result.dry_run.ai_replay.unwrap().usage.calls, 0);
    let program = checked(&text);
    let result = dry_run_program_with_files(
        &program,
        &[],
        RuntimeLimits::default(),
        CapabilitySet::console(),
        FileDryRunConfig {
            fixtures: &fixture(),
            grants: &grants(),
            ceiling: None,
        },
    );
    assert_eq!(diagnostic(&result), DiagnosticCode::CapabilityDenied);
    assert!(result.file_records.is_empty());
}

#[test]
fn grants_for_files_and_console_are_still_independent() {
    let text = format!("show \"before\"\n{READ}{CLASSIFY_LINE}{OUTPUT}");
    for (cap, files) in [
        (CapabilitySet::none(), grants()),
        (CapabilitySet::console(), FileGrants::default()),
    ] {
        let result = run(
            &text,
            normal_steps(),
            Authorization::FixtureOnly,
            Limits::default(),
            cap,
            &files,
        );
        assert_eq!(diagnostic(&result), DiagnosticCode::CapabilityDenied);
        assert!(result.file_records.is_empty());
        assert!(result.dry_run.simulated_output.is_empty());
        assert_eq!(result.dry_run.ai_replay.unwrap().usage.calls, 0);
    }
}

#[test]
fn changed_text_and_category_order_do_not_consume_replay() {
    let text = format!("{READ}{CLASSIFY_LINE}{OUTPUT}");
    let mut swapped = step("Boleto", r#"{"category":"Financeiro"}"#);
    swapped.categories.swap(0, 1);
    for first in [step("different", r#"{"category":"Financeiro"}"#), swapped] {
        let result = simulate(
            &text,
            vec![first, step("Erro", r#"{"category":"Suporte"}"#)],
        );
        assert_eq!(result.dry_run.status, DryRunStatus::Incomplete);
        assert_eq!(diagnostic(&result), DiagnosticCode::DryRunIncomplete);
        let ai = result.dry_run.ai_replay.unwrap();
        assert_eq!(ai.consumed, 0);
        assert_eq!(ai.remaining, 2);
        assert!(ai.mismatched);
        assert_eq!(ai.usage.calls, 1);
        assert_eq!(result.file_records.len(), 1);
        assert!(result.dry_run.simulated_output.is_empty());
    }
}

#[test]
fn missing_and_unused_steps_are_not_complete() {
    let text = format!("{READ}{CLASSIFY_LINE}{OUTPUT}");
    let result = simulate(&text, vec![step("Boleto", r#"{"category":"Financeiro"}"#)]);
    assert_eq!(result.dry_run.status, DryRunStatus::Incomplete);
    assert_eq!(result.file_records.len(), 1);
    let report = result.dry_run.ai_replay.unwrap();
    assert!(report.missing);
    assert_eq!(report.consumed, 1);
    let mut steps = normal_steps();
    steps.push(step("Stale", r#"{"category":"Outros"}"#));
    let result = simulate(&text, steps);
    assert_eq!(result.dry_run.status, DryRunStatus::Incomplete);
    assert_eq!(result.dry_run.ai_replay.unwrap().remaining, 1);
    // A virtual save can have occurred before the final unused-step check.
    assert_eq!(result.file_records.len(), 2);
}

#[test]
fn matched_response_still_needs_strict_decoder_and_only_allowed_fallback() {
    let result = simulate(
        &format!("{READ}{CLASSIFY_LINE}show classified\n"),
        vec![
            step("Boleto", r#"{"category":"untrusted sentinel"}"#),
            step(
                "Erro",
                r#"{"category":"Suporte","tool":"untrusted sentinel"}"#,
            ),
        ],
    );
    assert_eq!(result.dry_run.status, DryRunStatus::Complete);
    assert!(
        result
            .dry_run
            .simulated_output
            .contains("\"out_of_domain\"")
    );
    assert!(
        result
            .dry_run
            .simulated_output
            .contains("\"invalid_response\"")
    );
    assert!(
        !result
            .dry_run
            .simulated_output
            .contains("untrusted sentinel")
    );
    let steps = vec![
        step("Boleto", r#"{"category":"Financeiro"}"#),
        ReplayStep {
            text: "Erro".into(),
            categories: categories(),
            outcome: FixtureStep::Fail(ProviderFailure::Timeout),
        },
    ];
    let result = simulate(
        &format!("{READ}{CLASSIFY_LINE}{OUTPUT}show classified\n"),
        steps,
    );
    assert_eq!(diagnostic(&result), DiagnosticCode::AiOperationFailed);
    assert_eq!(result.file_records.len(), 1);
    assert!(result.dry_run.simulated_output.is_empty());
    assert_eq!(result.dry_run.ai_replay.unwrap().usage.calls, 2);
}

#[test]
fn cumulative_budget_is_shared_across_script_classifications() {
    let text = format!("{READ}{CLASSIFY_LINE}show len(classified)\n{CLASSIFY_LINE}{OUTPUT}");
    let mut steps = normal_steps();
    steps.extend(normal_steps());
    let result = run(
        &text,
        steps,
        Authorization::FixtureOnly,
        Limits {
            calls: 3,
            ..Limits::default()
        },
        CapabilitySet::console(),
        &grants(),
    );
    assert_eq!(diagnostic(&result), DiagnosticCode::RuntimeLimit);
    assert_eq!(result.file_records.len(), 1);
    assert_eq!(result.dry_run.simulated_output, "3\n");
    assert_eq!(result.dry_run.ai_replay.unwrap().usage.calls, 2);
    assert_eq!(result.dry_run.ai_replay.unwrap().remaining, 2);
}

#[test]
fn explicitly_unselected_branch_with_empty_replay_is_complete() {
    let text = format!("{READ}if false:\n    {CLASSIFY_LINE}show len(tickets)\n");
    let result = simulate(&text, vec![]);
    assert_eq!(result.dry_run.status, DryRunStatus::Complete);
    assert_eq!(result.dry_run.simulated_output, "3\n");
    assert_eq!(result.dry_run.ai_replay.unwrap().usage.calls, 0);
}

struct NoConsole;
impl RuntimeHost for NoConsole {
    fn emit_output(&mut self, _: &str) -> Result<(), String> {
        panic!("real console must not be touched");
    }
}

#[test]
fn ai_checked_program_cannot_be_run_by_ordinary_console_or_dry_run() {
    let program = checked(&format!("show \"before\"\n{READ}{CLASSIFY_LINE}"));
    let result = run_program(&program, &mut NoConsole, RuntimeLimits::default());
    assert_eq!(result.unwrap_err().code, DiagnosticCode::UnsupportedFeature);
    let result = dry_run_program(
        &program,
        &[],
        RuntimeLimits::default(),
        CapabilitySet::console(),
    );
    assert_eq!(
        result.diagnostic.unwrap().code,
        DiagnosticCode::UnsupportedFeature
    );
    assert!(result.simulated_output.is_empty());
}

#[cfg(feature = "experimental-files")]
#[test]
fn ai_checked_program_cannot_reach_real_file_port() {
    use absoluta_core::file_port::{
        ExperimentalFilePort, FilePortConfig, FilePortError, preflight_file_access_with_xlsx,
        run_program_with_file_port,
    };
    struct NoFiles;
    impl ExperimentalFilePort for NoFiles {
        fn read_text(&mut self, _: &RelativePath, _: usize) -> Result<String, FilePortError> {
            panic!("real file must not be read");
        }
        fn write_new(&mut self, _: &RelativePath, _: &str) -> Result<(), FilePortError> {
            panic!("real file must not be written");
        }
    }
    let program = checked(&format!("{READ}{CLASSIFY_LINE}{OUTPUT}"));
    let grants = grants();
    let result = preflight_file_access_with_xlsx(&program, CapabilitySet::console(), &grants, None);
    assert_eq!(result.unwrap_err().code, DiagnosticCode::UnsupportedFeature);
    let report = run_program_with_file_port(
        &program,
        &mut NoConsole,
        RuntimeLimits::default(),
        CapabilitySet::console(),
        FilePortConfig {
            port: &mut NoFiles,
            grants: &grants,
            ceiling: None,
        },
    );
    assert_eq!(
        report.result.unwrap_err().code,
        DiagnosticCode::UnsupportedFeature
    );
    assert!(report.records.is_empty());
}

#[test]
fn invalid_versions_intents_empty_text_and_replay_internal_failure_are_rejected() {
    assert!(ReplayProvider::new(2, CLASSIFY.id, vec![]).is_err());
    assert!(ReplayProvider::new(REPLAY_VERSION, "other@1", vec![]).is_err());
    assert!(ReplayProvider::new(REPLAY_VERSION, CLASSIFY.id, vec![step("", "{}")]).is_err());
    let mut duplicate = step("x", "{}");
    duplicate.categories.push("Financeiro".into());
    assert!(ReplayProvider::new(REPLAY_VERSION, CLASSIFY.id, vec![duplicate]).is_err());
    assert!(
        ReplayProvider::new(
            REPLAY_VERSION,
            CLASSIFY.id,
            vec![ReplayStep {
                text: "x".into(),
                categories: categories(),
                outcome: FixtureStep::Fail(ProviderFailure::FixtureMismatch),
            }]
        )
        .is_err()
    );
}

#[test]
fn frozen_e07_test_corpus_matches_each_replayed_contract_result() {
    let corpus: serde_json::Value =
        serde_json::from_str(include_str!("../../../tooling/ai-eval/corpus_v1.json")).unwrap();
    let test_cases: Vec<_> = corpus["cases"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|case| case["split"] == "test")
        .collect();
    assert_eq!(test_cases.len(), 120);
    let schema = Schema::new(vec![ColumnSpec {
        name: "texto".into(),
        kind: ScalarType::Text,
    }])
    .unwrap();
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(["texto"]).unwrap();
    let mut steps = Vec::new();
    for case in &test_cases {
        let text = case["text"].as_str().unwrap();
        let expected = case["expected"].as_str().unwrap();
        writer.write_record([text]).unwrap();
        let response = if expected == "ABSTAIN" {
            serde_json::json!({"abstain": true})
        } else {
            serde_json::json!({"category": expected})
        };
        steps.push(step(text, &response.to_string()));
    }
    let input = read_csv(&writer.into_inner().unwrap(), schema, Separator::default()).unwrap();
    let mut session = Session::new(
        ReplayProvider::new(REPLAY_VERSION, CLASSIFY.id, steps).unwrap(),
        Authorization::FixtureOnly,
        Limits::default(),
    )
    .unwrap();
    let output = session
        .classify(
            &input,
            &ClassifyOptions {
                column: "texto".into(),
                categories: categories(),
                output: "categoria".into(),
                fallback: Some("Outros".into()),
            },
        )
        .unwrap();
    assert_eq!(session.provider().consumed(), test_cases.len());
    for (i, case) in test_cases.iter().enumerate() {
        let expected = case["expected"].as_str().unwrap();
        let (category, status, reason) = if expected == "ABSTAIN" {
            ("Outros", "fallback", "abstained")
        } else {
            (expected, "valid", "none")
        };
        assert_eq!(output.cell(i, 1), Some(Cell::Text(category)));
        assert_eq!(output.cell(i, 2), Some(Cell::Text(status)));
        assert_eq!(output.cell(i, 3), Some(Cell::Text(reason)));
        assert_eq!(output.row_origin(i), input.row_origin(i));
    }
}
