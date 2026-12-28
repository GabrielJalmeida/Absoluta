use absoluta_core::file_journal::FileOutcome;
use absoluta_core::file_scope::{FileGrants, FileOperation, RelativePath};
use absoluta_core::{
    CapabilitySet, CheckedProgram, DiagnosticCode, DryRunStatus, Effect, FileDryRunConfig,
    FileDryRunReport, FileFixture, FileFixtureEntry, FileId, ResolvedProgram, RuntimeLimits,
    SourceFile, Type, analyze_effects, analyze_program, check_program,
    check_program_for_simulation, dry_run_program_with_files, lower_program, parse_program,
    resolve_program,
};

const ONE: &[u8] =
    include_bytes!("../../../tooling/xlsx-poc/tests/fixtures/physical/writer_1.xlsx");
const FORMULA: &[u8] =
    include_bytes!("../../../tooling/xlsx-poc/tests/fixtures/formula_other_sheet.xlsx");
const CSV: &str = "id,Nome completo\n0001,João\n0002,Ana\n";
const JSON: &str = r#"[{"x":1,"y":null},{"y":false,"x":"0001"}]"#;
const INSPECT: &str = "inspect doc from: \"entrada/doc.csv\"\n";
const WORKBOOK: &str = "inspect doc from: \"entrada/doc.xlsx\"\n";

fn source(text: &str) -> SourceFile {
    SourceFile::from_bytes(
        FileId::new(1),
        "inspect.abs".into(),
        text.as_bytes().to_vec(),
    )
    .unwrap()
}

fn resolved(text: &str) -> ResolvedProgram {
    resolve_program(lower_program(parse_program(&source(text)).unwrap())).unwrap()
}

fn checked(text: &str) -> CheckedProgram {
    check_program_for_simulation(resolved(text)).unwrap()
}

fn fixtures(workbook: &[u8]) -> Vec<FileFixture<'_>> {
    vec![
        FileFixture {
            path: "entrada",
            entry: FileFixtureEntry::Directory,
        },
        FileFixture {
            path: "entrada/doc.csv",
            entry: FileFixtureEntry::File(CSV.as_bytes()),
        },
        FileFixture {
            path: "entrada/doc.json",
            entry: FileFixtureEntry::File(JSON.as_bytes()),
        },
        FileFixture {
            path: "entrada/doc.xlsx",
            entry: FileFixtureEntry::File(workbook),
        },
        FileFixture {
            path: "entrada/sep.csv",
            entry: FileFixtureEntry::File(b"x;y\n1;2"),
        },
    ]
}

fn grants() -> FileGrants {
    let mut grants = FileGrants::default();
    grants
        .grant_directory(FileOperation::Read, RelativePath::parse("entrada").unwrap())
        .unwrap();
    grants
}

fn run(
    text: &str,
    fixtures: &[FileFixture<'_>],
    grants: &FileGrants,
    capabilities: CapabilitySet,
    limits: RuntimeLimits,
) -> FileDryRunReport {
    dry_run_program_with_files(
        &checked(text),
        &[],
        limits,
        capabilities,
        FileDryRunConfig {
            fixtures,
            grants,
            ceiling: None,
        },
    )
}

fn simulate(text: &str) -> FileDryRunReport {
    run(
        text,
        &fixtures(ONE),
        &grants(),
        CapabilitySet::console(),
        RuntimeLimits::default(),
    )
}

fn output(report: &FileDryRunReport, expected: &str) {
    assert_eq!(
        report.dry_run.status,
        DryRunStatus::Complete,
        "{:?}",
        report.dry_run.diagnostic
    );
    assert_eq!(report.dry_run.simulated_output, expected);
    assert!(
        report.file_records.iter().all(
            |r| r.operation == FileOperation::Read && r.outcome == Some(FileOutcome::Confirmed)
        )
    );
}

#[test]
fn csv_preview_and_columns_are_distinct_from_typed_table() {
    let script = format!("{INSPECT}show doc columns\nshow doc");
    let program = checked(&script);
    assert_eq!(program.slot_types(), &[Type::Document]);
    let report = simulate(&script);
    output(
        &report,
        "[\"id\", \"Nome completo\"]\n\"id\"\t\"Nome completo\"\n\"0001\"\t\"João\"\n\"0002\"\t\"Ana\"\nRows: 2 (showing 2)\n",
    );
    assert_eq!(report.file_records.len(), 1);
}

#[test]
fn json_preserves_tokens_and_reordered_keys() {
    let report = simulate("inspect doc from: \"entrada/doc.json\"\nshow doc");
    output(
        &report,
        "\"x\"\t\"y\"\n1\tnull\n\"0001\"\tfalse\nRows: 2 (showing 2)\n",
    );
}

#[test]
fn xlsx_discovers_without_selection_and_can_reinspect_same_binding() {
    let script = format!(
        "{WORKBOOK}show doc sheets\nshow doc\ninspect doc from: \"entrada/doc.xlsx\" sheet: \"Clientes\"\nshow doc columns\nshow doc\nshow doc sheets"
    );
    let report = simulate(&script);
    output(
        &report,
        "[\"Clientes\", \"Outra\"]\n[\"Clientes\", \"Outra\"]\n[\"id\", \"nome\", \"idade\", \"ativo\"]\n\"id\"\t\"nome\"\t\"idade\"\t\"ativo\"\n\"00001\"\t\"João & Ana\"\t21\ttrue\nRows: 1 (showing 1)\n[\"Clientes\", \"Outra\"]\n",
    );
    assert_eq!(report.file_records.len(), 2);
}

#[test]
fn explicit_separator_and_proven_path_variable() {
    let report = simulate(
        "path = \"entrada/sep.csv\"\ninspect doc from: path separator: \";\"\nshow doc columns",
    );
    output(&report, "[\"x\", \"y\"]\n");
}

#[test]
fn alias_keeps_previous_snapshot_after_reinspection() {
    let script = format!(
        "{INSPECT}copy = doc\ninspect doc from: \"entrada/doc.json\"\nshow copy columns\nshow doc columns"
    );
    output(
        &simulate(&script),
        "[\"id\", \"Nome completo\"]\n[\"x\", \"y\"]\n",
    );
}

#[test]
fn contextual_words_are_still_ordinary_names_and_functions_can_coexist() {
    let script = format!(
        "inspect = 3\ncolumns = 4\nsheets = 5\nfn add(a, b):\n    return a + b\nshow add(inspect, columns)\nshow sheets\n{INSPECT}show doc columns"
    );
    output(&simulate(&script), "7\n5\n[\"id\", \"Nome completo\"]\n");
}

#[test]
fn no_extra_effects_and_no_write_grant_needed() {
    let program = checked(&format!("{INSPECT}show doc columns\nshow doc"));
    let effects = analyze_effects(&program).unwrap();
    assert_eq!(effects.len(), 2);
    assert!(effects.iter().any(|r| r.effect == Effect::FileRead));
    assert!(effects.iter().any(|r| r.effect == Effect::ConsoleWrite));
    assert!(!effects.iter().any(|r| r.effect == Effect::FileWriteNew));
}

#[test]
fn both_grants_are_required_before_any_effect_including_skipped_branches() {
    let script =
        "show 99\nif false:\n    inspect doc from: \"entrada/doc.csv\"\n    show doc columns";
    let report = run(
        script,
        &fixtures(ONE),
        &FileGrants::default(),
        CapabilitySet::console(),
        RuntimeLimits::default(),
    );
    assert_eq!(report.dry_run.status, DryRunStatus::Failed);
    assert_eq!(
        report.dry_run.diagnostic.unwrap().code,
        DiagnosticCode::CapabilityDenied
    );
    assert!(report.dry_run.simulated_output.is_empty() && report.file_records.is_empty());

    let report = run(
        &format!("{INSPECT}show doc columns"),
        &fixtures(ONE),
        &grants(),
        CapabilitySet::none(),
        RuntimeLimits::default(),
    );
    assert_eq!(report.dry_run.status, DryRunStatus::Failed);
    assert_eq!(
        report.dry_run.diagnostic.unwrap().code,
        DiagnosticCode::CapabilityDenied
    );
    assert!(report.file_records.is_empty());
}

#[test]
fn object_cannot_be_filtered_saved_counted_compared_or_interpolated() {
    for usage in [
        "x = filter doc where x == 1",
        "save doc to: \"entrada/other.csv\"",
        "show len(doc)",
        "show doc == doc",
        "show \"{doc}\"",
        "x = [doc]",
        "show doc[0]",
    ] {
        let result = check_program_for_simulation(resolved(&format!("{INSPECT}{usage}")));
        assert!(result.is_err(), "{usage}");
    }
}

#[test]
fn inspection_does_not_cross_function_frames_or_accept_other_values_for_views() {
    for text in [
        "a = 1\nshow a columns",
        "read doc from: \"entrada/doc.csv\"\nshow doc sheets",
    ] {
        assert!(check_program_for_simulation(resolved(text)).is_err());
    }
    let source = source("fn load():\n    inspect doc from: \"entrada/doc.csv\"\n    return");
    assert!(resolve_program(lower_program(parse_program(&source).unwrap())).is_err());
    let with_function = format!("fn use_doc(x):\n    show x\n{INSPECT}use_doc(doc)");
    assert!(check_program_for_simulation(resolved(&with_function)).is_err());
}

#[test]
fn rejects_invalid_options_and_unknown_format() {
    for text in [
        "inspect doc from: \"entrada/doc.csv\" sheet: \"Clientes\"",
        "inspect doc from: \"entrada/doc.json\" separator: \";\"",
        "inspect doc from: \"entrada/doc.txt\"",
        "inspect doc from: 42",
    ] {
        assert!(
            check_program_for_simulation(resolved(text)).is_err(),
            "{text}"
        );
    }
    for text in [
        "inspect doc from: \"entrada/doc.csv\" columns:\n    text x",
        "inspect doc from: \"entrada/doc.xlsx\" sheet: \"Clientes\" separator: \";\"",
        "inspect doc from: \"entrada/doc.csv\" separator: \",\" separator: \";\"",
    ] {
        assert!(parse_program(&source(text)).is_err(), "{text}");
    }
}

#[test]
fn preflight_checks_all_path_choices() {
    let report = simulate(
        "path = \"entrada/doc.csv\"\nif false:\n    path = \"entrada/doc.json\"\nshow 99\ninspect doc from: path separator: \";\"",
    );
    assert_eq!(report.dry_run.status, DryRunStatus::Failed);
    assert_eq!(
        report.dry_run.diagnostic.unwrap().code,
        DiagnosticCode::CapabilityDenied
    );
    assert!(report.file_records.is_empty() && report.dry_run.simulated_output.is_empty());
}

#[test]
fn unsupported_view_never_emits_partial_columns_or_sheets() {
    for script in [
        format!("{WORKBOOK}show doc columns"),
        format!("{INSPECT}show doc sheets"),
    ] {
        let report = simulate(&script);
        assert_eq!(report.dry_run.status, DryRunStatus::Failed);
        assert!(report.dry_run.simulated_output.is_empty());
        assert_eq!(report.file_records.len(), 1);
        assert_eq!(report.file_records[0].outcome, Some(FileOutcome::Confirmed));
    }
}

#[test]
fn workbook_metadata_also_rejects_formula_in_other_sheet() {
    let report = run(
        &format!("{WORKBOOK}show doc sheets"),
        &fixtures(FORMULA),
        &grants(),
        CapabilitySet::console(),
        RuntimeLimits::default(),
    );
    assert_eq!(report.dry_run.status, DryRunStatus::Failed);
    assert!(report.dry_run.simulated_output.is_empty());
    assert_eq!(report.file_records.len(), 1);
}

#[test]
fn output_budget_applies_to_metadata_without_partial_output() {
    let report = run(
        &format!("{INSPECT}show doc columns"),
        &fixtures(ONE),
        &grants(),
        CapabilitySet::console(),
        RuntimeLimits {
            max_output_bytes: 5,
            ..RuntimeLimits::default()
        },
    );
    assert_eq!(report.dry_run.status, DryRunStatus::Failed);
    assert_eq!(
        report.dry_run.diagnostic.unwrap().code,
        DiagnosticCode::RuntimeLimit
    );
    assert!(report.dry_run.simulated_output.is_empty());
}

#[test]
fn check_analyzes_but_console_execution_is_disabled() {
    assert!(analyze_program(resolved(&format!("{INSPECT}show doc columns"))).is_ok());
    assert_eq!(
        check_program(resolved(INSPECT)).unwrap_err().code,
        DiagnosticCode::UnsupportedFeature
    );
}

#[cfg(feature = "experimental-files")]
#[test]
fn simulation_checker_still_cannot_authorize_a_real_port_even_in_inactive_branch() {
    use absoluta_core::{
        check_program_for_file_execution, file_port::preflight_file_access_with_xlsx,
    };
    let script = "if false:\n    inspect doc from: \"entrada/doc.xlsx\"";
    let real = check_program_for_file_execution(resolved(script)).unwrap();
    preflight_file_access_with_xlsx(&real, CapabilitySet::console(), &grants(), None).unwrap();
    let program = checked(script);
    assert_eq!(
        preflight_file_access_with_xlsx(&program, CapabilitySet::console(), &grants(), None)
            .unwrap_err()
            .code,
        DiagnosticCode::UnsupportedFeature
    );
}

#[test]
fn read_without_columns_retains_plain_text() {
    let report = simulate("read doc from: \"entrada/doc.csv\"\nshow doc");
    output(&report, &format!("{CSV}\n"));
}

#[test]
fn decoded_text_cannot_add_terminal_rows_or_columns_and_truncation_is_explicit() {
    let data = format!("x\n\"a\tb\nc\"\n{}\n", "é".repeat(50));
    let all = [
        FileFixture {
            path: "entrada",
            entry: FileFixtureEntry::Directory,
        },
        FileFixture {
            path: "entrada/doc.csv",
            entry: FileFixtureEntry::File(data.as_bytes()),
        },
    ];
    let report = run(
        &format!("{INSPECT}show doc"),
        &all,
        &grants(),
        CapabilitySet::console(),
        RuntimeLimits::default(),
    );
    assert_eq!(report.dry_run.status, DryRunStatus::Complete);
    assert_eq!(
        report.dry_run.simulated_output,
        format!(
            "\"x\"\n\"a\\tb\\nc\"\n\"{}\"…\nRows: 2 (showing 2)\n",
            "é".repeat(40)
        )
    );
}

#[test]
fn repeated_inspection_cannot_bypass_cumulative_read_budget() {
    let script = INSPECT.repeat(absoluta_core::file_budget::MAX_POC_READ_ATTEMPTS + 1);
    let report = simulate(&script);
    assert_eq!(report.dry_run.status, DryRunStatus::Failed);
    assert_eq!(
        report.dry_run.diagnostic.unwrap().code,
        DiagnosticCode::RuntimeLimit
    );
    assert!(report.dry_run.simulated_output.is_empty());
}
