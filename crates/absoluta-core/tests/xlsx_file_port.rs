//! Trusted host port contract; physical IO covered by CLI adapter tests.
#![cfg(feature = "experimental-files")]

use absoluta_core::file_journal::FileOutcome;
use absoluta_core::file_port::{
    ExperimentalFilePort, FilePortConfig, FilePortError, FilePortReport, preflight_file_access,
    preflight_file_access_with_xlsx, run_program_with_file_port,
};
use absoluta_core::file_scope::{FileGrants, FileOperation, RelativePath};
use absoluta_core::{
    CapabilitySet, CheckedProgram, DiagnosticCode, FileId, RuntimeHost, RuntimeLimits, SourceFile,
    check_program_for_file_execution, lower_program, parse_program, resolve_program,
};

const ONE: &[u8] =
    include_bytes!("../../../tooling/xlsx-poc/tests/fixtures/physical/writer_1.xlsx");
const BAD: &[u8] = include_bytes!("../../../tooling/xlsx-poc/tests/fixtures/physical/suffix.xlsx");
const FORMULA: &[u8] =
    include_bytes!("../../../tooling/xlsx-poc/tests/fixtures/formula_other_sheet.xlsx");
const READ: &str = "read clientes from: \"entrada/clientes.xlsx\" sheet: \"Clientes\" columns:\n    text id\n    text nome\n    int idade\n    bool ativo\n";
const SAVE: &str = "ativos = filter clientes where ativo == true\nsave ativos to: \"saida/ativos.json\"\nshow len(ativos)";
const EXPECTED: &str = r#"[{"id":"00001","nome":"João & Ana","idade":21,"ativo":true}]"#;

fn checked(script: &str) -> CheckedProgram {
    let source = SourceFile::from_bytes(
        FileId::new(1),
        "xlsx.abs".into(),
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

struct Port<'a> {
    input: &'a [u8],
    support: bool,
    result_error: Option<FilePortError>,
    overreport: bool,
    binary_reads: usize,
    writes: Vec<String>,
}
impl<'a> Port<'a> {
    fn new(input: &'a [u8]) -> Self {
        Self {
            input,
            support: true,
            result_error: None,
            overreport: false,
            binary_reads: 0,
            writes: Vec::new(),
        }
    }
}
impl ExperimentalFilePort for Port<'_> {
    fn read_text(&mut self, _: &RelativePath, _: usize) -> Result<String, FilePortError> {
        panic!("typed XLSX must never use text read");
    }
    fn supports_xlsx(&self) -> bool {
        self.support
    }
    fn read_xlsx(
        &mut self,
        path: &RelativePath,
        max_bytes: usize,
    ) -> Result<Vec<u8>, FilePortError> {
        assert_eq!(path.as_str(), "entrada/clientes.xlsx");
        self.binary_reads += 1;
        if let Some(error) = self.result_error {
            return Err(error);
        }
        if !self.overreport && self.input.len() > max_bytes {
            return Err(FilePortError::Limit);
        }
        Ok(self.input.to_vec())
    }
    fn write_new(&mut self, path: &RelativePath, text: &str) -> Result<(), FilePortError> {
        assert_eq!(path.as_str(), "saida/ativos.json");
        self.writes.push(text.to_owned());
        Ok(())
    }
}

fn run(
    program: &CheckedProgram,
    port: &mut Port<'_>,
    host: &mut Host,
    allowed: &FileGrants,
    ceiling: Option<&FileGrants>,
    limits: RuntimeLimits,
) -> FilePortReport {
    run_program_with_file_port(
        program,
        host,
        limits,
        CapabilitySet::console(),
        FilePortConfig {
            port,
            grants: allowed,
            ceiling,
        },
    )
}

#[test]
fn capable_port_uses_binary_once_and_preserves_native_data() {
    let program = checked(&format!("{READ}{SAVE}"));
    let allowed = grants(true);
    assert_eq!(
        preflight_file_access(&program, CapabilitySet::console(), &allowed, None)
            .unwrap_err()
            .code,
        DiagnosticCode::CapabilityDenied
    );
    preflight_file_access_with_xlsx(&program, CapabilitySet::console(), &allowed, None).unwrap();
    let mut port = Port::new(ONE);
    let mut host = Host::default();
    let report = run(
        &program,
        &mut port,
        &mut host,
        &allowed,
        None,
        RuntimeLimits::default(),
    );
    report.result.unwrap();
    assert_eq!(port.binary_reads, 1);
    assert_eq!(port.writes, [EXPECTED]);
    assert_eq!(host.0, "1\n");
    assert_eq!(report.records.len(), 2);
    assert_eq!(report.records[0].operation, FileOperation::Read);
    assert_eq!(report.records[1].operation, FileOperation::WriteNew);
    assert!(
        report
            .records
            .iter()
            .all(|entry| entry.outcome == Some(FileOutcome::Confirmed))
    );
}

#[test]
fn denied_grants_and_ceiling_admit_no_effect_even_in_skipped_branch() {
    let body = format!("{READ}{SAVE}");
    let script = format!("show 99\nif false:\n    {}", body.replace('\n', "\n    "));
    let program = checked(&script);
    let read_only = grants(false);
    let allowed = grants(true);
    let empty = FileGrants::default();
    for (g, ceiling) in [(&read_only, None), (&allowed, Some(&empty))] {
        assert_eq!(
            preflight_file_access_with_xlsx(&program, CapabilitySet::console(), g, ceiling)
                .unwrap_err()
                .code,
            DiagnosticCode::CapabilityDenied
        );
        let mut port = Port::new(ONE);
        let mut host = Host::default();
        let report = run(
            &program,
            &mut port,
            &mut host,
            g,
            ceiling,
            RuntimeLimits::default(),
        );
        assert_eq!(
            report.result.unwrap_err().code,
            DiagnosticCode::CapabilityDenied
        );
        assert!(report.records.is_empty() && host.0.is_empty() && port.writes.is_empty());
        assert_eq!(port.binary_reads, 0);
    }
}

#[test]
fn capability_is_opt_in_and_checked_before_any_console_or_file_effect() {
    let program = checked(&format!("show 99\n{READ}{SAVE}"));
    let mut port = Port::new(ONE);
    port.support = false;
    let mut host = Host::default();
    let report = run(
        &program,
        &mut port,
        &mut host,
        &grants(true),
        None,
        RuntimeLimits::default(),
    );
    assert_eq!(
        report.result.unwrap_err().code,
        DiagnosticCode::CapabilityDenied
    );
    assert!(report.records.is_empty() && host.0.is_empty() && port.writes.is_empty());
    assert_eq!(port.binary_reads, 0);
}

#[test]
fn corrupt_workbook_and_formula_in_other_sheet_stop_after_confirmed_read() {
    for (bytes, reason) in [(BAD, "InvalidZip"), (FORMULA, "Formula")] {
        let mut port = Port::new(bytes);
        let mut host = Host::default();
        let report = run(
            &checked(&format!("{READ}{SAVE}")),
            &mut port,
            &mut host,
            &grants(true),
            None,
            RuntimeLimits::default(),
        );
        let error = report.result.unwrap_err();
        assert_eq!(error.code, DiagnosticCode::FileOperationFailed);
        assert!(error.message.contains(reason));
        assert_eq!(port.binary_reads, 1);
        assert_eq!(report.records.len(), 1);
        assert_eq!(report.records[0].outcome, Some(FileOutcome::Confirmed));
        assert!(port.writes.is_empty() && host.0.is_empty());
    }
}

#[test]
fn adapter_failures_never_reach_decoder_or_write() {
    for (failure, code, outcome) in [
        (
            FilePortError::Denied,
            DiagnosticCode::CapabilityDenied,
            FileOutcome::Denied,
        ),
        (
            FilePortError::Limit,
            DiagnosticCode::RuntimeLimit,
            FileOutcome::FailedKnown,
        ),
        (
            FilePortError::FailedKnown,
            DiagnosticCode::FileOperationFailed,
            FileOutcome::FailedKnown,
        ),
        (
            FilePortError::Unknown,
            DiagnosticCode::FileOutcomeUnknown,
            FileOutcome::Unknown,
        ),
    ] {
        let mut port = Port::new(ONE);
        port.result_error = Some(failure);
        let mut host = Host::default();
        let report = run(
            &checked(&format!("{READ}{SAVE}")),
            &mut port,
            &mut host,
            &grants(true),
            None,
            RuntimeLimits::default(),
        );
        assert_eq!(report.result.unwrap_err().code, code);
        assert_eq!(report.records.len(), 1);
        assert_eq!(report.records[0].outcome, Some(outcome));
        assert!(port.writes.is_empty() && host.0.is_empty());
    }
}

#[test]
fn enforces_returned_binary_size_and_runtime_read_limit() {
    for (overreport, code, outcome) in [
        (
            false,
            DiagnosticCode::RuntimeLimit,
            FileOutcome::FailedKnown,
        ),
        (
            true,
            DiagnosticCode::FileOutcomeUnknown,
            FileOutcome::Unknown,
        ),
    ] {
        let mut port = Port::new(ONE);
        port.overreport = overreport;
        let mut host = Host::default();
        let report = run(
            &checked(&format!("{READ}{SAVE}")),
            &mut port,
            &mut host,
            &grants(true),
            None,
            RuntimeLimits {
                max_text_bytes: ONE.len() - 1,
                ..RuntimeLimits::default()
            },
        );
        assert_eq!(report.result.unwrap_err().code, code);
        assert_eq!(report.records.len(), 1);
        assert_eq!(report.records[0].outcome, Some(outcome));
        assert_eq!(port.binary_reads, 1);
        assert!(host.0.is_empty() && port.writes.is_empty());
    }
}

#[test]
fn xlsx_cannot_be_saved_or_dispatched_to_a_text_format() {
    for script in [
        READ.replace(".xlsx", ".csv"),
        READ.replace(" sheet: \"Clientes\"", ""),
        format!("{READ}save clientes to: \"saida/new.xlsx\""),
    ] {
        let program = checked(&format!("show 99\n{script}"));
        let mut port = Port::new(ONE);
        let mut host = Host::default();
        let report = run(
            &program,
            &mut port,
            &mut host,
            &grants(true),
            None,
            RuntimeLimits::default(),
        );
        assert_eq!(
            report.result.unwrap_err().code,
            DiagnosticCode::CapabilityDenied
        );
        assert!(report.records.is_empty() && host.0.is_empty() && port.writes.is_empty());
        assert_eq!(port.binary_reads, 0);
    }
}
