use absoluta_core::file_journal::FileOutcome;
use absoluta_core::file_scope::{FileGrants, FileOperation, RelativePath};
use absoluta_core::{
    CapabilitySet, CheckedProgram, DiagnosticCode, DryRunStatus, Effect, FileDryRunConfig,
    FileDryRunReport, FileFixture, FileFixtureEntry, FileId, RuntimeHost, RuntimeLimits,
    SourceFile, analyze_effects, check_program_for_simulation, dry_run_program_with_files,
    lower_program, parse_program, resolve_program, run_program,
};

const READ: &str =
    "read clientes from: \"entrada/clientes.csv\" columns:\n    text id\n    bool ativo\n";
const INPUT: &[u8] = b"id,ativo\n0001,true\n0002,false\n0003,true\n";
const PIPELINE: &str = "ativos = filter clientes where ativo == true\nshow len(clientes)\nshow len(ativos)\nsave ativos to: \"saida/ativos.csv\"\nread copia from: \"saida/ativos.csv\"\nshow copia";

fn fixture<'a>(path: &'a str, entry: FileFixtureEntry<'a>) -> FileFixture<'a> {
    FileFixture { path, entry }
}

fn snapshot(data: &[u8]) -> Vec<FileFixture<'_>> {
    vec![
        fixture("entrada", FileFixtureEntry::Directory),
        fixture("entrada/clientes.csv", FileFixtureEntry::File(data)),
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
fn executes_actual_filter_and_serializes_virtual_csv() {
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
    assert_eq!(report.dry_run.simulated_writes, 3);
    assert_eq!(report.file_records.len(), 3);
    assert!(
        report
            .file_records
            .iter()
            .all(|r| r.outcome == Some(FileOutcome::Confirmed))
    );
    assert_eq!(
        report
            .file_records
            .iter()
            .map(|r| r.operation)
            .collect::<Vec<_>>(),
        [
            FileOperation::Read,
            FileOperation::WriteNew,
            FileOperation::Read
        ]
    );
}

#[test]
fn preview_and_alias_preserve_original_and_empty_table() {
    let report = simulate(
        &format!(
            "{READ}alias = clientes\nativos = filter alias where ativo == true\nshow ativos\nvazios = filter ativos where ativo == false\nshow vazios\nshow len(clientes)"
        ),
        &snapshot(INPUT),
    );
    assert_eq!(
        report.dry_run.status,
        DryRunStatus::Complete,
        "{:?}",
        report.dry_run.diagnostic
    );
    assert_eq!(
        report.dry_run.simulated_output,
        "id\tativo\n\"0001\"\ttrue\n\"0003\"\ttrue\nRows: 2 (showing 2)\nid\tativo\nRows: 0 (showing 0)\n3\n"
    );
}

#[test]
fn uses_explicit_separator_and_default_comma_for_output() {
    let source = READ.replace(" columns:", " separator: \";\" columns:");
    let report = simulate(
        &format!("{source}{PIPELINE}"),
        &snapshot(b"id;ativo\n0001;true\n0002;false\n"),
    );
    assert_eq!(
        report.dry_run.status,
        DryRunStatus::Complete,
        "{:?}",
        report.dry_run.diagnostic
    );
    assert_eq!(
        report.dry_run.simulated_output,
        "2\n1\nid,ativo\n0001,true\n\n"
    );
}

#[test]
fn reports_potential_read_and_write_even_in_unselected_branch() {
    let program = checked(&format!(
        "{READ}if false:\n    save clientes to: \"saida/ativos.csv\"\nshow len(clientes)"
    ));
    let effects = analyze_effects(&program).unwrap();
    assert!(effects.iter().any(|r| r.effect == Effect::FileRead));
    assert!(effects.iter().any(|r| r.effect == Effect::FileWriteNew));
    assert!(effects.iter().any(|r| r.effect == Effect::ConsoleWrite));
}

#[test]
fn denied_grants_stop_before_any_console_or_virtual_file_effect() {
    let program = checked(&format!(
        "show \"before\"\n{READ}save clientes to: \"saida/ativos.csv\""
    ));
    let mut reads = FileGrants::default();
    reads
        .grant_directory(FileOperation::Read, RelativePath::parse("entrada").unwrap())
        .unwrap();
    let full = grants();
    for (grant, ceiling) in [(&reads, None), (&full, Some(&reads))] {
        let report = dry_run_program_with_files(
            &program,
            &[],
            RuntimeLimits::default(),
            CapabilitySet::console(),
            FileDryRunConfig {
                fixtures: &snapshot(INPUT),
                grants: grant,
                ceiling,
            },
        );
        failed(&report, DiagnosticCode::CapabilityDenied);
        assert!(report.file_records.is_empty());
        assert!(report.dry_run.simulated_output.is_empty());
    }
}

#[test]
fn validates_csv_extension_even_after_text_read_of_same_path_slot() {
    let report = simulate(
        "show \"before\"\npath = \"entrada/not_csv.txt\"\nread plain from: path\nread tab from: path columns:\n    text id",
        &snapshot(INPUT),
    );
    failed(&report, DiagnosticCode::CapabilityDenied);
    assert!(report.file_records.is_empty());
    assert!(report.dry_run.simulated_output.is_empty());
}

#[test]
fn wrong_save_extension_is_denied_even_in_unselected_branch() {
    let report = simulate(
        &format!("{READ}if false:\n    save clientes to: \"saida/invalid.txt\"\nshow 1"),
        &snapshot(INPUT),
    );
    failed(&report, DiagnosticCode::CapabilityDenied);
    assert!(report.file_records.is_empty());
    assert!(report.dry_run.simulated_output.is_empty());
}

#[test]
fn ask_supplied_csv_path_is_not_grantable_authority() {
    let report = dry_run_program_with_files(
        &checked("ask path\nread clientes from: path columns:\n    text id"),
        &[b"entrada/clientes.csv".to_vec()],
        RuntimeLimits::default(),
        CapabilitySet::console(),
        FileDryRunConfig {
            fixtures: &snapshot(INPUT),
            grants: &grants(),
            ceiling: None,
        },
    );
    failed(&report, DiagnosticCode::CapabilityDenied);
    assert_eq!(report.dry_run.fixture_responses, 0);
    assert!(report.file_records.is_empty());
}

#[test]
fn invalid_last_record_stops_pipeline_and_never_serializes() {
    let report = simulate(
        &format!("{READ}{PIPELINE}"),
        &snapshot(b"id,ativo\n0001,true\nPRIVATE,falsehood\n"),
    );
    failed(&report, DiagnosticCode::FileOperationFailed);
    let error = report.dry_run.diagnostic.unwrap();
    assert!(error.message.contains("record 3"));
    assert!(!error.message.contains("PRIVATE"));
    assert!(report.dry_run.simulated_output.is_empty());
    assert_eq!(report.file_records.len(), 1);
    // The virtual byte read completed, even though data validation failed.
    assert_eq!(report.file_records[0].outcome, Some(FileOutcome::Confirmed));
}

#[test]
fn absent_unknown_fixture_is_not_replaced_by_fake_table() {
    let fixtures = [fixture("entrada", FileFixtureEntry::Directory)];
    let report = simulate(&format!("{READ}show len(clientes)"), &fixtures);
    assert_eq!(report.dry_run.status, DryRunStatus::Incomplete);
    assert!(report.missing_file_fixture);
    assert!(report.dry_run.simulated_output.is_empty());
    assert_eq!(report.file_records[0].outcome, Some(FileOutcome::Unknown));
}

#[test]
fn spreadsheet_risk_is_rejected_before_virtual_save_admission() {
    let report = simulate(
        &format!("{READ}save clientes to: \"saida/ativos.csv\""),
        &snapshot(b"id,ativo\n=1+2,true\n"),
    );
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
    assert!(report.dry_run.simulated_output.is_empty());
}

#[test]
fn directory_grants_do_not_authorize_overwrite() {
    let mut fixtures = snapshot(INPUT);
    fixtures.pop();
    fixtures.push(fixture(
        "saida/ativos.csv",
        FileFixtureEntry::File(b"existing"),
    ));
    let report = simulate(
        &format!("{READ}save clientes to: \"saida/ativos.csv\"\nshow 1"),
        &fixtures,
    );
    failed(&report, DiagnosticCode::FileOperationFailed);
    assert_eq!(report.file_records.len(), 2);
    assert_eq!(
        report.file_records[1].outcome,
        Some(FileOutcome::FailedKnown)
    );
    assert!(report.dry_run.simulated_output.is_empty());
}

#[test]
fn preview_respects_shared_console_output_budget() {
    let report = dry_run_program_with_files(
        &checked(&format!("{READ}show 1\nshow clientes")),
        &[],
        RuntimeLimits {
            max_output_bytes: 3,
            ..RuntimeLimits::default()
        },
        CapabilitySet::console(),
        FileDryRunConfig {
            fixtures: &snapshot(INPUT),
            grants: &grants(),
            ceiling: None,
        },
    );
    failed(&report, DiagnosticCode::RuntimeLimit);
    assert_eq!(report.dry_run.simulated_output, "1\n");
    assert_eq!(report.dry_run.simulated_writes, 1);
}

#[derive(Default)]
struct Spy(usize);

impl RuntimeHost for Spy {
    fn emit_output(&mut self, _: &str) -> Result<(), String> {
        self.0 += 1;
        Ok(())
    }
}

#[test]
fn ordinary_execution_refuses_even_simulation_checked_program() {
    let program = checked(&format!("show \"before\"\n{READ}show len(clientes)"));
    let mut host = Spy::default();
    let error = run_program(&program, &mut host, RuntimeLimits::default()).unwrap_err();
    assert_eq!(error.code, DiagnosticCode::UnsupportedFeature);
    assert_eq!(host.0, 0);
}

#[cfg(feature = "experimental-files")]
#[test]
fn experimental_port_and_its_preflight_refuse_simulation_checked_program() {
    use absoluta_core::file_port::{
        ExperimentalFilePort, FilePortConfig, FilePortError, preflight_file_access,
        run_program_with_file_port,
    };
    struct Port;
    impl ExperimentalFilePort for Port {
        fn read_text(&mut self, _: &RelativePath, _: usize) -> Result<String, FilePortError> {
            panic!("real port reached");
        }
        fn write_new(&mut self, _: &RelativePath, _: &str) -> Result<(), FilePortError> {
            panic!("real port reached");
        }
    }
    let program = checked(&format!("show \"before\"\n{READ}"));
    let grants = grants();
    let caps = CapabilitySet::console();
    assert_eq!(
        preflight_file_access(&program, caps, &grants, None)
            .unwrap_err()
            .code,
        DiagnosticCode::UnsupportedFeature
    );
    let mut host = Spy::default();
    let report = run_program_with_file_port(
        &program,
        &mut host,
        RuntimeLimits::default(),
        caps,
        FilePortConfig {
            port: &mut Port,
            grants: &grants,
            ceiling: None,
        },
    );
    assert_eq!(
        report.result.unwrap_err().code,
        DiagnosticCode::UnsupportedFeature
    );
    assert!(report.records.is_empty());
    assert_eq!(host.0, 0);
}
