//! Explicitly selected, restrictive execution policies.
//! Reading a policy is a trusted CLI operation, not script filesystem access.

use absoluta_core::{CapabilitySet, Diagnostic, DiagnosticCode, Effect, RuntimeLimits};
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

const MAX_POLICY_BYTES: usize = 16 * 1024;
const POLICY_VERSION: i64 = 1;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Authority {
    pub(crate) capabilities: CapabilitySet,
    pub(crate) limits: RuntimeLimits,
}

impl Authority {
    /// Compatibility grant for the normal CLI invocation, independent of script content.
    pub(crate) fn console() -> Self {
        Self {
            capabilities: CapabilitySet::console(),
            limits: RuntimeLimits::default(),
        }
    }
}

#[derive(Debug)]
pub(crate) struct Policy {
    ceiling: CapabilitySet,
    limits: RuntimeLimits,
}

impl Policy {
    /// A policy is a ceiling, never a source of additional authority.
    pub(crate) fn restrict(&self, base: Authority) -> Authority {
        let allowed = base.capabilities.intersection(self.ceiling);
        let configured = self.limits;
        let current = base.limits;
        Authority {
            capabilities: allowed,
            limits: RuntimeLimits {
                max_steps: current.max_steps.min(configured.max_steps),
                max_text_bytes: current.max_text_bytes.min(configured.max_text_bytes),
                max_total_text_bytes: current
                    .max_total_text_bytes
                    .min(configured.max_total_text_bytes),
                max_output_bytes: current.max_output_bytes.min(configured.max_output_bytes),
                max_input_bytes: current.max_input_bytes.min(configured.max_input_bytes),
                max_total_input_bytes: current
                    .max_total_input_bytes
                    .min(configured.max_total_input_bytes),
                max_list_items: current.max_list_items.min(configured.max_list_items),
                max_total_list_items: current
                    .max_total_list_items
                    .min(configured.max_total_list_items),
                max_call_depth: current.max_call_depth.min(configured.max_call_depth),
            },
        }
    }
}

fn invalid(message: &str) -> Diagnostic {
    Diagnostic::error(DiagnosticCode::InvalidPolicy, message, None)
}

pub(crate) fn load(path: &Path) -> Result<Policy, Diagnostic> {
    parse(&load_bytes(path)?)
}

fn load_bytes(path: &Path) -> Result<Vec<u8>, Diagnostic> {
    if path.extension() != Some(OsStr::new("toml")) {
        return Err(invalid("expected a .toml policy file"));
    }
    // Reject obvious special files before opening, and validate the opened
    // handle again. This is a user-selected trusted configuration file,
    // not the future race-resistant script filesystem adapter.
    let metadata = fs::metadata(path).map_err(|_| invalid("policy file unavailable"))?;
    if !metadata.is_file() {
        return Err(invalid("policy must be a regular file"));
    }
    if metadata.len() > MAX_POLICY_BYTES as u64 {
        return Err(invalid("policy file exceeds byte limit"));
    }

    let file = File::open(path).map_err(|_| invalid("policy file unavailable"))?;
    let metadata = file
        .metadata()
        .map_err(|_| invalid("policy file unavailable"))?;
    if !metadata.is_file() {
        return Err(invalid("policy must be a regular file"));
    }
    if metadata.len() > MAX_POLICY_BYTES as u64 {
        return Err(invalid("policy file exceeds byte limit"));
    }

    let mut bytes = Vec::new();
    file.take((MAX_POLICY_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| invalid("unable to read policy file"))?;
    Ok(bytes)
}

fn parse(bytes: &[u8]) -> Result<Policy, Diagnostic> {
    parse_base(&parse_table(bytes)?)
}

fn parse_table(bytes: &[u8]) -> Result<toml::Table, Diagnostic> {
    if bytes.len() > MAX_POLICY_BYTES {
        return Err(invalid("policy file exceeds byte limit"));
    }
    let text = std::str::from_utf8(bytes).map_err(|_| invalid("policy must be UTF-8"))?;
    // A UTF-8 BOM is common in Windows editor output.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    // Use the TOML parser rather than accepting a home-grown subset.
    // Its diagnostic may contain policy values: never echo it to the CLI.
    text.parse::<toml::Table>()
        .map_err(|_| invalid("invalid TOML policy (syntax or duplicate key)"))
}

fn parse_base(table: &toml::Table) -> Result<Policy, Diagnostic> {
    require_keys(
        table,
        &["policy_version", "console", "limits"],
        "unknown top-level policy key",
    )?;

    if table
        .get("policy_version")
        .and_then(toml::Value::as_integer)
        != Some(POLICY_VERSION)
    {
        return Err(invalid("expected policy_version = 1"));
    }

    let mut ceiling = CapabilitySet::none();
    if let Some(console) = section(table, "console")? {
        require_keys(console, &["read", "write"], "unknown console policy key")?;
        if boolean(console, "read")? {
            ceiling = ceiling.with(Effect::ConsoleRead);
        }
        if boolean(console, "write")? {
            ceiling = ceiling.with(Effect::ConsoleWrite);
        }
    }

    let mut limits = RuntimeLimits::default();
    if let Some(configured) = section(table, "limits")? {
        require_keys(
            configured,
            &[
                "max_steps",
                "max_text_bytes",
                "max_total_text_bytes",
                "max_output_bytes",
                "max_input_bytes",
                "max_total_input_bytes",
                "max_list_items",
                "max_total_list_items",
                "max_call_depth",
            ],
            "unknown runtime limit key",
        )?;

        limits.max_steps = limit(configured, "max_steps", limits.max_steps)?;
        limits.max_text_bytes = limit(configured, "max_text_bytes", limits.max_text_bytes)?;
        limits.max_total_text_bytes = limit(
            configured,
            "max_total_text_bytes",
            limits.max_total_text_bytes,
        )?;
        limits.max_output_bytes = limit(configured, "max_output_bytes", limits.max_output_bytes)?;
        limits.max_input_bytes = limit(configured, "max_input_bytes", limits.max_input_bytes)?;
        limits.max_total_input_bytes = limit(
            configured,
            "max_total_input_bytes",
            limits.max_total_input_bytes,
        )?;
        limits.max_list_items = limit(configured, "max_list_items", limits.max_list_items)?;
        limits.max_total_list_items = limit(
            configured,
            "max_total_list_items",
            limits.max_total_list_items,
        )?;
        limits.max_call_depth = limit(configured, "max_call_depth", limits.max_call_depth)?;
    }

    Ok(Policy { ceiling, limits })
}

/// The extended schema is accepted only by the explicitly enabled real
/// file-run route. Ordinary check, run and simulation retain their
/// original parser (no implicit file authority).
#[cfg(all(feature = "experimental-files", any(windows, unix)))]
pub(crate) fn load_for_files(
    path: &Path,
) -> Result<
    (
        Policy,
        absoluta_core::file_scope::FileGrants,
        Vec<absoluta_core::ai::profile::Profile>,
    ),
    Diagnostic,
> {
    use absoluta_core::file_scope::{FileGrants, FileOperation, MAX_FILE_GRANTS, RelativePath};

    let mut table = parse_table(&load_bytes(path)?)?;
    let files = table.remove("fs");
    let providers = parse_ai(table.remove("ai"))?;
    let base = parse_base(&table)?;
    let mut ceiling = FileGrants::default();
    if let Some(files) = files {
        let files = files
            .as_table()
            .ok_or_else(|| invalid("policy section 'fs' must be a table"))?;
        require_keys(
            files,
            &["read_roots", "write_roots"],
            "unknown filesystem policy key",
        )?;
        let mut count = 0;
        for (key, op) in [
            ("read_roots", FileOperation::Read),
            ("write_roots", FileOperation::WriteNew),
        ] {
            let Some(value) = files.get(key) else {
                continue;
            };
            let array = value
                .as_array()
                .ok_or_else(|| invalid("filesystem roots must be text arrays"))?;
            count += array.len();
            if count > MAX_FILE_GRANTS {
                return Err(invalid("too many filesystem policy roots"));
            }
            for root in array {
                let root = root
                    .as_str()
                    .ok_or_else(|| invalid("filesystem roots must be text"))?;
                let root = RelativePath::parse(root)
                    .map_err(|_| invalid("invalid filesystem policy root"))?;
                ceiling
                    .grant_directory(op, root)
                    .map_err(|_| invalid("invalid filesystem policy root set"))?;
            }
        }
    }
    Ok((base, ceiling, providers))
}

#[cfg(all(feature = "experimental-files", any(windows, unix)))]
fn parse_ai(
    value: Option<toml::Value>,
) -> Result<Vec<absoluta_core::ai::profile::Profile>, Diagnostic> {
    use absoluta_core::ai::profile::Profile;
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    let table = value
        .as_table()
        .ok_or_else(|| invalid("policy section 'ai' must be a table"))?;
    require_keys(table, &["providers"], "unknown AI policy key")?;
    let Some(value) = table.get("providers") else {
        return Ok(Vec::new());
    };
    let array = value
        .as_array()
        .ok_or_else(|| invalid("AI providers must be a text array"))?;
    if array.len() > Profile::ALL.len() + 1 {
        return Err(invalid("too many AI policy providers"));
    }
    let mut providers = Vec::new();
    for item in array {
        let profile = item
            .as_str()
            .and_then(Profile::parse)
            .ok_or_else(|| invalid("invalid AI policy provider"))?;
        if providers.contains(&profile) {
            return Err(invalid("duplicate AI policy provider"));
        }
        providers.push(profile);
    }
    Ok(providers)
}

fn require_keys(table: &toml::Table, allowed: &[&str], message: &str) -> Result<(), Diagnostic> {
    if table.keys().any(|key| !allowed.contains(&key.as_str())) {
        return Err(invalid(message));
    }
    Ok(())
}

fn section<'a>(table: &'a toml::Table, name: &str) -> Result<Option<&'a toml::Table>, Diagnostic> {
    match table.get(name) {
        None => Ok(None),
        Some(value) => value
            .as_table()
            .map(Some)
            .ok_or_else(|| invalid(&format!("policy section '{name}' must be a table"))),
    }
}

fn boolean(table: &toml::Table, name: &str) -> Result<bool, Diagnostic> {
    match table.get(name) {
        // Every absent permission is denied in an explicitly selected policy.
        None => Ok(false),
        Some(value) => value
            .as_bool()
            .ok_or_else(|| invalid(&format!("console.{name} must be boolean"))),
    }
}

fn limit(table: &toml::Table, name: &str, maximum: usize) -> Result<usize, Diagnostic> {
    let Some(value) = table.get(name) else {
        return Ok(maximum);
    };

    let count = value
        .as_integer()
        .and_then(|value| usize::try_from(value).ok())
        .filter(|count| *count <= maximum)
        .ok_or_else(|| {
            invalid(&format!(
                "limits.{name} must be an integer between 0 and {maximum}"
            ))
        })?;
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy(text: &str) -> Policy {
        parse(text.as_bytes()).unwrap()
    }

    #[test]
    fn policy_without_console_entries_denies_all_effects() {
        let result = policy("policy_version = 1").restrict(Authority::console());
        assert_eq!(result.capabilities, CapabilitySet::none());
        assert_eq!(result.limits, RuntimeLimits::default());
    }

    #[test]
    fn permits_only_explicit_console_entries() {
        let result =
            policy("policy_version = 1\n[console]\nwrite = true").restrict(Authority::console());
        assert!(result.capabilities.allows(Effect::ConsoleWrite));
        assert!(!result.capabilities.allows(Effect::ConsoleRead));
    }

    #[test]
    fn cannot_expand_base_permissions_or_budgets() {
        let base = Authority {
            capabilities: CapabilitySet::none().with(Effect::ConsoleRead),
            limits: RuntimeLimits {
                max_steps: 8,
                max_output_bytes: 64,
                ..RuntimeLimits::default()
            },
        };
        let result = policy("policy_version = 1\n[console]\nread = true\nwrite = true\n[limits]\nmax_steps = 10\nmax_output_bytes = 32")
            .restrict(base);
        assert_eq!(result.capabilities, base.capabilities);
        assert_eq!(result.limits.max_steps, 8);
        assert_eq!(result.limits.max_output_bytes, 32);
    }

    #[test]
    fn recognizes_all_runtime_limit_fields_including_zero() {
        let result = policy("policy_version = 1\n[limits]\nmax_steps = 0\nmax_text_bytes = 1\nmax_total_text_bytes = 2\nmax_output_bytes = 3\nmax_input_bytes = 4\nmax_total_input_bytes = 5\nmax_list_items = 6\nmax_total_list_items = 7\nmax_call_depth = 8")
            .restrict(Authority::console());
        assert_eq!(
            result.limits,
            RuntimeLimits {
                max_steps: 0,
                max_text_bytes: 1,
                max_total_text_bytes: 2,
                max_output_bytes: 3,
                max_input_bytes: 4,
                max_total_input_bytes: 5,
                max_list_items: 6,
                max_total_list_items: 7,
                max_call_depth: 8,
            }
        );
    }

    #[test]
    fn rejects_unknown_keys_and_unimplemented_capabilities() {
        for text in [
            "policy_version = 1\nunknown = true",
            "policy_version = 1\n[console]\nwrite = true\nunknown = true",
            "policy_version = 1\n[limits]\nmax_unknown = 1",
            "policy_version = 1\n[fs]\nread_roots = [\"entrada\"]",
            "policy_version = 1\n[ai]\nallow_remote = false",
        ] {
            assert_eq!(
                parse(text.as_bytes()).unwrap_err().code,
                DiagnosticCode::InvalidPolicy
            );
        }
    }

    #[test]
    fn rejects_missing_wrong_or_duplicate_version_and_keys() {
        for text in [
            "",
            "policy_version = 2",
            "policy_version = \"1\"",
            "policy_version = 1\npolicy_version = 1",
            "policy_version = 1\n[console]\nwrite = true\nwrite = false",
            "policy_version = 1\n[console]\nwrite = true\n[console]\nread = true",
            "policy_version = 1\n[limits]\nmax_steps = 1\nmax_steps = 2",
        ] {
            assert_eq!(
                parse(text.as_bytes()).unwrap_err().code,
                DiagnosticCode::InvalidPolicy
            );
        }
    }

    #[test]
    fn rejects_wrong_types_and_out_of_range_limits() {
        for text in [
            "policy_version = 1\nconsole = true",
            "policy_version = 1\nlimits = []",
            "policy_version = 1\n[console]\nread = \"true\"",
            "policy_version = 1\n[limits]\nmax_steps = -1",
            "policy_version = 1\n[limits]\nmax_steps = 500001",
            "policy_version = 1\n[limits]\nmax_steps = 1.0",
            "policy_version = 1\n[limits]\nmax_input_bytes = 65537",
            "policy_version = 1\n[limits]\nmax_call_depth = 33",
        ] {
            assert_eq!(
                parse(text.as_bytes()).unwrap_err().code,
                DiagnosticCode::InvalidPolicy
            );
        }
    }

    #[test]
    fn bounded_utf8_policy_with_bom_and_crlf() {
        let accepted =
            policy("\u{feff}policy_version = 1\r\n[console]\r\nwrite = true # permitido\r\n");
        assert!(accepted.ceiling.allows(Effect::ConsoleWrite));
        assert_eq!(
            parse(&[0xff]).unwrap_err().code,
            DiagnosticCode::InvalidPolicy
        );
        assert_eq!(
            parse(&vec![b' '; MAX_POLICY_BYTES + 1]).unwrap_err().code,
            DiagnosticCode::InvalidPolicy
        );
    }

    #[test]
    fn diagnostics_never_echo_untrusted_policy_payload() {
        let error =
            parse(b"policy_version = 1\n[console]\nwrite = \"SENSITIVE_SENTINEL\"").unwrap_err();
        assert!(!error.message.contains("SENSITIVE_SENTINEL"));
        let error = parse(b"policy_version = 1\nSENSITIVE_SENTINEL = [").unwrap_err();
        assert!(!error.message.contains("SENSITIVE_SENTINEL"));
    }
}

#[cfg(all(test, feature = "experimental-files", any(windows, unix)))]
mod ai_policy_tests {
    use super::*;
    use absoluta_core::ai::profile::Profile;

    #[test]
    fn ai_ceiling_is_explicit_and_rejects_invalid_entries() {
        assert!(parse_ai(None).unwrap().is_empty());
        let table = "[ai]\nproviders = [\"local\", \"openai\"]"
            .parse::<toml::Table>()
            .unwrap();
        assert_eq!(
            parse_ai(table.get("ai").cloned()).unwrap(),
            vec![Profile::Local, Profile::OpenAi]
        );
        for text in [
            "[ai]\nproviders = [\"local\", \"local\"]",
            "[ai]\nproviders = [\"unknown\"]",
            "[ai]\nproviders = true",
            "[ai]\nkey = \"SECRET\"",
        ] {
            let table = text.parse::<toml::Table>().unwrap();
            let error = parse_ai(table.get("ai").cloned()).unwrap_err();
            assert_eq!(error.code, DiagnosticCode::InvalidPolicy);
            assert!(!error.message.contains("SECRET"));
        }
    }
}
