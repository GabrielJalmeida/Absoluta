//! Explicit, trusted simulation description. Only the selected TOML file
//! is opened by the CLI. Its virtual paths never become OS paths.
use absoluta_core::ai::CLASSIFY;
use absoluta_core::ai::runtime::{
    Authorization, FixtureStep, Limits as AiLimits, ProviderFailure, ReplayProvider, ReplayStep,
};
use absoluta_core::file_scope::{FileGrants, FileOperation, MAX_FILE_GRANTS, RelativePath};
use absoluta_core::{
    AiDryRunConfig, CapabilitySet, CheckedProgram, Diagnostic, DiagnosticCode, FileDryRunConfig,
    FileDryRunReport, FileFixture, FileFixtureEntry, RuntimeLimits, dry_run_program_with_ai,
    dry_run_program_with_files,
};
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

const MAX_DESCRIPTION_BYTES: usize = 1024 * 1024;
const MAX_ENTRIES: usize = 128;
const MAX_INPUT_RESPONSES: usize = 128;
const VERSION: i64 = 1;

enum Entry {
    Directory,
    File(Vec<u8>),
    Absent,
}

pub(crate) struct Simulation {
    entries: Vec<(String, Entry)>,
    input: Vec<Vec<u8>>,
    grants: FileGrants,
    ai: Option<(ReplayProvider, AiLimits)>,
    ai_granted: bool,
}

fn invalid(message: &str) -> Diagnostic {
    Diagnostic::error(DiagnosticCode::InvalidArgument, message, None)
}

// No fallback or automatic discovery. This is a trusted CLI config read,
// not the future filesystem adapter for script-selected resources.
pub(crate) fn load(path: &Path) -> Result<Simulation, Diagnostic> {
    if path.extension() != Some(OsStr::new("toml")) {
        return Err(invalid("expected a .toml simulation file"));
    }
    let metadata = fs::metadata(path).map_err(|_| invalid("simulation file unavailable"))?;
    if !metadata.is_file() || metadata.len() > MAX_DESCRIPTION_BYTES as u64 {
        return Err(invalid("simulation must be a bounded regular file"));
    }
    let file = File::open(path).map_err(|_| invalid("simulation file unavailable"))?;
    let metadata = file
        .metadata()
        .map_err(|_| invalid("simulation file unavailable"))?;
    if !metadata.is_file() || metadata.len() > MAX_DESCRIPTION_BYTES as u64 {
        return Err(invalid("simulation must be a bounded regular file"));
    }
    let mut bytes = Vec::new();
    file.take((MAX_DESCRIPTION_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| invalid("unable to read simulation file"))?;
    parse(&bytes)
}

fn only_keys(table: &toml::Table, keys: &[&str]) -> Result<(), Diagnostic> {
    if table.keys().any(|key| !keys.contains(&key.as_str())) {
        return Err(invalid("unknown simulation key"));
    }
    Ok(())
}

fn table<'a>(config: &'a toml::Table, key: &str) -> Result<Option<&'a toml::Table>, Diagnostic> {
    config
        .get(key)
        .map(|value| {
            value
                .as_table()
                .ok_or_else(|| invalid("expected a simulation table"))
        })
        .transpose()
}

fn strings<'a>(config: &'a toml::Table, key: &str, max: usize) -> Result<Vec<&'a str>, Diagnostic> {
    let Some(value) = config.get(key) else {
        return Ok(Vec::new());
    };
    let array = value
        .as_array()
        .ok_or_else(|| invalid("expected a simulation text array"))?;
    if array.len() > max {
        return Err(invalid("simulation array exceeds entry limit"));
    }
    array
        .iter()
        .map(|value| {
            value
                .as_str()
                .ok_or_else(|| invalid("expected a simulation text value"))
        })
        .collect()
}

// The bounded TOML contains the bytes, not a path to another real file.
fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn decode_hex(text: &str) -> Result<Vec<u8>, Diagnostic> {
    let invalid_hex = || invalid("invalid binary fixture hexadecimal text");
    if text.len() > MAX_DESCRIPTION_BYTES || !text.len().is_multiple_of(2) {
        return Err(invalid_hex());
    }
    let mut output = Vec::new();
    output
        .try_reserve_exact(text.len() / 2)
        .map_err(|_| invalid("binary fixture allocation limit exceeded"))?;
    for pair in text.as_bytes().as_chunks::<2>().0 {
        let hi = hex_digit(pair[0]).ok_or_else(invalid_hex)?;
        let lo = hex_digit(pair[1]).ok_or_else(invalid_hex)?;
        output.push((hi << 4) | lo);
    }
    Ok(output)
}

fn ai_limits(config: &toml::Table) -> Result<AiLimits, Diagnostic> {
    let mut limits = AiLimits::default();
    let Some(config) = table(config, "limits")? else {
        return Ok(limits);
    };
    only_keys(
        config,
        &[
            "calls",
            "input_bytes",
            "response_bytes",
            "max_text_bytes",
            "max_response_bytes",
            "materialized_bytes",
        ],
    )?;
    for (name, limit) in [
        ("calls", &mut limits.calls),
        ("input_bytes", &mut limits.input_bytes),
        ("response_bytes", &mut limits.response_bytes),
        ("max_text_bytes", &mut limits.max_text_bytes),
        ("max_response_bytes", &mut limits.max_response_bytes),
        ("materialized_bytes", &mut limits.materialized_bytes),
    ] {
        if let Some(value) = config.get(name) {
            let value = value
                .as_integer()
                .and_then(|n| usize::try_from(n).ok())
                .ok_or_else(|| invalid("invalid AI replay limit"))?;
            if value > *limit {
                return Err(invalid("AI replay limit exceeds ceiling"));
            }
            *limit = value;
        }
    }
    Ok(limits)
}

fn replay_outcome(step: &toml::Table) -> Result<FixtureStep, Diagnostic> {
    let choices = ["category", "abstain", "response", "failure"];
    let mut present = choices
        .into_iter()
        .filter_map(|key| step.get(key).map(|value| (key, value)));
    let (key, value) = present
        .next()
        .ok_or_else(|| invalid("AI replay step needs one outcome"))?;
    if present.next().is_some() {
        return Err(invalid("AI replay step needs exactly one outcome"));
    }
    let result = match key {
        "category" => serde_json::to_vec(&serde_json::json!({
            "category": value.as_str().ok_or_else(|| invalid("invalid AI replay category"))?
        }))
        .map_err(|_| invalid("invalid AI replay category"))?,
        "abstain" if value.as_bool() == Some(true) => br#"{"abstain":true}"#.to_vec(),
        "response" => value
            .as_str()
            .ok_or_else(|| invalid("invalid AI replay response"))?
            .as_bytes()
            .to_vec(),
        "failure" => {
            let kind = match value.as_str() {
                Some("timeout") => ProviderFailure::Timeout,
                Some("unavailable") => ProviderFailure::Unavailable,
                Some("cancelled") => ProviderFailure::Cancelled,
                Some("denied") => ProviderFailure::Denied,
                _ => return Err(invalid("invalid AI replay failure")),
            };
            return Ok(FixtureStep::Fail(kind));
        }
        _ => return Err(invalid("invalid AI replay outcome")),
    };
    Ok(FixtureStep::Reply(result))
}

fn parse_ai(config: &toml::Table) -> Result<Option<(ReplayProvider, AiLimits)>, Diagnostic> {
    let Some(config) = table(config, "ai")? else {
        return Ok(None);
    };
    only_keys(config, &["replay_version", "intent", "steps", "limits"])?;
    let version = config
        .get("replay_version")
        .and_then(toml::Value::as_integer)
        .ok_or_else(|| invalid("expected AI replay_version"))?;
    let intent = config
        .get("intent")
        .and_then(toml::Value::as_str)
        .ok_or_else(|| invalid("expected AI replay intent"))?;
    let limits = ai_limits(config)?;
    let mut steps = Vec::new();
    if let Some(value) = config.get("steps") {
        let array = value
            .as_array()
            .ok_or_else(|| invalid("expected AI replay steps"))?;
        if array.len() > AiLimits::default().calls {
            return Err(invalid("too many AI replay steps"));
        }
        for item in array {
            let item = item
                .as_table()
                .ok_or_else(|| invalid("expected AI replay step table"))?;
            only_keys(
                item,
                &[
                    "text",
                    "categories",
                    "category",
                    "abstain",
                    "response",
                    "failure",
                ],
            )?;
            let text = item
                .get("text")
                .and_then(toml::Value::as_str)
                .ok_or_else(|| invalid("expected AI replay request text"))?;
            let categories = strings(item, "categories", CLASSIFY.max_categories)?;
            steps.push(ReplayStep {
                text: text.to_owned(),
                categories: categories.into_iter().map(str::to_owned).collect(),
                outcome: replay_outcome(item)?,
            });
        }
    }
    let replay = ReplayProvider::new(version, intent, steps)
        .map_err(|_| invalid("AI replay contract or bounds invalid"))?;
    Ok(Some((replay, limits)))
}

fn parse(bytes: &[u8]) -> Result<Simulation, Diagnostic> {
    if bytes.len() > MAX_DESCRIPTION_BYTES {
        return Err(invalid("simulation file exceeds byte limit"));
    }
    let text = std::str::from_utf8(bytes).map_err(|_| invalid("simulation file must be UTF-8"))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let config = text
        .parse::<toml::Table>()
        .map_err(|_| invalid("invalid TOML simulation (syntax or duplicate key)"))?;
    only_keys(
        &config,
        &[
            "simulation_version",
            "input",
            "directories",
            "absent",
            "files",
            "files_hex",
            "grants",
            "ai",
        ],
    )?;
    if config
        .get("simulation_version")
        .and_then(toml::Value::as_integer)
        != Some(VERSION)
    {
        return Err(invalid("expected simulation_version = 1"));
    }

    let defaults = RuntimeLimits::default();
    let mut input = Vec::new();
    let mut remaining = defaults.max_total_input_bytes;
    for response in strings(&config, "input", MAX_INPUT_RESPONSES)? {
        // These are line payloads, not a transcript with embedded delimiters.
        // Core still validates each reached response against the actual type.
        if response.len() > defaults.max_input_bytes || response.contains(['\r', '\n']) {
            return Err(invalid("invalid simulated input line"));
        }
        remaining = remaining
            .checked_sub(response.len())
            .ok_or_else(|| invalid("simulated input exceeds byte limit"))?;
        input.push(response.as_bytes().to_vec());
    }

    let directories = strings(&config, "directories", MAX_ENTRIES)?;
    let absent = strings(&config, "absent", MAX_ENTRIES)?;
    let files = table(&config, "files")?;
    let binary_files = table(&config, "files_hex")?;
    let file_count = files.map_or(0, toml::Table::len) + binary_files.map_or(0, toml::Table::len);
    if directories.len() + absent.len() + file_count > MAX_ENTRIES {
        return Err(invalid("too many simulated file fixtures"));
    }
    let mut entries = Vec::new();
    entries.extend(
        directories
            .into_iter()
            .map(|name| (name.to_owned(), Entry::Directory)),
    );
    entries.extend(
        absent
            .into_iter()
            .map(|name| (name.to_owned(), Entry::Absent)),
    );
    if let Some(files) = files {
        for (name, value) in files {
            let content = value
                .as_str()
                .ok_or_else(|| invalid("simulated file contents must be text"))?;
            entries.push((name.clone(), Entry::File(content.as_bytes().to_vec())));
        }
    }
    if let Some(binary_files) = binary_files {
        for (name, value) in binary_files {
            let content = value
                .as_str()
                .ok_or_else(|| invalid("binary fixture must be hexadecimal text"))?;
            entries.push((name.clone(), Entry::File(decode_hex(content)?)));
        }
    }
    // Entry paths, duplicates, topology and content quotas are checked by
    // the Core constructor before any script effect, including pure output.

    let mut grants = FileGrants::default();
    let mut ai_granted = false;
    if let Some(config) = table(&config, "grants")? {
        only_keys(config, &["read", "write", "ai"])?;
        for grant in strings(config, "ai", 1)? {
            if grant != CLASSIFY.id {
                return Err(invalid("invalid virtual AI grant"));
            }
            ai_granted = true;
        }
        for (key, operation) in [
            ("read", FileOperation::Read),
            ("write", FileOperation::WriteNew),
        ] {
            for root in strings(config, key, MAX_FILE_GRANTS)? {
                let path =
                    RelativePath::parse(root).map_err(|_| invalid("invalid virtual grant root"))?;
                grants
                    .grant_directory(operation, path)
                    .map_err(|_| invalid("invalid virtual grant set"))?;
            }
        }
    }

    let ai = parse_ai(&config)?;
    Ok(Simulation {
        entries,
        input,
        grants,
        ai,
        ai_granted,
    })
}

impl Simulation {
    pub(crate) fn run(
        self,
        program: &CheckedProgram,
        limits: RuntimeLimits,
        capabilities: CapabilitySet,
        policy_selected: bool,
    ) -> FileDryRunReport {
        let fixtures: Vec<_> = self
            .entries
            .iter()
            .map(|(name, entry)| FileFixture {
                path: name,
                entry: match entry {
                    Entry::Directory => FileFixtureEntry::Directory,
                    Entry::File(bytes) => FileFixtureEntry::File(bytes),
                    Entry::Absent => FileFixtureEntry::Absent,
                },
            })
            .collect();
        // The current policy schema has no file permissions. Omission
        // denies them: selecting a policy cannot broaden virtual authority.
        let no_files = FileGrants::default();
        let config = FileDryRunConfig {
            fixtures: &fixtures,
            grants: &self.grants,
            ceiling: policy_selected.then_some(&no_files),
        };
        // The existing policy format grants no AI capability. Selecting a
        // policy intersects the virtual grant with that deny-all AI ceiling.
        if let Some((replay, ai_limits)) = self.ai {
            let authorization = if self.ai_granted && !policy_selected {
                Authorization::FixtureOnly
            } else {
                Authorization::Denied
            };
            dry_run_program_with_ai(
                program,
                &self.input,
                limits,
                capabilities,
                config,
                AiDryRunConfig {
                    replay,
                    authorization,
                    limits: ai_limits,
                },
            )
        } else {
            dry_run_program_with_files(program, &self.input, limits, capabilities, config)
        }
    }
}
