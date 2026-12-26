//! Explicit experimental file execution in an operator-controlled local
//! anchor. No implicit setup, no ambient paths from scripts, no fallback.
use std::path::Path;
use std::process::ExitCode;

use absoluta_cli::file_adapter::{ControlledProject, ExecutionConfig};
use absoluta_core::file_scope::FileGrants;
use absoluta_core::{Diagnostic, SourceFile};

use crate::files_admin::{adapter_diagnostic, open_anchor, select_source};
use crate::policy::{self, Authority};
use crate::{DiagnosticFormat, StdoutHost, SyntaxMode, report_analysis, report_error};

pub(crate) fn execute(
    path: &Path,
    format: DiagnosticFormat,
    policy_path: Option<&Path>,
    grants: &FileGrants,
) -> ExitCode {
    let selected = match select_source(path.as_os_str()) {
        Ok(selected) => selected,
        Err(error) => return report_error(error),
    };
    let path = Path::new(selected.as_str());
    let base = Authority::console();

    // Operator-selected policy is a ceiling on explicit CLI grants and
    // compatibility console grants. None is not an extra grant source.
    // No discovery by conventional filename or policy supplied by a script.
    let (authority, ceiling) = match policy_path {
        None => (base, None),
        Some(policy_path) => match policy::load_for_files(policy_path) {
            Ok((policy, files)) => (policy.restrict(base), Some(files)),
            Err(error) => return failure(path, format, None, error),
        },
    };

    let anchor = match open_anchor() {
        Ok(anchor) => anchor,
        Err(error) => return failure(path, format, None, adapter_diagnostic(error)),
    };
    let project = match ControlledProject::open_at(&anchor, selected.as_str()) {
        Ok(project) => project,
        Err(error) => return failure(path, format, None, adapter_diagnostic(error)),
    };
    // Diagnostics refer to the exact snapshot used by the checker, never
    // to a second ambient read of the source selection.
    let source = match project.diagnostic_source() {
        Ok(source) => source,
        Err(error) => return failure(path, format, None, error),
    };

    let mut host = StdoutHost;
    let result = project.run(
        ExecutionConfig {
            grants,
            ceiling: ceiling.as_ref(),
            capabilities: authority.capabilities,
            limits: authority.limits,
        },
        &mut host,
    );
    match result {
        Ok(report) => match report.result {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => failure(path, format, Some(&source), error),
        },
        Err(error) => failure(path, format, Some(&source), adapter_diagnostic(error)),
    }
}

fn failure(
    path: &Path,
    format: DiagnosticFormat,
    source: Option<&SourceFile>,
    error: Diagnostic,
) -> ExitCode {
    report_analysis(
        path,
        source,
        vec![error],
        false,
        format,
        SyntaxMode::Run,
        &[],
    )
}
