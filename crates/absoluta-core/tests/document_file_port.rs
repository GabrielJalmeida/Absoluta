//! Trusted experimental port tests. Physical containment is tested in CLI.
#![cfg(feature = "experimental-files")]

use absoluta_core::file_journal::FileOutcome;
use absoluta_core::file_port::{
    ExperimentalFilePort, FilePortConfig, FilePortError, FilePortReport, preflight_file_access,
    preflight_file_access_with_xlsx, run_program_with_file_port,
};
use absoluta_core::file_scope::{FileGrants, FileOperation, RelativePath};
use absoluta_core::{
    CapabilitySet, CheckedProgram, DiagnosticCode, FileId, ResolvedProgram, RuntimeHost,
    RuntimeLimits, SourceFile, check_program_for_file_execution, check_program_for_simulation,
    lower_program, parse_program, resolve_program, run_program,
};

const ONE: &[u8] =
    include_bytes!("../../../tooling/xlsx-poc/tests/fixtures/physical/writer_1.xlsx");
const BAD: &[u8] = include_bytes!("../../../tooling/xlsx-poc/tests/fixtures/physical/suffix.xlsx");
const FORMULA: &[u8] =
    include_bytes!("../../../tooling/xlsx-poc/tests/fixtures/formula_other_sheet.xlsx");
const CSV: &str = "id,nome\n0001,João\n";
const JSON: &str = r#"[{"id":"0001","nome":"João"}]"#;
const INSPECT_CSV: &str = "inspect doc from: \"entrada/doc.csv\"\n";
const INSPECT_JSON: &str = "inspect doc from: \"entrada/doc.json\"\n";
const INSPECT_XLSX: &str = "inspect doc from: \"entrada/doc.xlsx\"\n";
const INSPECT_SHEET: &str = "inspect doc from: \"entrada/doc.xlsx\" sheet: \"Clientes\"\n";

fn resolved(text: &str) -> ResolvedProgram {
    let source = SourceFile::from_bytes(
        FileId::new(1),
        "inspect.abs".into(),
        text.as_bytes().to_vec(),
    )
    .unwrap();
    resolve_program(lower_program(parse_program(&source).unwrap())).unwrap()
}

fn checked(text: &str) -> CheckedProgram {
    check_program_for_file_execution(resolved(text)).unwrap()
}

fn grants() -> FileGrants {
    let mut grants = FileGrants::default();
    grants
        .grant_directory(FileOperation::Read, RelativePath::parse("entrada").unwrap())
        .unwrap();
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
    csv: &'a str,
    json: &'a str,
    xlsx: &'a [u8],
    binary: bool,
    overreport: bool,
    error: Option<FilePortError>,
    reads: Vec<String>,
    writes: usize,
}

impl Default for Port<'_> {
    fn default() -> Self {
        Self {
            csv: CSV,
            json: JSON,
            xlsx: ONE,
            binary: true,
            overreport: false,
            error: None,
            reads: Vec::new(),
            writes: 0,
        }
    }
}

impl ExperimentalFilePort for Port<'_> {
    fn read_text(&mut self, path: &RelativePath, limit: usize) -> Result<String, FilePortError> {
        self.reads.push(path.as_str().to_owned());
        if let Some(error) = self.error {
            return Err(error);
        }
        let text = match path.as_str() {
            "entrada/doc.csv" => self.csv,
            "entrada/doc.json" => self.json,
            _ => panic!("unexpected text read"),
        };
        if !self.overreport && text.len() > limit {
            return Err(FilePortError::Limit);
        }
        Ok(text.to_owned())
    }

    fn supports_xlsx(&self) -> bool {
        self.binary
    }

    fn read_xlsx(&mut self, path: &RelativePath, limit: usize) -> Result<Vec<u8>, FilePortError> {
        assert!(self.binary);
        assert_eq!(path.as_str(), "entrada/doc.xlsx");
        self.reads.push(path.as_str().to_owned());
        if let Some(error) = self.error {
            return Err(error);
        }
        if !self.overreport && self.xlsx.len() > limit {
            return Err(FilePortError::Limit);
        }
        Ok(self.xlsx.to_vec())
    }

    fn write_new(&mut self, _: &RelativePath, _: &str) -> Result<(), FilePortError> {
        self.writes += 1;
        panic!("inspection must never write")
    }
}

fn run(
    program: &CheckedProgram,
    port: &mut Port<'_>,
    host: &mut Host,
    allowed: &FileGrants,
    ceiling: Option<&FileGrants>,
    capabilities: CapabilitySet,
    limits: RuntimeLimits,
) -> FilePortReport {
    run_program_with_file_port(
        program,
        host,
        limits,
        capabilities,
        FilePortConfig {
            port,
            grants: allowed,
            ceiling,
        },
    )
}

fn run_read_only(program: &CheckedProgram, port: &mut Port<'_>, host: &mut Host) -> FilePortReport {
    run(
        program,
        port,
        host,
        &grants(),
        None,
        CapabilitySet::console(),
        RuntimeLimits::default(),
    )
}

fn assert_reads(report: &FilePortReport, count: usize, outcome: FileOutcome) {
    assert_eq!(report.records.len(), count);
    assert!(
        report.records.iter().all(
            |record| record.operation == FileOperation::Read && record.outcome == Some(outcome)
        )
    );
}

#[test]
fn legacy_text_only_port_inspects_csv_and_json_without_binary_support() {
    let program = checked(&format!(
        "{INSPECT_CSV}show doc columns\nshow doc\n{INSPECT_JSON}show doc"
    ));
    preflight_file_access(&program, CapabilitySet::console(), &grants(), None).unwrap();
    let mut port = Port {
        binary: false,
        ..Port::default()
    };
    let mut host = Host::default();
    let report = run_read_only(&program, &mut port, &mut host);
    assert_reads(&report, 2, FileOutcome::Confirmed);
    report.result.unwrap();
    assert_eq!(port.reads, ["entrada/doc.csv", "entrada/doc.json"]);
    assert_eq!(port.writes, 0);
    let preview = "\"id\"\t\"nome\"\n\"0001\"\t\"João\"\nRows: 1 (showing 1)\n";
    assert_eq!(host.0, format!("[\"id\", \"nome\"]\n{preview}{preview}"));
}

#[test]
fn binary_port_lists_workbook_and_selected_sheet_with_read_grant_only() {
    let program = checked(&format!(
        "{INSPECT_XLSX}show doc sheets\n{INSPECT_SHEET}show doc columns\nshow doc"
    ));
    assert_eq!(
        preflight_file_access(&program, CapabilitySet::console(), &grants(), None)
            .unwrap_err()
            .code,
        DiagnosticCode::CapabilityDenied
    );
    preflight_file_access_with_xlsx(&program, CapabilitySet::console(), &grants(), None).unwrap();
    let mut port = Port::default();
    let mut host = Host::default();
    let report = run_read_only(&program, &mut port, &mut host);
    assert_reads(&report, 2, FileOutcome::Confirmed);
    report.result.unwrap();
    assert_eq!(port.reads, ["entrada/doc.xlsx", "entrada/doc.xlsx"]);
    assert_eq!(port.writes, 0);
    assert_eq!(
        host.0,
        "[\"Clientes\", \"Outra\"]\n[\"id\", \"nome\", \"idade\", \"ativo\"]\n\"id\"\t\"nome\"\t\"idade\"\t\"ativo\"\n\"00001\"\t\"João & Ana\"\t21\ttrue\nRows: 1 (showing 1)\n"
    );
}

#[test]
fn any_possible_xlsx_candidate_requires_binary_support_before_effects() {
    let script = "path = \"entrada/doc.csv\"\nif false:\n    path = \"entrada/doc.xlsx\"\nshow 99\ninspect doc from: path\nshow doc";
    let program = checked(script);
    assert_eq!(
        preflight_file_access(&program, CapabilitySet::console(), &grants(), None)
            .unwrap_err()
            .code,
        DiagnosticCode::CapabilityDenied
    );
    preflight_file_access_with_xlsx(&program, CapabilitySet::console(), &grants(), None).unwrap();
    let mut port = Port {
        binary: false,
        ..Port::default()
    };
    let mut host = Host::default();
    let report = run_read_only(&program, &mut port, &mut host);
    assert!(report.records.is_empty() && host.0.is_empty() && port.reads.is_empty());
    assert_eq!(
        report.result.unwrap_err().code,
        DiagnosticCode::CapabilityDenied
    );
}

#[test]
fn missing_read_console_or_policy_authority_denies_before_any_effect() {
    let script = "show 99\nif false:\n    inspect doc from: \"entrada/doc.csv\"\n    show doc";
    let program = checked(script);
    let allowed = grants();
    let empty = FileGrants::default();
    for (g, ceiling, capabilities) in [
        (&empty, None, CapabilitySet::console()),
        (&allowed, Some(&empty), CapabilitySet::console()),
        (&allowed, None, CapabilitySet::none()),
    ] {
        assert_eq!(
            preflight_file_access_with_xlsx(&program, capabilities, g, ceiling)
                .unwrap_err()
                .code,
            DiagnosticCode::CapabilityDenied
        );
        let mut port = Port::default();
        let mut host = Host::default();
        let report = run(
            &program,
            &mut port,
            &mut host,
            g,
            ceiling,
            capabilities,
            RuntimeLimits::default(),
        );
        assert_eq!(
            report.result.unwrap_err().code,
            DiagnosticCode::CapabilityDenied
        );
        assert!(host.0.is_empty() && port.reads.is_empty() && report.records.is_empty());
    }
}

#[test]
fn simulated_checked_program_cannot_be_used_for_real_io_or_console_only() {
    let script = format!("{INSPECT_CSV}show doc");
    let program = check_program_for_simulation(resolved(&script)).unwrap();
    let mut port = Port::default();
    let mut host = Host::default();
    let report = run_read_only(&program, &mut port, &mut host);
    assert_eq!(
        report.result.unwrap_err().code,
        DiagnosticCode::UnsupportedFeature
    );
    assert!(report.records.is_empty() && port.reads.is_empty() && host.0.is_empty());
    assert_eq!(
        run_program(&checked(&script), &mut host, RuntimeLimits::default())
            .unwrap_err()
            .code,
        DiagnosticCode::UnsupportedFeature
    );
    assert!(host.0.is_empty());
}

#[test]
fn malformed_documents_never_disclose_partial_preview_after_confirmed_read() {
    let malformed_csv = format!("id,nome\n{}0002\n", "0001,João\n".repeat(12));
    let malformed_json = format!("[{}{{\"id\":1,\"id\":2}}]", "{\"id\":1},".repeat(12));
    for (script, mut port) in [
        (
            INSPECT_CSV,
            Port {
                csv: &malformed_csv,
                ..Port::default()
            },
        ),
        (
            INSPECT_JSON,
            Port {
                json: &malformed_json,
                ..Port::default()
            },
        ),
        (
            INSPECT_XLSX,
            Port {
                xlsx: BAD,
                ..Port::default()
            },
        ),
        (
            INSPECT_XLSX,
            Port {
                xlsx: FORMULA,
                ..Port::default()
            },
        ),
    ] {
        let mut host = Host::default();
        let report = run_read_only(&checked(&format!("{script}show doc")), &mut port, &mut host);
        assert_reads(&report, 1, FileOutcome::Confirmed);
        let error = report.result.unwrap_err();
        assert_eq!(error.code, DiagnosticCode::FileOperationFailed, "{error:?}");
        assert!(host.0.is_empty() && port.writes == 0);
    }
}

#[test]
fn port_errors_are_not_retried_and_never_emit_document_payload() {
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
        for script in [INSPECT_CSV, INSPECT_XLSX] {
            let mut port = Port {
                error: Some(failure),
                ..Port::default()
            };
            let mut host = Host::default();
            let report =
                run_read_only(&checked(&format!("{script}show doc")), &mut port, &mut host);
            assert_reads(&report, 1, outcome);
            assert_eq!(report.result.unwrap_err().code, code);
            assert_eq!(port.reads.len(), 1);
            assert!(host.0.is_empty() && port.writes == 0);
        }
    }
}

#[test]
fn binary_snapshot_size_and_output_limits_apply_without_partial_output() {
    let program = checked(&format!("{INSPECT_XLSX}show doc"));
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
        let mut port = Port {
            overreport,
            ..Port::default()
        };
        let mut host = Host::default();
        let report = run(
            &program,
            &mut port,
            &mut host,
            &grants(),
            None,
            CapabilitySet::console(),
            RuntimeLimits {
                max_text_bytes: ONE.len() - 1,
                ..RuntimeLimits::default()
            },
        );
        assert_reads(&report, 1, outcome);
        assert_eq!(report.result.unwrap_err().code, code);
        assert!(host.0.is_empty() && port.reads.len() == 1);
    }
    let mut port = Port::default();
    let mut host = Host::default();
    let report = run(
        &program,
        &mut port,
        &mut host,
        &grants(),
        None,
        CapabilitySet::console(),
        RuntimeLimits {
            max_output_bytes: 5,
            ..RuntimeLimits::default()
        },
    );
    assert_reads(&report, 1, FileOutcome::Confirmed);
    assert_eq!(
        report.result.unwrap_err().code,
        DiagnosticCode::RuntimeLimit
    );
    assert!(host.0.is_empty());
}
