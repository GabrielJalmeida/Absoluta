use absoluta_core::file_journal::FileOutcome;
use absoluta_core::file_scope::{FileGrants, FileOperation, RelativePath};
use absoluta_core::{
    CapabilitySet, CheckedProgram, DiagnosticCode, DryRunStatus, Effect, FileDryRunConfig,
    FileDryRunReport, FileFixture, FileFixtureEntry, FileId, RuntimeLimits, SourceFile,
    analyze_effects, check_program_for_simulation, dry_run_program_with_files, lower_program,
    parse_program, resolve_program,
};

const READ: &str =
    "read clientes from: \"entrada/clientes.json\" columns:\n    text id\n    bool ativo\n";
const INPUT: &[u8] =
    br#"[{"ativo":true,"id":"0001"},{"id":"0002","ativo":false},{"id":"0003","ativo":true}]"#;
const PIPELINE: &str = "ativos = filter clientes where ativo == true\nshow len(clientes)\nshow len(ativos)\nsave ativos to: \"saida/ativos.csv\"\nread copia from: \"saida/ativos.csv\"\nshow copia";

fn fixture<'a>(path: &'a str, entry: FileFixtureEntry<'a>) -> FileFixture<'a> {
    FileFixture { path, entry }
}

fn snapshot(data: &[u8]) -> Vec<FileFixture<'_>> {
    vec![
        fixture("entrada", FileFixtureEntry::Directory),
        fixture("entrada/clientes.json", FileFixtureEntry::File(data)),
        fixture("saida", FileFixtureEntry::Directory),
        fixture("saida/ativos.csv", FileFixtureEntry::Absent),
    ]
}

fn checked(text: &str) -> CheckedProgram {
    let source =
        SourceFile::from_bytes(FileId::new(1), "table.abs".into(), text.as_bytes().to_vec())
            .unwrap();
    check_program_for_simulation(
        resolve_program(lower_program(parse_program(&source).unwrap())).unwrap(),
    )
    .unwrap()
}

fn grants() -> FileGrants {
    let mut grants = FileGrants::default();
    for (operation, root) in [
        (FileOperation::Read, "entrada"),
        (FileOperation::Read, "saida"),
        (FileOperation::WriteNew, "saida"),
    ] {
        grants
            .grant_directory(operation, RelativePath::parse(root).unwrap())
            .unwrap();
    }
    grants
}

fn simulate(text: &str, fixtures: &[FileFixture<'_>]) -> FileDryRunReport {
    dry_run_program_with_files(
        &checked(text),
        &[],
        RuntimeLimits::default(),
        CapabilitySet::console(),
        FileDryRunConfig {
            fixtures,
            grants: &grants(),
            ceiling: None,
        },
    )
}

fn failed(report: &FileDryRunReport, code: DiagnosticCode) {
    assert_eq!(report.dry_run.status, DryRunStatus::Failed);
    assert_eq!(report.dry_run.diagnostic.as_ref().unwrap().code, code);
}

#[test]
fn json_read_reuses_filter_len_and_virtual_csv_save() {
    let report = simulate(&format!("{READ}{PIPELINE}"), &snapshot(INPUT));
    assert_eq!(
        report.dry_run.status,
        DryRunStatus::Complete,
        "{:?}",
        report.dry_run.diagnostic
    );
    assert_eq!(
        report.dry_run.simulated_output,
        "3\n2\nid,ativo\n0001,true\n0003,true\n\n"
    );
    assert_eq!(report.file_records.len(), 3);
    assert!(
        report
            .file_records
            .iter()
            .all(|r| r.outcome == Some(FileOutcome::Confirmed))
    );
}

#[test]
fn json_and_csv_share_schema_identity_and_effects() {
    let script = format!(
        "{READ}read csv from: \"entrada/other.csv\" columns:\n    text id\n    bool ativo\nclientes = csv\nshow len(clientes)"
    );
    let program = checked(&script);
    assert_eq!(program.slot_types()[0], program.slot_types()[1]);
    let effects = analyze_effects(&program).unwrap();
    assert!(effects.iter().any(|r| r.effect == Effect::FileRead));
    assert!(effects.iter().any(|r| r.effect == Effect::ConsoleWrite));
    let mut fixtures = snapshot(INPUT);
    fixtures.push(fixture(
        "entrada/other.csv",
        FileFixtureEntry::File(b"id,ativo\n0007,true\n"),
    ));
    let report = simulate(&script, &fixtures);
    assert_eq!(report.dry_run.status, DryRunStatus::Complete);
    assert_eq!(report.dry_run.simulated_output, "1\n");
}

#[test]
fn invalid_last_record_never_admits_virtual_save() {
    let report = simulate(
        &format!("{READ}{PIPELINE}"),
        &snapshot(br#"[{"id":"0001","ativo":true},{"id":"PRIVATE","ativo":"bad"}]"#),
    );
    failed(&report, DiagnosticCode::FileOperationFailed);
    assert!(report.dry_run.simulated_output.is_empty());
    let error = report.dry_run.diagnostic.unwrap();
    assert!(error.message.contains("record 2"));
    assert!(!error.message.contains("PRIVATE"));
    assert_eq!(report.file_records.len(), 1);
    assert_eq!(report.file_records[0].outcome, Some(FileOutcome::Confirmed));
}

#[test]
fn explicit_separator_on_json_is_denied_before_effects() {
    let read = READ.replace(" columns:", " separator: \",\" columns:");
    let report = simulate(&format!("show 99\n{read}"), &snapshot(INPUT));
    failed(&report, DiagnosticCode::CapabilityDenied);
    assert!(report.dry_run.simulated_output.is_empty());
    assert!(report.file_records.is_empty());
}

#[test]
fn cached_default_read_does_not_skip_stricter_separator_check() {
    let script = "path = \"entrada/clientes.json\"\nread plain from: path\nread first from: path columns:\n    text id\n    bool ativo\nif false:\n    read second from: path separator: \",\" columns:\n        text id\n        bool ativo";
    let report = simulate(script, &snapshot(INPUT));
    failed(&report, DiagnosticCode::CapabilityDenied);
    assert!(report.file_records.is_empty());
    assert!(report.dry_run.simulated_output.is_empty());
}

#[test]
fn unsupported_save_formats_stay_denied_in_unselected_branches() {
    for extension in ["xlsx", "txt", "JSON"] {
        let script =
            format!("{READ}if false:\n    save clientes to: \"saida/ativos.{extension}\"\nshow 99");
        let report = simulate(&script, &snapshot(INPUT));
        failed(&report, DiagnosticCode::CapabilityDenied);
        assert!(report.file_records.is_empty());
        assert!(report.dry_run.simulated_output.is_empty());
    }
}

#[test]
fn every_path_choice_is_validated_not_just_selected_path() {
    let script = "path = \"entrada/clientes.json\"\nif false:\n    path = \"entrada/unknown.xlsx\"\nread clientes from: path columns:\n    text id\n    bool ativo\nshow len(clientes)";
    let report = simulate(script, &snapshot(INPUT));
    failed(&report, DiagnosticCode::CapabilityDenied);
    assert!(report.file_records.is_empty());
}

#[test]
fn missing_json_fixture_remains_incomplete() {
    let fixtures = [fixture("entrada", FileFixtureEntry::Directory)];
    let report = simulate(&format!("{READ}show len(clientes)"), &fixtures);
    assert_eq!(report.dry_run.status, DryRunStatus::Incomplete);
    assert!(report.missing_file_fixture);
    assert!(report.dry_run.simulated_output.is_empty());
    assert_eq!(report.file_records[0].outcome, Some(FileOutcome::Unknown));
}

#[test]
fn formula_like_text_fails_csv_save_without_write_admission() {
    let script = format!("{READ}save clientes to: \"saida/ativos.csv\"");
    let report = simulate(&script, &snapshot(br#"[{"id":"=1+2","ativo":true}]"#));
    failed(&report, DiagnosticCode::FileOperationFailed);
    assert!(
        report
            .dry_run
            .diagnostic
            .unwrap()
            .message
            .contains("FormulaRisk")
    );
    assert_eq!(report.file_records.len(), 1);
}

#[test]
fn missing_write_grant_denies_before_json_read() {
    let program = checked(&format!(
        "show 99\n{READ}save clientes to: \"saida/ativos.csv\""
    ));
    let mut read = FileGrants::default();
    read.grant_directory(FileOperation::Read, RelativePath::parse("entrada").unwrap())
        .unwrap();
    let report = dry_run_program_with_files(
        &program,
        &[],
        RuntimeLimits::default(),
        CapabilitySet::console(),
        FileDryRunConfig {
            fixtures: &snapshot(INPUT),
            grants: &read,
            ceiling: None,
        },
    );
    failed(&report, DiagnosticCode::CapabilityDenied);
    assert!(report.file_records.is_empty());
    assert!(report.dry_run.simulated_output.is_empty());
}

#[test]
fn json_to_json_virtual_save_reads_back_exact_bytes() {
    let script = format!(
        "{READ}ativos = filter clientes where ativo == true\nsave ativos to: \"saida/ativos.json\"\nread copia from: \"saida/ativos.json\"\nshow copia"
    );
    let mut fixtures = snapshot(INPUT);
    fixtures.push(fixture("saida/ativos.json", FileFixtureEntry::Absent));
    let report = simulate(&script, &fixtures);
    assert_eq!(
        report.dry_run.status,
        DryRunStatus::Complete,
        "{:?}",
        report.dry_run.diagnostic
    );
    assert_eq!(
        report.dry_run.simulated_output,
        "[{\"id\":\"0001\",\"ativo\":true},{\"id\":\"0003\",\"ativo\":true}]\n"
    );
    assert_eq!(report.file_records.len(), 3);
    assert!(
        report
            .file_records
            .iter()
            .all(|r| r.outcome == Some(FileOutcome::Confirmed))
    );
}

#[test]
fn csv_to_json_to_csv_virtual_roundtrip() {
    let script = "read dados from: \"entrada/clientes.csv\" columns:\n    text id\n    bool ativo\nativos = filter dados where ativo == true\nsave ativos to: \"saida/ativos.json\"\nread copia from: \"saida/ativos.json\" columns:\n    text id\n    bool ativo\nsave copia to: \"saida/ativos.csv\"\nread texto from: \"saida/ativos.csv\"\nshow texto";
    let mut fixtures = snapshot(INPUT);
    fixtures.push(fixture(
        "entrada/clientes.csv",
        FileFixtureEntry::File(b"id,ativo\n0001,true\n0002,false\n0003,true\n"),
    ));
    fixtures.push(fixture("saida/ativos.json", FileFixtureEntry::Absent));
    let report = simulate(script, &fixtures);
    assert_eq!(
        report.dry_run.status,
        DryRunStatus::Complete,
        "{:?}",
        report.dry_run.diagnostic
    );
    assert_eq!(
        report.dry_run.simulated_output,
        "id,ativo\n0001,true\n0003,true\n\n"
    );
    assert_eq!(report.file_records.len(), 5);
    assert!(
        report
            .file_records
            .iter()
            .all(|r| r.outcome == Some(FileOutcome::Confirmed))
    );
}

#[test]
fn json_save_requires_write_grant_even_for_unselected_branch() {
    let script = format!("show 99\n{READ}if false:\n    save clientes to: \"saida/ativos.json\"");
    let program = checked(&script);
    let mut read = FileGrants::default();
    read.grant_directory(FileOperation::Read, RelativePath::parse("entrada").unwrap())
        .unwrap();
    let report = dry_run_program_with_files(
        &program,
        &[],
        RuntimeLimits::default(),
        CapabilitySet::console(),
        FileDryRunConfig {
            fixtures: &snapshot(INPUT),
            grants: &read,
            ceiling: None,
        },
    );
    failed(&report, DiagnosticCode::CapabilityDenied);
    assert!(report.file_records.is_empty());
    assert!(report.dry_run.simulated_output.is_empty());
}

#[test]
fn existing_virtual_json_destination_conflict_stops_after_known_failure() {
    let script = format!("{READ}save clientes to: \"saida/ativos.json\"\nshow 99");
    let mut fixtures = snapshot(INPUT);
    fixtures.push(fixture(
        "saida/ativos.json",
        FileFixtureEntry::File(b"original"),
    ));
    let report = simulate(&script, &fixtures);
    failed(&report, DiagnosticCode::FileOperationFailed);
    assert_eq!(report.file_records.len(), 2);
    assert_eq!(
        report.file_records[1].outcome,
        Some(FileOutcome::FailedKnown)
    );
    assert!(report.dry_run.simulated_output.is_empty());
}

#[test]
fn output_text_limit_is_checked_before_virtual_write_admission() {
    // Small CSV, many repeated long column names => encoded JSON much larger.
    let names: Vec<_> = (0..16).map(|i| format!("column_{i:02}")).collect();
    let mut csv = names.join(",");
    csv.push('\n');
    csv.push_str(&format!("{}\n", ",".repeat(15)).repeat(8000));
    let cols = names
        .iter()
        .map(|n| format!("    text {n}\n"))
        .collect::<String>();
    let script = format!(
        "read dados from: \"entrada/clientes.csv\" columns:\n{cols}save dados to: \"saida/ativos.json\""
    );
    let fixtures = [
        fixture("entrada", FileFixtureEntry::Directory),
        fixture(
            "entrada/clientes.csv",
            FileFixtureEntry::File(csv.as_bytes()),
        ),
        fixture("saida", FileFixtureEntry::Directory),
        fixture("saida/ativos.json", FileFixtureEntry::Absent),
    ];
    let report = simulate(&script, &fixtures);
    failed(&report, DiagnosticCode::RuntimeLimit);
    assert_eq!(report.file_records.len(), 1);
    assert_eq!(report.file_records[0].outcome, Some(FileOutcome::Confirmed));
}
