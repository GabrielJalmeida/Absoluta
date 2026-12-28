//! Explicit experimental file execution in an operator-controlled local
//! anchor. No implicit setup, no ambient paths from scripts, no fallback.
use std::path::Path;
use std::process::ExitCode;

use absoluta_cli::ai_transport::HttpTransport;
use absoluta_cli::file_adapter::{ControlledProject, ExecutionConfig};
use absoluta_core::ai::profile::Profile;
use absoluta_core::ai::runtime::{Limits, LiveSession};
use absoluta_core::file_scope::FileGrants;
use absoluta_core::{Diagnostic, DiagnosticCode, SourceFile};

use crate::files_admin::{adapter_diagnostic, open_anchor, select_source};
use crate::policy::{self, Authority};
use crate::{DiagnosticFormat, StdoutHost, SyntaxMode, report_analysis, report_error};

pub(crate) fn execute(
    path: &Path,
    format: DiagnosticFormat,
    policy_path: Option<&Path>,
    grants: &FileGrants,
    ai_profile: Option<Profile>,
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
    let (authority, ceiling, providers) = match policy_path {
        None => (base, None, None),
        Some(policy_path) => match policy::load_for_files(policy_path) {
            Ok((policy, files, allowed)) => (policy.restrict(base), Some(files), Some(allowed)),
            Err(error) => return failure(path, format, None, error),
        },
    };

    // An explicitly selected policy can only narrow the explicit grant.
    if ai_profile.is_some_and(|selected| {
        providers
            .as_ref()
            .is_some_and(|allowed| !allowed.contains(&selected))
    }) {
        return failure(
            path,
            format,
            None,
            ai_denied("selected policy does not authorize AI"),
        );
    }
    let mut ai = match ai_profile.map(prepare_ai).transpose() {
        Ok(ai) => ai,
        Err(error) => return failure(path, format, None, error),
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
    let config = ExecutionConfig {
        grants,
        ceiling: ceiling.as_ref(),
        capabilities: authority.capabilities,
        limits: authority.limits,
    };
    let result = match ai.as_mut() {
        Some(session) => project.run_with_ai(config, &mut host, session),
        None => project.run(config, &mut host),
    };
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

fn ai_denied(message: &str) -> Diagnostic {
    Diagnostic::error(DiagnosticCode::CapabilityDenied, message, None)
}

fn prepare_ai(profile: Profile) -> Result<LiveSession, Diagnostic> {
    let preference = crate::ai_profiles::authorized_preference(profile).map_err(ai_denied)?;
    let variable = preference
        .custom
        .as_ref()
        .map(absoluta_core::ai::profile::CustomEndpoint::key_env)
        .or_else(|| profile.credential_env());
    // Read only the selected credential, never include it in diagnostics or argv.
    let key = variable
        .map(|name| std::env::var(name).map_err(|_| ai_denied("AI credential unavailable")))
        .transpose()?;
    if let Some(endpoint) = preference.custom {
        let transport = HttpTransport::new_custom(profile, endpoint.clone(), key.as_deref())
            .map_err(|_| ai_denied("AI transport configuration denied"))?;
        LiveSession::new_custom(
            profile,
            endpoint,
            &preference.model,
            Box::new(transport),
            Limits::default(),
        )
        .map_err(|_| ai_denied("AI session unavailable"))
    } else {
        let transport = HttpTransport::new(profile, profile, key.as_deref())
            .map_err(|_| ai_denied("AI transport configuration denied"))?;
        LiveSession::new(
            profile,
            profile,
            &preference.model,
            Box::new(transport),
            Limits::default(),
        )
        .map_err(|_| ai_denied("AI session unavailable"))
    }
}
