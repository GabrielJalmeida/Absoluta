//! Experimental trusted-embedding port (not a production filesystem).
//! The Core does no OS I/O. The adapter must enforce containment, physical
//! resource budgets and durable begin/finish independently of this model.
use crate::checker::CheckedProgram;
use crate::diag::{Diagnostic, DiagnosticCode};
use crate::file_budget::{FileReadBudget, FileReadLimits};
use crate::file_journal::{FileEvent, FileJournal, FileOutcome, FileRecord, JournalError};
use crate::file_scope::{FileGrants, FileOperation, RelativePath};
use crate::host::{CapabilitySet, FileAccess};
use crate::source::Span;

pub use crate::interpreter::{run_program_with_file_port, run_program_with_live_ai};

/// Pure preflight for the trusted host before reserving a durable run.
/// Legacy text-only preflight. Use preflight_file_access_with_xlsx for a
/// trusted adapter which explicitly implements XLSX binary reads.
/// No adapter/OS access; execution still independently recomputes its
/// private call-site proof. Success is not physical containment evidence.
pub fn preflight_file_access(
    program: &CheckedProgram,
    capabilities: CapabilitySet,
    grants: &FileGrants,
    ceiling: Option<&FileGrants>,
) -> Result<(), Diagnostic> {
    program.require_file_port_execution()?;
    crate::file_sim::preflight_file_targets(program, capabilities, grants, ceiling, false)
        .map(|_| ())
}

/// Pure preflight for a host that supplies XLSX support. Still requires all
/// concrete grants and policy ceilings. The evaluator independently checks
/// the actual port's supports_xlsx() before any effect.
pub fn preflight_file_access_with_xlsx(
    program: &CheckedProgram,
    capabilities: CapabilitySet,
    grants: &FileGrants,
    ceiling: Option<&FileGrants>,
) -> Result<(), Diagnostic> {
    program.require_file_port_execution()?;
    crate::file_sim::preflight_file_targets(program, capabilities, grants, ceiling, true)
        .map(|_| ())
}

/// Explicit live session is necessary even for pure preflight; the ordinary
/// file preflight continues to reject AI regardless of console or file grants.
pub fn preflight_file_access_with_live_ai(
    program: &CheckedProgram,
    capabilities: CapabilitySet,
    grants: &FileGrants,
    ceiling: Option<&FileGrants>,
    _ai: &crate::ai::runtime::LiveSession,
) -> Result<(), Diagnostic> {
    program.require_live_file_execution()?;
    crate::file_sim::preflight_file_targets_inner(
        program,
        capabilities,
        grants,
        ceiling,
        true,
        true,
    )
    .map(|_| ())
}

const MAX_WRITE_BYTES: usize = 1024 * 1024;
const MAX_TOTAL_WRITE_BYTES: usize = 8 * 1024 * 1024;
const MAX_WRITE_ATTEMPTS: usize = 64;

/// No host paths, OS messages or payloads are accepted as errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilePortError {
    Denied,
    FailedKnown,
    Limit,
    Unknown,
}

/// Trusted host implementation, not an authority supplied by the script.
/// Read must return a complete UTF-8 payload bounded by max_bytes.
/// WriteNew must not replace a destination or create parent directories.
/// Uncertain publication, cleanup or journal persistence returns Unknown;
/// no fallback, replay or automatic retry. The port is not an OS sandbox.
pub trait ExperimentalFilePort {
    fn read_text(&mut self, path: &RelativePath, max_bytes: usize)
    -> Result<String, FilePortError>;
    // Existing text-only implementations remain source compatible and fail
    // closed at preflight, even for XLSX sites in unselected branches.
    fn supports_xlsx(&self) -> bool {
        false
    }

    /// Trusted host must return the complete bounded raw workbook snapshot,
    /// not decoded text, partial bytes, a path, or another file.
    fn read_xlsx(
        &mut self,
        _path: &RelativePath,
        _max_bytes: usize,
    ) -> Result<Vec<u8>, FilePortError> {
        Err(FilePortError::Denied)
    }

    fn write_new(&mut self, path: &RelativePath, text: &str) -> Result<(), FilePortError>;
}

pub struct FilePortConfig<'a> {
    pub port: &'a mut dyn ExperimentalFilePort,
    pub grants: &'a FileGrants,
    pub ceiling: Option<&'a FileGrants>,
}

#[derive(Debug)]
pub struct FilePortReport {
    pub result: Result<(), Diagnostic>,
    /// In-memory admission/outcome records, not a durable audit log.
    pub records: Vec<FileRecord>,
}

pub(crate) struct FilePortSession<'a> {
    config: FilePortConfig<'a>,
    read_budget: FileReadBudget,
    remaining_write_bytes: usize,
    remaining_write_attempts: usize,
    journal: FileJournal,
}

fn failure(error: FilePortError, span: Span) -> Diagnostic {
    let (code, message) = match error {
        FilePortError::Denied => (
            DiagnosticCode::CapabilityDenied,
            "file target is not authorized",
        ),
        FilePortError::FailedKnown => {
            (DiagnosticCode::FileOperationFailed, "file operation failed")
        }
        FilePortError::Limit => (DiagnosticCode::RuntimeLimit, "file budget exceeded"),
        FilePortError::Unknown => (
            DiagnosticCode::FileOutcomeUnknown,
            "file operation outcome is unknown; do not retry automatically",
        ),
    };
    Diagnostic::error(code, message, Some(span))
}

fn journal_failure(error: JournalError, span: Span) -> Diagnostic {
    failure(
        match error {
            JournalError::Limit => FilePortError::Limit,
            _ => FilePortError::Unknown,
        },
        span,
    )
}

impl<'a> FilePortSession<'a> {
    pub(crate) fn new(config: FilePortConfig<'a>) -> Self {
        Self {
            config,
            read_budget: FileReadBudget::new(FileReadLimits::default()),
            remaining_write_bytes: MAX_TOTAL_WRITE_BYTES,
            remaining_write_attempts: MAX_WRITE_ATTEMPTS,
            journal: FileJournal::default(),
        }
    }

    pub(crate) fn records(&self) -> &[FileRecord] {
        self.journal.records()
    }

    fn record<T>(
        &mut self,
        operation: FileOperation,
        span: Span,
        perform: impl FnOnce(&mut Self) -> Result<T, FilePortError>,
    ) -> Result<T, Diagnostic> {
        let event = self
            .journal
            .begin(operation)
            .map_err(|e| journal_failure(e, span))?;
        let FileEvent::Begin { id, .. } = event else {
            return Err(failure(FilePortError::Unknown, span));
        };
        let result = perform(self);
        let outcome = match &result {
            Ok(_) => FileOutcome::Confirmed,
            Err(FilePortError::Denied) => FileOutcome::Denied,
            Err(FilePortError::Unknown) => FileOutcome::Unknown,
            Err(FilePortError::FailedKnown | FilePortError::Limit) => FileOutcome::FailedKnown,
        };
        self.journal
            .finish(id, outcome)
            .map_err(|e| journal_failure(e, span))?;
        result.map_err(|e| failure(e, span))
    }

    fn target(
        &self,
        operation: FileOperation,
        raw: &str,
        span: Span,
    ) -> Result<RelativePath, Diagnostic> {
        crate::file_sim::authorize(
            self.config.grants,
            self.config.ceiling,
            operation,
            raw,
            span,
        )
    }
    // Both payload variants share one Core budget, one journal and the same
    // concrete authorization. The adapter accounts separately for actual IO.
    fn read_payload<T: AsRef<[u8]>>(
        &mut self,
        path: &str,
        max_bytes: usize,
        span: Span,
        read: impl FnOnce(
            &mut dyn ExperimentalFilePort,
            &RelativePath,
            usize,
        ) -> Result<T, FilePortError>,
    ) -> Result<T, Diagnostic> {
        let path = self.target(FileOperation::Read, path, span)?;
        self.record(FileOperation::Read, span, |state| {
            let mut attempt = state
                .read_budget
                .begin(max_bytes)
                .map_err(|_| FilePortError::Limit)?;
            let payload = read(state.config.port, &path, attempt.payload_limit())?;
            // The adapter physically accounts for every byte observed,
            // including on failure. The Core separately checks returned data.
            let size = payload.as_ref().len();
            if size > attempt.payload_limit() {
                return Err(FilePortError::Unknown);
            }
            let capacity = attempt.next_capacity(usize::MAX);
            attempt
                .record_read(size, capacity)
                .map_err(|_| FilePortError::Unknown)?;
            if size != 0 {
                let capacity = attempt.next_capacity(1);
                attempt
                    .record_read(0, capacity)
                    .map_err(|_| FilePortError::Unknown)?;
            }
            Ok(payload)
        })
    }
}

impl FileAccess for FilePortSession<'_> {
    fn read(&mut self, path: &str, max_bytes: usize, span: Span) -> Result<String, Diagnostic> {
        self.read_payload(path, max_bytes, span, |port, path, limit| {
            port.read_text(path, limit)
        })
    }

    fn read_xlsx(
        &mut self,
        path: &str,
        max_bytes: usize,
        span: Span,
    ) -> Result<Vec<u8>, Diagnostic> {
        if !path.ends_with(".xlsx") {
            return Err(failure(FilePortError::Denied, span));
        }
        self.read_payload(path, max_bytes, span, |port, path, limit| {
            port.read_xlsx(path, limit)
        })
    }

    fn save(&mut self, path: &str, text: String, span: Span) -> Result<(), Diagnostic> {
        let path = self.target(FileOperation::WriteNew, path, span)?;
        self.record(FileOperation::WriteNew, span, |state| {
            state.remaining_write_attempts = state
                .remaining_write_attempts
                .checked_sub(1)
                .ok_or(FilePortError::Limit)?;
            if text.len() > MAX_WRITE_BYTES {
                return Err(FilePortError::Limit);
            }
            state.remaining_write_bytes = state
                .remaining_write_bytes
                .checked_sub(text.len())
                .ok_or(FilePortError::Limit)?;
            state.config.port.write_new(&path, &text)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        CapabilitySet, FileId, RuntimeHost, RuntimeLimits, SourceFile, check_program,
        lower_program, parse_program, resolve_program,
    };

    #[derive(Default)]
    struct Spy {
        calls: Vec<(FileOperation, String)>,
        output: String,
        read_result: Option<Result<String, FilePortError>>,
        write_error: Option<FilePortError>,
    }

    impl RuntimeHost for Spy {
        fn emit_output(&mut self, text: &str) -> Result<(), String> {
            self.output.push_str(text);
            Ok(())
        }
    }

    impl ExperimentalFilePort for Spy {
        fn read_text(&mut self, path: &RelativePath, _: usize) -> Result<String, FilePortError> {
            self.calls
                .push((FileOperation::Read, path.as_str().to_owned()));
            self.read_result
                .take()
                .unwrap_or_else(|| Ok("payload".into()))
        }

        fn write_new(&mut self, path: &RelativePath, _: &str) -> Result<(), FilePortError> {
            self.calls
                .push((FileOperation::WriteNew, path.as_str().to_owned()));
            self.write_error.map_or(Ok(()), Err)
        }
    }

    fn grants() -> FileGrants {
        let mut grants = FileGrants::default();
        for (operation, root) in [
            (FileOperation::Read, "entrada"),
            (FileOperation::WriteNew, "saida"),
        ] {
            grants
                .grant_directory(operation, RelativePath::parse(root).unwrap())
                .unwrap();
        }
        grants
    }

    fn run(
        script: &str,
        port: &mut Spy,
        host: &mut Spy,
        grants: &FileGrants,
        ceiling: Option<&FileGrants>,
        capabilities: CapabilitySet,
        limits: RuntimeLimits,
    ) -> FilePortReport {
        let source = SourceFile::from_bytes(
            FileId::new(1),
            "test.abs".into(),
            script.as_bytes().to_vec(),
        )
        .unwrap();
        let checked =
            check_program(resolve_program(lower_program(parse_program(&source).unwrap())).unwrap())
                .unwrap();
        run_program_with_file_port(
            &checked,
            host,
            limits,
            capabilities,
            FilePortConfig {
                port,
                grants,
                ceiling,
            },
        )
    }

    #[test]
    fn port_preflight_rejects_independent_grants_and_late_sites() {
        let mut port = Spy::default();
        let mut host = Spy::default();
        let mut only_read = FileGrants::default();
        only_read
            .grant_directory(FileOperation::Read, RelativePath::parse("entrada").unwrap())
            .unwrap();
        let report = run(
            "show 1\nread dados from: \"entrada/a.txt\"\nif false:\n    save dados to: \"saida/a.txt\"",
            &mut port,
            &mut host,
            &only_read,
            None,
            CapabilitySet::console(),
            RuntimeLimits::default(),
        );
        assert_eq!(
            report.result.unwrap_err().code,
            DiagnosticCode::CapabilityDenied
        );
        assert!(report.records.is_empty());
        assert!(port.calls.is_empty());
        assert!(host.output.is_empty());
    }

    #[test]
    fn port_preflight_rejects_imported_paths_and_policy_ceiling() {
        let allowed = grants();
        let empty = FileGrants::default();
        let mut port = Spy::default();
        let mut host = Spy::default();
        for (script, ceiling) in [
            (
                "read caminho from: \"entrada/path.txt\"\nread dados from: caminho",
                None,
            ),
            ("ask caminho\nread dados from: caminho", None),
            ("read dados from: \"entrada/a.txt\"", Some(&empty)),
        ] {
            let report = run(
                script,
                &mut port,
                &mut host,
                &allowed,
                ceiling,
                CapabilitySet::console(),
                RuntimeLimits::default(),
            );
            assert_eq!(
                report.result.unwrap_err().code,
                DiagnosticCode::CapabilityDenied
            );
            assert!(report.records.is_empty());
        }
        assert!(port.calls.is_empty());
        assert!(host.output.is_empty());
    }

    #[test]
    fn port_preflight_checks_console_before_any_file_call() {
        let mut port = Spy::default();
        let mut host = Spy::default();
        let report = run(
            "read dados from: \"entrada/a.txt\"\nshow dados",
            &mut port,
            &mut host,
            &grants(),
            None,
            CapabilitySet::none(),
            RuntimeLimits::default(),
        );
        assert_eq!(
            report.result.unwrap_err().code,
            DiagnosticCode::CapabilityDenied
        );
        assert!(report.records.is_empty());
        assert!(port.calls.is_empty());
    }

    #[test]
    fn port_normalizes_target_and_records_success() {
        let mut port = Spy::default();
        let mut host = Spy::default();
        let report = run(
            r#"read dados from: "entrada\\a.txt"
save dados to: "saida/a.txt"
show dados"#,
            &mut port,
            &mut host,
            &grants(),
            None,
            CapabilitySet::console(),
            RuntimeLimits::default(),
        );
        assert!(report.result.is_ok(), "{:?}", report.result);
        assert_eq!(
            port.calls,
            [
                (FileOperation::Read, "entrada/a.txt".to_owned()),
                (FileOperation::WriteNew, "saida/a.txt".to_owned()),
            ]
        );
        assert_eq!(host.output, "payload\n");
        assert_eq!(report.records.len(), 2);
        assert!(
            report
                .records
                .iter()
                .all(|record| record.outcome == Some(FileOutcome::Confirmed))
        );
    }

    #[test]
    fn port_stops_on_typed_errors_without_retry_or_later_output() {
        for (error, code, outcome) in [
            (
                FilePortError::Denied,
                DiagnosticCode::CapabilityDenied,
                FileOutcome::Denied,
            ),
            (
                FilePortError::FailedKnown,
                DiagnosticCode::FileOperationFailed,
                FileOutcome::FailedKnown,
            ),
            (
                FilePortError::Limit,
                DiagnosticCode::RuntimeLimit,
                FileOutcome::FailedKnown,
            ),
            (
                FilePortError::Unknown,
                DiagnosticCode::FileOutcomeUnknown,
                FileOutcome::Unknown,
            ),
        ] {
            let mut port = Spy {
                write_error: Some(error),
                ..Spy::default()
            };
            let mut host = Spy::default();
            let report = run(
                "save \"x\" to: \"saida/a.txt\"\nread dados from: \"entrada/a.txt\"\nshow dados",
                &mut port,
                &mut host,
                &grants(),
                None,
                CapabilitySet::console(),
                RuntimeLimits::default(),
            );
            let diagnostic = report.result.unwrap_err();
            assert_eq!(diagnostic.code, code);
            assert!(!diagnostic.message.contains("saida"));
            assert_eq!(port.calls.len(), 1);
            assert!(host.output.is_empty());
            assert_eq!(report.records.len(), 1);
            assert_eq!(report.records[0].outcome, Some(outcome));
        }
    }

    #[test]
    fn port_rejects_adapter_oversize_result_before_payload_becomes_visible() {
        let mut port = Spy {
            read_result: Some(Ok("x".repeat(100))),
            ..Spy::default()
        };
        let mut host = Spy::default();
        let limits = RuntimeLimits {
            max_text_bytes: 32,
            ..RuntimeLimits::default()
        };
        let report = run(
            "read dados from: \"entrada/a.txt\"\nshow dados",
            &mut port,
            &mut host,
            &grants(),
            None,
            CapabilitySet::console(),
            limits,
        );
        assert_eq!(
            report.result.unwrap_err().code,
            DiagnosticCode::FileOutcomeUnknown
        );
        assert_eq!(port.calls.len(), 1);
        assert!(host.output.is_empty());
        assert_eq!(report.records[0].outcome, Some(FileOutcome::Unknown));
    }

    #[test]
    fn port_limits_attempts_independently_of_adapter() {
        let mut port = Spy::default();
        let mut host = Spy::default();
        let script = "save \"x\" to: \"saida/a.txt\"\n".repeat(65);
        let report = run(
            &script,
            &mut port,
            &mut host,
            &grants(),
            None,
            CapabilitySet::console(),
            RuntimeLimits::default(),
        );
        assert_eq!(
            report.result.unwrap_err().code,
            DiagnosticCode::RuntimeLimit
        );
        assert_eq!(port.calls.len(), 64);
        assert_eq!(report.records.len(), 65);
        assert_eq!(report.records[64].outcome, Some(FileOutcome::FailedKnown));
    }
}
