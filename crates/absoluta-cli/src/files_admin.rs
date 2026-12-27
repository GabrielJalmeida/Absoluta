//! Explicit, experimental operator-only maintenance. No script execution.
//! The operator selects a controlled local anchor by choosing the current
//! working directory. No ambient path comes from a script.
use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::process::ExitCode;

use absoluta_cli::file_adapter::{AdapterError, ControlledProject};
use absoluta_core::file_reconcile::{
    HistoryStatus, MAX_ARCHIVE_BATCHES, MAX_RETAINED_RUNS, ReconciledRun,
};
use absoluta_core::file_run::{RunEnd, RunRecoveryState};
use absoluta_core::file_scope::RelativePath;
use absoluta_core::{Diagnostic, DiagnosticCode};
use cap_std::{ambient_authority, fs::Dir};

use crate::{report_error, usage_error};

enum Action {
    Init,
    Status,
    Archive,
}

pub(crate) fn command(mut args: impl Iterator<Item = OsString>) -> ExitCode {
    let action = match args.next().as_deref().and_then(|value| value.to_str()) {
        Some("init") => Action::Init,
        Some("status") => Action::Status,
        Some("archive") => Action::Archive,
        _ => return usage_error("expected files init, status or archive FILE.abs"),
    };
    let Some(selected) = args.next() else {
        return usage_error("missing source file");
    };
    if args.next().is_some() {
        return usage_error("unexpected argument");
    }
    let selected = match select_source(&selected) {
        Ok(path) => path,
        Err(error) => return report_error(error),
    };
    let anchor = match open_anchor() {
        Ok(anchor) => anchor,
        Err(error) => return fail(error),
    };
    let selected = selected.as_str();

    if matches!(action, Action::Init) {
        if let Err(error) = ControlledProject::initialize_at(&anchor, selected) {
            return fail(error);
        }
        // Verify the new binding and empty journal before claiming success.
        // Do not attempt cleanup if verification fails after creation.
        match inspect(&anchor, selected) {
            Ok((runs, HistoryStatus::Available, 0)) if runs.is_empty() => {
                println!("Filesystem journal initialized (experimental).");
                println!("No script executed. No file permissions granted.");
                ExitCode::SUCCESS
            }
            _ => fail(AdapterError::Unknown),
        }
    } else if matches!(action, Action::Archive) {
        let project = match ControlledProject::open_at(&anchor, selected) {
            Ok(project) => project,
            Err(error) => return fail(error),
        };
        match project.archive_full_history() {
            Ok(Some(batch)) => {
                println!("Filesystem journal batch #{batch} archived (experimental).");
                println!(
                    "Original records preserved. No script executed. No file permissions granted."
                );
                ExitCode::SUCCESS
            }
            Ok(None) => usage_error("archive requires a full batch of sealed runs"),
            Err(error) => fail(error),
        }
    } else {
        match inspect(&anchor, selected) {
            Ok((runs, history, archived_batches)) => {
                print_status(&runs, history, archived_batches);
                ExitCode::SUCCESS
            }
            Err(error) => fail(error),
        }
    }
}

fn invalid_selection(message: &str) -> Diagnostic {
    Diagnostic::error(DiagnosticCode::InvalidArgument, message, None)
}

pub(crate) fn select_source(selected: &OsStr) -> Result<RelativePath, Diagnostic> {
    let selected = selected
        .to_str()
        .ok_or_else(|| invalid_selection("expected a UTF-8 relative source path"))?;
    let selected = RelativePath::parse(selected)
        .map_err(|_| invalid_selection("expected a safe relative source path"))?;
    let Some((_, leaf)) = selected.as_str().rsplit_once('/') else {
        return Err(invalid_selection(
            "source must be inside a dedicated directory under the current directory",
        ));
    };
    if selected.as_str().starts_with('-') || Path::new(leaf).extension() != Some(OsStr::new("abs"))
    {
        return Err(invalid_selection("expected a relative .abs source file"));
    }
    Ok(selected)
}

pub(crate) fn open_anchor() -> Result<Dir, AdapterError> {
    // The operator chooses this controlled local current directory.
    // No ambient source path is reconstructed or inferred from script data.
    Dir::open_ambient_dir(".", ambient_authority()).map_err(|_| AdapterError::Unavailable)
}

fn inspect(
    anchor: &Dir,
    selected: &str,
) -> Result<(Vec<ReconciledRun>, HistoryStatus, usize), AdapterError> {
    ControlledProject::open_at(anchor, selected)?.review_history()
}

fn print_status(runs: &[ReconciledRun], status: HistoryStatus, archived_batches: usize) {
    println!("Filesystem journal (experimental, read-only)");
    let state = match status {
        HistoryStatus::Available => "available",
        HistoryStatus::NeedsReview => "needs-review",
        HistoryStatus::Full => "full",
    };
    println!("History: {state}");
    let archived = archived_batches * MAX_RETAINED_RUNS;
    println!("Runs: {}/{}", runs.len() - archived, MAX_RETAINED_RUNS);
    println!("Archived batches: {archived_batches}/{MAX_ARCHIVE_BATCHES}");
    println!("Archived runs: {archived}");
    for (index, entry) in runs.iter().enumerate() {
        let run = entry.run();
        let state = match run.state() {
            RunRecoveryState::Sealed(RunEnd::Completed) => "sealed-completed",
            RunRecoveryState::Sealed(RunEnd::Stopped) => "sealed-stopped",
            RunRecoveryState::Interrupted => "interrupted",
            RunRecoveryState::Uncertain => "uncertain",
        };
        let location = if index < archived { " (archived)" } else { "" };
        println!("  Run #{}: {state}{location}", run.id().get());
        for record in run.records() {
            let operation = crate::render::file_operation_name(record.operation);
            let outcome = crate::render::file_outcome_name(record.outcome);
            let evidence = if entry.has_evidence(record.id) {
                " (metadata evidence)"
            } else {
                ""
            };
            println!("    #{} {operation}: {outcome}{evidence}", record.id);
        }
    }
    println!("No script executed. No file permissions granted.");
}

pub(crate) fn adapter_diagnostic(error: AdapterError) -> Diagnostic {
    let (code, message) = match error {
        AdapterError::InvalidPath => (
            DiagnosticCode::InvalidArgument,
            "invalid filesystem project path",
        ),
        AdapterError::Denied | AdapterError::UnsafeObject => (
            DiagnosticCode::CapabilityDenied,
            "unsafe or unauthorized filesystem project",
        ),
        AdapterError::Limit => (
            DiagnosticCode::RuntimeLimit,
            "filesystem project limit reached",
        ),
        AdapterError::Conflict => (
            DiagnosticCode::FileOperationFailed,
            "filesystem journal already exists; not replaced",
        ),
        AdapterError::Unavailable => (
            DiagnosticCode::FileOperationFailed,
            "filesystem project or journal unavailable",
        ),
        AdapterError::Unknown => (
            DiagnosticCode::FileOutcomeUnknown,
            "filesystem journal could not be verified; preserve it and do not retry automatically",
        ),
    };
    Diagnostic::error(code, message, None)
}

fn fail(error: AdapterError) -> ExitCode {
    report_error(adapter_diagnostic(error))
}
