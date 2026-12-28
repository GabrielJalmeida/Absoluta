use absoluta_core::file_journal::FileOutcome;
use absoluta_core::file_scope::{FileGrants, FileOperation, RelativePath};
use absoluta_core::{
    CapabilitySet, CheckedProgram, DiagnosticCode, DryRunStatus, Effect, FileDryRunConfig,
    FileDryRunReport, FileFixture, FileFixtureEntry, FileId, RuntimeLimits, SourceFile,
    analyze_effects, check_program_for_simulation, dry_run_program_with_files, lower_program,
    parse_program, resolve_program,
};

const ONE: &[u8] =
    include_bytes!("../../../tooling/xlsx-poc/tests/fixtures/physical/writer_1.xlsx");
const BAD: &[u8] = include_bytes!("../../../tooling/xlsx-poc/tests/fixtures/physical/suffix.xlsx");
const FORMULA: &[u8] =
    include_bytes!("../../../tooling/xlsx-poc/tests/fixtures/formula_other_sheet.xlsx");
const READ: &str = "read clientes from: \"entrada/clientes.xlsx\" sheet: \"Clientes\" columns:\n    text id\n    text nome\n    int idade\n    bool ativo\n";
const JSON: &str = r#"[{"id":"00001","nome":"João & Ana","idade":21,"ativo":true}]"#;

fn source(text: &str) -> SourceFile {
    SourceFile::from_bytes(FileId::new(1), "xlsx.abs".into(), text.as_bytes().to_vec()).unwrap()
}

fn checked(text: &str) -> CheckedProgram {
    check_program_for_simulation(
        resolve_program(lower_program(parse_program(&source(text)).unwrap())).unwrap(),
    )
    .unwrap()
}

fn snapshot(bytes: &[u8]) -> Vec<FileFixture<'_>> {
    vec![
        FileFixture {
            path: "entrada",
            entry: FileFixtureEntry::Directory,
        },
        FileFixture {
            path: "entrada/clientes.xlsx",
            entry: FileFixtureEntry::File(bytes),
        },
        FileFixture {
            path: "saida",
            entry: FileFixtureEntry::Directory,
        },
        FileFixture {
            path: "saida/ativos.json",
            entry: FileFixtureEntry::Absent,
        },
        FileFixture {
            path: "saida/ativos.csv",
            entry: FileFixtureEntry::Absent,
        },
    ]
}

fn grants() -> FileGrants {
    let mut grants = FileGrants::default();
    for (operation, directory) in [
        (FileOperation::Read, "entrada"),
        (FileOperation::Read, "saida"),
        (FileOperation::WriteNew, "saida"),
    ] {
        grants
            .grant_directory(operation, RelativePath::parse(directory).unwrap())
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

fn conditional(read: &str) -> String {
    let mut script = "show 99\nif false:\n".to_owned();
    for line in read.lines() {
        script.push_str("    ");
        script.push_str(line);
        script.push('\n');
    }
    script
}

#[test]
fn xlsx_reads_binary_then_filters_and_saves_exact_json_and_csv() {
    let script = format!(
        "{READ}ativos = filter clientes where ativo == true\nshow len(ativos)\nsave ativos to: \"saida/ativos.json\"\nsave ativos to: \"saida/ativos.csv\"\nread json from: \"saida/ativos.json\"\nshow json\nread csv from: \"saida/ativos.csv\"\nshow csv"
    );
    let report = simulate(&script, &snapshot(ONE));
    assert_eq!(
        report.dry_run.status,
        DryRunStatus::Complete,
        "{:?}",
        report.dry_run.diagnostic
    );
    assert_eq!(
        report.dry_run.simulated_output,
        format!("1\n{JSON}\nid,nome,idade,ativo\n00001,João & Ana,21,true\n\n")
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
fn sheet_is_contextual_and_schema_identity_is_unchanged() {
    let script = format!(
        "sheet = \"ordinary identifier\"\n{READ}read copia from: \"entrada/other.json\" columns:\n    text id\n    text nome\n    int idade\n    bool ativo\nclientes = copia\nshow sheet"
    );
    let program = checked(&script);
    assert_eq!(program.slot_types()[1], program.slot_types()[2]);
    let effects = analyze_effects(&program).unwrap();
    assert!(effects.iter().any(|r| r.effect == Effect::FileRead));
    assert!(effects.iter().any(|r| r.effect == Effect::ConsoleWrite));
}

#[test]
fn explicitly_selects_second_sheet() {
    let other = READ
        .replace("\"Clientes\"", "\"Outra\"")
        .replace("    text nome\n    int idade\n    bool ativo\n", "");
    let report = simulate(&format!("{other}show len(clientes)"), &snapshot(ONE));
    assert_eq!(report.dry_run.status, DryRunStatus::Complete);
    assert_eq!(report.dry_run.simulated_output, "1\n");
}

#[test]
fn sheet_literal_requires_valid_static_text() {
    for expression in [
        "name",
        "1",
        "true",
        "\"\"",
        "\"invalid/name\"",
        "\"12345678901234567890123456789012\"",
    ] {
        let read = READ.replace("\"Clientes\"", expression);
        let text = format!("name = \"Clientes\"\n{read}");
        let error =
            resolve_program(lower_program(parse_program(&source(&text)).unwrap())).unwrap_err();
        assert_eq!(
            error.code,
            DiagnosticCode::TypeMismatch,
            "{expression}: {error:?}"
        );
    }
}

#[test]
fn rejects_duplicate_conflicting_options_or_missing_columns() {
    for read in [
        READ.replace(" sheet:", " separator: \",\" sheet:"),
        READ.replace(" columns:", " separator: \",\" columns:"),
        READ.replace(" columns:", " sheet: \"Outra\" columns:"),
        "read t from: \"a.xlsx\" sheet: \"Clientes\"".into(),
    ] {
        assert!(parse_program(&source(&read)).is_err(), "{read}");
    }
}

#[test]
fn rejects_wrong_format_and_xlsx_save_before_effects() {
    for read in [
        READ.replace(".xlsx", ".csv"),
        READ.replace(".xlsx", ".json"),
        READ.replace(".xlsx", ".XLSX"),
        READ.replace(" sheet: \"Clientes\"", ""),
        format!("{READ}save clientes to: \"saida/new.xlsx\"\n"),
    ] {
        let report = simulate(&conditional(&read), &snapshot(ONE));
        failed(&report, DiagnosticCode::CapabilityDenied);
        assert!(report.dry_run.simulated_output.is_empty());
        assert!(report.file_records.is_empty());
    }
}

#[test]
fn checks_all_literal_path_choices() {
    let read = READ.replace("\"entrada/clientes.xlsx\"", "path");
    let script = format!(
        "path = \"entrada/clientes.xlsx\"\nif false:\n    path = \"entrada/other.csv\"\n{read}\nshow len(clientes)"
    );
    let report = simulate(&script, &snapshot(ONE));
    failed(&report, DiagnosticCode::CapabilityDenied);
    assert!(report.file_records.is_empty());
}

#[test]
fn missing_grants_and_policy_ceiling_deny_before_effects() {
    let program = checked(&format!(
        "show 99\n{READ}save clientes to: \"saida/ativos.json\""
    ));
    let mut read_only = FileGrants::default();
    read_only
        .grant_directory(FileOperation::Read, RelativePath::parse("entrada").unwrap())
        .unwrap();
    let fixtures = snapshot(ONE);
    let both = grants();
    let empty = FileGrants::default();
    for (grants, ceiling) in [(&read_only, None), (&both, Some(&empty))] {
        let report = dry_run_program_with_files(
            &program,
            &[],
            RuntimeLimits::default(),
            CapabilitySet::console(),
            FileDryRunConfig {
                fixtures: &fixtures,
                grants,
                ceiling,
            },
        );
        failed(&report, DiagnosticCode::CapabilityDenied);
        assert!(report.file_records.is_empty());
        assert!(report.dry_run.simulated_output.is_empty());
    }
}

#[test]
fn corrupted_or_formula_workbook_never_publishes() {
    for (bytes, diagnostic) in [(BAD, "InvalidZip"), (FORMULA, "Formula")] {
        let report = simulate(
            &format!("{READ}save clientes to: \"saida/ativos.json\""),
            &snapshot(bytes),
        );
        failed(&report, DiagnosticCode::FileOperationFailed);
        assert!(
            report
                .dry_run
                .diagnostic
                .unwrap()
                .message
                .contains(diagnostic)
        );
        assert_eq!(report.file_records.len(), 1);
        assert_eq!(report.file_records[0].outcome, Some(FileOutcome::Confirmed));
    }
}

#[test]
fn missing_sheet_has_no_fallback_and_missing_fixture_is_incomplete() {
    let report = simulate(&READ.replace("\"Clientes\"", "\"Missing\""), &snapshot(ONE));
    failed(&report, DiagnosticCode::FileOperationFailed);
    assert!(
        report
            .dry_run
            .diagnostic
            .unwrap()
            .message
            .contains("SheetNotFound")
    );
    let fixtures = [FileFixture {
        path: "entrada",
        entry: FileFixtureEntry::Directory,
    }];
    let report = simulate(READ, &fixtures);
    assert_eq!(report.dry_run.status, DryRunStatus::Incomplete);
    assert!(report.missing_file_fixture);
    assert_eq!(report.file_records[0].outcome, Some(FileOutcome::Unknown));
}

#[test]
fn preserves_text_contract_and_bounds_binary_read() {
    let report = simulate(
        "read raw from: \"entrada/clientes.xlsx\"\nshow raw",
        &snapshot(ONE),
    );
    failed(&report, DiagnosticCode::FileOperationFailed);
    assert_eq!(
        report.file_records[0].outcome,
        Some(FileOutcome::FailedKnown)
    );
    let report = dry_run_program_with_files(
        &checked(READ),
        &[],
        RuntimeLimits {
            max_text_bytes: ONE.len() - 1,
            ..RuntimeLimits::default()
        },
        CapabilitySet::console(),
        FileDryRunConfig {
            fixtures: &snapshot(ONE),
            grants: &grants(),
            ceiling: None,
        },
    );
    failed(&report, DiagnosticCode::RuntimeLimit);
    assert_eq!(report.file_records.len(), 1);
    assert_eq!(
        report.file_records[0].outcome,
        Some(FileOutcome::FailedKnown)
    );
}

#[cfg(feature = "experimental-files")]
#[test]
fn denies_legacy_text_only_port_even_unselected_before_any_effect() {
    use absoluta_core::file_port::{
        ExperimentalFilePort, FilePortConfig, FilePortError, preflight_file_access,
        run_program_with_file_port,
    };
    use absoluta_core::{RuntimeHost, check_program_for_file_execution};
    struct Spy;
    impl RuntimeHost for Spy {
        fn emit_output(&mut self, _: &str) -> Result<(), String> {
            panic!("unexpected console output");
        }
    }
    impl ExperimentalFilePort for Spy {
        fn read_text(&mut self, _: &RelativePath, _: usize) -> Result<String, FilePortError> {
            panic!("unexpected real read");
        }
        fn write_new(&mut self, _: &RelativePath, _: &str) -> Result<(), FilePortError> {
            panic!("unexpected real write");
        }
    }
    let program = check_program_for_file_execution(
        resolve_program(lower_program(
            parse_program(&source(&conditional(READ))).unwrap(),
        ))
        .unwrap(),
    )
    .unwrap();
    let allowed = grants();
    assert_eq!(
        preflight_file_access(&program, CapabilitySet::console(), &allowed, None)
            .unwrap_err()
            .code,
        DiagnosticCode::CapabilityDenied
    );
    let report = run_program_with_file_port(
        &program,
        &mut Spy,
        RuntimeLimits::default(),
        CapabilitySet::console(),
        FilePortConfig {
            port: &mut Spy,
            grants: &allowed,
            ceiling: None,
        },
    );
    assert_eq!(
        report.result.unwrap_err().code,
        DiagnosticCode::CapabilityDenied
    );
    assert!(report.records.is_empty());
}
