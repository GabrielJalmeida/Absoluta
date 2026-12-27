//! Feature-only trusted port contract. No real filesystem here; CLI
//! adapter_api exercises the actual bound source and persistent journal.
#![cfg(feature = "experimental-files")]

use absoluta_core::file_journal::FileOutcome;
use absoluta_core::file_port::{
    ExperimentalFilePort, FilePortConfig, FilePortError, FilePortReport, preflight_file_access,
    run_program_with_file_port,
};
use absoluta_core::file_scope::{FileGrants, FileOperation, RelativePath};
use absoluta_core::{
    CapabilitySet, CheckedProgram, DiagnosticCode, FileId, RuntimeHost, RuntimeLimits, SourceFile,
    check_program_for_file_execution, lower_program, parse_program, resolve_program, run_program,
};

const READ: &str =
    "read clientes from: \"entrada/clientes.csv\" columns:\n    text id\n    bool ativo\n";
const SAVE: &str = "ativos = filter clientes where ativo == true\nsave ativos to: \"saida/ativos.csv\"\nshow len(ativos)";

fn checked(script: &str) -> CheckedProgram {
    let source = SourceFile::from_bytes(
        FileId::new(1),
        "table.abs".into(),
        script.as_bytes().to_vec(),
    )
    .unwrap();
    check_program_for_file_execution(
        resolve_program(lower_program(parse_program(&source).unwrap())).unwrap(),
    )
    .unwrap()
}

fn grants(write: bool) -> FileGrants {
    let mut grants = FileGrants::default();
    grants
        .grant_directory(FileOperation::Read, RelativePath::parse("entrada").unwrap())
        .unwrap();
    if write {
        grants
            .grant_directory(
                FileOperation::WriteNew,
                RelativePath::parse("saida").unwrap(),
            )
            .unwrap();
    }
    grants
}

#[derive(Default)]
struct Host(String);

impl RuntimeHost for Host {
    fn emit_output(&mut self, text: &str) -> Result<(), String> {
        self.0.push_str(text);
        Ok(())
    }
}

struct Port {
    input: String,
    reads: usize,
    writes: Vec<String>,
    write_error: Option<FilePortError>,
}

impl Port {
    fn new(input: &str) -> Self {
        Self {
            input: input.to_owned(),
            reads: 0,
            writes: Vec::new(),
            write_error: None,
        }
    }
}

impl ExperimentalFilePort for Port {
    fn read_text(
        &mut self,
        path: &RelativePath,
        max_bytes: usize,
    ) -> Result<String, FilePortError> {
        assert!(matches!(
            path.as_str(),
            "entrada/clientes.csv" | "entrada/clientes.json"
        ));
        self.reads += 1;
        if self.input.len() > max_bytes {
            return Err(FilePortError::Limit);
        }
        Ok(self.input.clone())
    }

    fn write_new(&mut self, path: &RelativePath, text: &str) -> Result<(), FilePortError> {
        assert!(matches!(
            path.as_str(),
            "saida/ativos.csv" | "saida/ativos.json"
        ));
        self.writes.push(text.to_owned());
        match self.write_error {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }
}

fn run(
    program: &CheckedProgram,
    host: &mut Host,
    port: &mut Port,
    grants: &FileGrants,
    ceiling: Option<&FileGrants>,
) -> FilePortReport {
    run_program_with_file_port(
        program,
        host,
        RuntimeLimits::default(),
        CapabilitySet::console(),
        FilePortConfig {
            port,
            grants,
            ceiling,
        },
    )
}

#[test]
fn explicit_file_checker_is_not_a_grant_and_console_run_still_refuses_tables() {
    let program = checked(&format!("show 99\n{READ}{SAVE}"));
    let mut host = Host::default();
    let mut port = Port::new("id,ativo\n0001,true\n");
    let error = run_program(&program, &mut host, RuntimeLimits::default()).unwrap_err();
    assert_eq!(error.code, DiagnosticCode::UnsupportedFeature);
    let read = grants(false);
    let full = grants(true);
    for (grants, ceiling) in [(&read, None), (&full, Some(&read))] {
        let error =
            preflight_file_access(&program, CapabilitySet::console(), grants, ceiling).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::CapabilityDenied);
        let report = run(&program, &mut host, &mut port, grants, ceiling);
        assert_eq!(
            report.result.unwrap_err().code,
            DiagnosticCode::CapabilityDenied
        );
        assert!(report.records.is_empty());
    }
    assert!(host.0.is_empty());
    assert_eq!(port.reads, 0);
    assert!(port.writes.is_empty());
}

#[test]
fn real_port_reuses_typed_filter_and_exact_serialization() {
    let program = checked(&format!("{READ}{SAVE}"));
    let grants = grants(true);
    let mut host = Host::default();
    let mut port = Port::new("id,ativo\n0001,true\n0002,false\n0003,true\n");
    preflight_file_access(&program, CapabilitySet::console(), &grants, None).unwrap();
    let report = run(&program, &mut host, &mut port, &grants, None);
    assert!(report.result.is_ok(), "{:?}", report.result);
    assert_eq!(port.reads, 1);
    assert_eq!(port.writes, ["id,ativo\n0001,true\n0003,true\n"]);
    assert_eq!(host.0, "2\n");
    assert_eq!(report.records.len(), 2);
    assert_eq!(report.records[0].operation, FileOperation::Read);
    assert_eq!(report.records[1].operation, FileOperation::WriteNew);
    assert!(
        report
            .records
            .iter()
            .all(|record| record.outcome == Some(FileOutcome::Confirmed))
    );
}

#[test]
fn real_port_data_and_formula_failures_have_no_write_admission() {
    for (input, fragment) in [
        ("id,ativo\n0001,true\nPRIVATE,invalid\n", "record 3"),
        ("id,ativo\n=1+2,true\n", "FormulaRisk"),
    ] {
        let program = checked(&format!("{READ}{SAVE}"));
        let mut host = Host::default();
        let mut port = Port::new(input);
        let report = run(&program, &mut host, &mut port, &grants(true), None);
        let error = report.result.unwrap_err();
        assert_eq!(error.code, DiagnosticCode::FileOperationFailed);
        assert!(error.message.contains(fragment), "{error:?}");
        assert!(!error.message.contains("PRIVATE"));
        assert!(host.0.is_empty());
        assert!(port.writes.is_empty());
        assert_eq!(report.records.len(), 1);
        assert_eq!(report.records[0].outcome, Some(FileOutcome::Confirmed));
    }
}

#[test]
fn real_port_unknown_write_stops_before_later_console_effect() {
    let program = checked(&format!("{READ}{SAVE}"));
    let mut host = Host::default();
    let mut port = Port::new("id,ativo\n0001,true\n");
    port.write_error = Some(FilePortError::Unknown);
    let report = run(&program, &mut host, &mut port, &grants(true), None);
    assert_eq!(
        report.result.unwrap_err().code,
        DiagnosticCode::FileOutcomeUnknown
    );
    assert!(host.0.is_empty());
    assert_eq!(port.reads, 1);
    assert_eq!(port.writes.len(), 1);
    assert_eq!(report.records.len(), 2);
    assert_eq!(report.records[0].outcome, Some(FileOutcome::Confirmed));
    assert_eq!(report.records[1].outcome, Some(FileOutcome::Unknown));
}

#[test]
fn real_port_converts_both_formats_using_the_same_grants() {
    let json_read = READ.replace("clientes.csv", "clientes.json");
    let json_save = SAVE.replace("ativos.csv", "ativos.json");
    let json_input = r#"[{"ativo":true,"id":"0001"},{"id":"0002","ativo":false}]"#;
    let json_output = r#"[{"id":"0001","ativo":true}]"#;
    for (read, save, input, expected) in [
        (
            READ,
            json_save.as_str(),
            "id,ativo\n0001,true\n0002,false\n",
            json_output,
        ),
        (
            json_read.as_str(),
            SAVE,
            json_input,
            "id,ativo\n0001,true\n",
        ),
        (
            json_read.as_str(),
            json_save.as_str(),
            json_input,
            json_output,
        ),
    ] {
        let program = checked(&format!("{read}{save}"));
        let grants = grants(true);
        preflight_file_access(&program, CapabilitySet::console(), &grants, None).unwrap();
        let mut host = Host::default();
        let mut port = Port::new(input);
        let report = run(&program, &mut host, &mut port, &grants, None);
        assert!(report.result.is_ok(), "{:?}", report.result);
        assert_eq!(port.reads, 1);
        assert_eq!(port.writes, [expected]);
        assert_eq!(host.0, "1\n");
        assert_eq!(report.records.len(), 2);
        assert!(
            report
                .records
                .iter()
                .all(|r| r.outcome == Some(FileOutcome::Confirmed))
        );
    }
}

#[test]
fn real_json_denies_missing_grants_or_incompatible_formats_before_any_effect() {
    let json = READ.replace("clientes.csv", "clientes.json");
    let invalid_separator = "if false:\n    read clientes from: \"entrada/clientes.json\" separator: \";\" columns:\n        text id\n";
    let invalid_read = READ.replace("clientes.csv", "clientes.xlsx");
    let invalid_save = SAVE.replace("ativos.csv", "ativos.JSON");
    for (script, write) in [
        (format!("show 99\n{json}{SAVE}"), false),
        (format!("show 99\n{invalid_separator}"), true),
        (format!("show 99\n{invalid_read}{SAVE}"), true),
        (format!("show 99\n{json}{invalid_save}"), true),
    ] {
        let program = checked(&script);
        let grants = grants(write);
        let error =
            preflight_file_access(&program, CapabilitySet::console(), &grants, None).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::CapabilityDenied);
        let mut host = Host::default();
        let mut port = Port::new("[]");
        let report = run(&program, &mut host, &mut port, &grants, None);
        assert_eq!(
            report.result.unwrap_err().code,
            DiagnosticCode::CapabilityDenied
        );
        assert!(report.records.is_empty());
        assert!(host.0.is_empty());
        assert_eq!(port.reads, 0);
        assert!(port.writes.is_empty());
    }
}
