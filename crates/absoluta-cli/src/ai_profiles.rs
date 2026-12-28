//! Host-side model catalog and explicit per-user preference.
//! No provider credentials, model installation, or network requests.

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Profile {
    Local,
    Gemini,
}

impl Profile {
    const ALL: [Self; 2] = [Self::Local, Self::Gemini];
    const DEFAULT: Self = Self::Local;

    fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|profile| profile.name() == name)
    }

    fn name(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Gemini => "gemini",
        }
    }

    fn protocol(self) -> &'static str {
        match self {
            Self::Local => "ollama",
            Self::Gemini => "gemini",
        }
    }

    fn default_model(self) -> &'static str {
        match self {
            Self::Local => "qwen3:4b-instruct",
            Self::Gemini => "gemini-3.1-flash-lite",
        }
    }

    fn origin(self) -> &'static str {
        match self {
            Self::Local => "http://127.0.0.1:11434",
            Self::Gemini => "https://generativelanguage.googleapis.com",
        }
    }

    fn credential_env(self) -> Option<&'static str> {
        match self {
            Self::Local => None,
            Self::Gemini => Some("GEMINI_API_KEY"),
        }
    }

    fn valid_model(self, model: &str) -> bool {
        if model.is_empty() || model.len() > 128 {
            return false;
        }
        match self {
            Self::Gemini => identifier_part(model),
            Self::Local => {
                let (name, tag) = match model.split_once(':') {
                    Some((name, tag)) => (name, Some(tag)),
                    None => (model, None),
                };
                // Local names may have a namespace and optional tag. Reject
                // obvious cloud names; real adapters must also verify metadata.
                name.split('/').all(identifier_part)
                    && tag.is_none_or(identifier_part)
                    && !model.to_ascii_lowercase().ends_with("-cloud")
                    && !tag.is_some_and(|tag| tag.eq_ignore_ascii_case("cloud"))
            }
        }
    }
}

// Model names are opaque identifiers, not URLs or credentials. This syntax
// check does not establish model availability, capability, or authorization.
fn identifier_part(part: &str) -> bool {
    let mut bytes = part.bytes();
    bytes
        .next()
        .is_some_and(|byte| byte.is_ascii_alphanumeric())
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
}

const PREFERENCE_FILE: &str = "ai-profile.toml";
const MAX_PREFERENCE_BYTES: usize = 1024;

#[derive(Debug, PartialEq, Eq)]
struct Preference {
    profile: Profile,
    model: String,
}

impl Default for Preference {
    fn default() -> Self {
        Self {
            profile: Profile::DEFAULT,
            model: Profile::DEFAULT.default_model().to_owned(),
        }
    }
}

impl Preference {
    fn parse(bytes: &[u8]) -> Result<Self, &'static str> {
        if bytes.len() > MAX_PREFERENCE_BYTES {
            return Err("AI preference exceeds byte limit");
        }
        let text = std::str::from_utf8(bytes).map_err(|_| "invalid AI preference encoding")?;
        let table = text
            .parse::<toml::Table>()
            .map_err(|_| "invalid AI preference TOML")?;
        let version = table.get("version");
        if table.len() != 3 || version.and_then(toml::Value::as_integer) != Some(1) {
            return Err("invalid AI preference version or fields");
        }
        let profile = table
            .get("profile")
            .and_then(toml::Value::as_str)
            .and_then(Profile::parse)
            .ok_or("invalid saved AI profile")?;
        let model = table
            .get("model")
            .and_then(toml::Value::as_str)
            .filter(|model| profile.valid_model(model))
            .ok_or("invalid saved AI model")?;
        Ok(Self {
            profile,
            model: model.to_owned(),
        })
    }

    fn encode(&self) -> String {
        // Model identifiers are validated before constructing a preference.
        // Their alphabet excludes quotes, backslashes and control characters.
        format!(
            "version = 1\nprofile = \"{}\"\nmodel = \"{}\"\n",
            self.profile.name(),
            self.model
        )
    }
}

fn preference_dir() -> Result<PathBuf, &'static str> {
    #[cfg(windows)]
    let root = std::env::var_os("APPDATA")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    #[cfg(not(windows))]
    let root = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .filter(|value| !value.is_empty())
                .map(|home| PathBuf::from(home).join(".config"))
        });
    let root = root
        .filter(|path| path.is_absolute())
        .ok_or("AI preference directory unavailable or not absolute")?;
    Ok(root.join("absoluta"))
}

// This is trusted, per-user application state, not a script file adapter.
// Reject obvious links/special files, without claiming race-proof sandboxing.
fn directory_present(dir: &Path) -> Result<bool, &'static str> {
    match fs::symlink_metadata(dir) {
        Ok(metadata) if metadata.is_dir() => Ok(true),
        Ok(_) => Err("AI preference directory is not a regular directory"),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(_) => Err("AI preference directory unavailable"),
    }
}

fn regular_file_present(path: &Path) -> Result<bool, &'static str> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() => Ok(true),
        Ok(_) => Err("AI preference must be a regular file"),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(_) => Err("AI preference file unavailable"),
    }
}

fn load_preference(dir: &Path) -> Result<Option<Preference>, &'static str> {
    if !directory_present(dir)? {
        return Ok(None);
    }
    let path = dir.join(PREFERENCE_FILE);
    if !regular_file_present(&path)? {
        return Ok(None);
    }
    let file = File::open(path).map_err(|_| "AI preference file unavailable")?;
    let metadata = file
        .metadata()
        .map_err(|_| "AI preference file unavailable")?;
    if !metadata.is_file() {
        return Err("AI preference must be a regular file");
    }
    if metadata.len() > MAX_PREFERENCE_BYTES as u64 {
        return Err("AI preference exceeds byte limit");
    }
    let mut bytes = Vec::new();
    file.take((MAX_PREFERENCE_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| "unable to read AI preference")?;
    Preference::parse(&bytes).map(Some)
}

fn save_preference(dir: &Path, preference: &Preference) -> Result<(), &'static str> {
    if !directory_present(dir)? {
        fs::create_dir_all(dir).map_err(|_| "unable to create AI preference directory")?;
        if !directory_present(dir)? {
            return Err("AI preference directory unavailable");
        }
    }
    let target = dir.join(PREFERENCE_FILE);
    regular_file_present(&target)?;
    let encoded = preference.encode();
    // Stage in the same directory and replace only after the write succeeds.
    // Unique temporary names prevent accidental overwrite; no destructive
    // remove-and-retry fallback if replacement fails.
    for attempt in 0..16 {
        let temporary = dir.join(format!(".ai-profile-{}-{attempt}.tmp", std::process::id()));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = match options.open(&temporary) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(_) => return Err("unable to stage AI preference"),
        };
        let written = file
            .write_all(encoded.as_bytes())
            .and_then(|()| file.sync_all());
        drop(file);
        let replaced = written.and_then(|()| fs::rename(&temporary, &target));
        if replaced.is_err() {
            let _ = fs::remove_file(&temporary);
            return Err("unable to save AI preference");
        }
        return Ok(());
    }
    Err("unable to stage AI preference")
}

fn show_preference(preference: &Preference) {
    let profile = preference.profile;
    println!("Profile: {}", profile.name());
    println!("Protocol: {}", profile.protocol());
    println!("Model: {}", preference.model);
    println!("Origin: {}", profile.origin());
    if let Some(variable) = profile.credential_env() {
        println!("Credential variable: {variable} (not read)");
        println!("Remote consent required for future execution.");
    } else {
        println!("Credential: none; local server required.");
    }
    println!("Inference is not enabled. No provider requests made.");
}

fn set_preference(mut args: impl Iterator<Item = OsString>) -> Result<Preference, &'static str> {
    let name = args.next().ok_or("missing AI profile name")?;
    let profile = name
        .to_str()
        .and_then(Profile::parse)
        .ok_or("unknown AI profile")?;
    let custom = match args.next() {
        None => None,
        Some(flag) if flag == "--model" => Some(args.next().ok_or("missing AI model name")?),
        Some(_) => return Err("unexpected AI profile option"),
    };
    if args.next().is_some() {
        return Err("unexpected argument");
    }
    let model = match custom.as_ref() {
        Some(value) => value.to_str().ok_or("expected a UTF-8 model identifier")?,
        None => profile.default_model(),
    };
    if !profile.valid_model(model) {
        return Err("invalid AI model identifier for profile");
    }
    let preference = Preference {
        profile,
        model: model.to_owned(),
    };
    save_preference(&preference_dir()?, &preference)?;
    Ok(preference)
}

pub(super) fn command(mut args: impl Iterator<Item = OsString>) -> ExitCode {
    let Some(subcommand) = args.next() else {
        return super::usage_error("expected ai list, ai set NAME, or ai status");
    };
    match subcommand.to_str() {
        Some("list") if args.next().is_none() => {
            println!("Built-in AI profiles (catalog only)");
            for profile in Profile::ALL {
                let preferred = if profile == Profile::DEFAULT {
                    " (default when no preference is saved)"
                } else {
                    ""
                };
                println!(
                    "{}: {} [{}]{preferred}",
                    profile.name(),
                    profile.default_model(),
                    profile.protocol()
                );
            }
            println!("Inference is not enabled. No model download performed.");
            ExitCode::SUCCESS
        }
        Some("set") => match set_preference(args) {
            Ok(preference) => {
                println!("AI preference saved.");
                show_preference(&preference);
                ExitCode::SUCCESS
            }
            Err(message) => super::usage_error(message),
        },
        Some("status") if args.next().is_none() => {
            match preference_dir().and_then(|dir| load_preference(&dir)) {
                Ok(Some(preference)) => {
                    println!("AI preference: saved");
                    show_preference(&preference);
                    ExitCode::SUCCESS
                }
                Ok(None) => {
                    println!("AI preference: default (not saved)");
                    show_preference(&Preference::default());
                    ExitCode::SUCCESS
                }
                Err(message) => super::usage_error(message),
            }
        }
        _ => super::usage_error("expected ai list, ai set NAME, or ai status"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_models_are_valid_and_default_is_local() {
        assert_eq!(Profile::DEFAULT, Profile::Local);
        for profile in Profile::ALL {
            assert_eq!(Profile::parse(profile.name()), Some(profile));
            assert!(profile.valid_model(profile.default_model()));
        }
        assert_eq!(Profile::Local.credential_env(), None);
        assert_eq!(Profile::Gemini.credential_env(), Some("GEMINI_API_KEY"));
    }

    #[test]
    fn custom_model_names_are_not_limited_to_the_defaults() {
        for name in ["llama3.2:3b", "author/model:small", "qwen3:8b"] {
            assert!(Profile::Local.valid_model(name));
        }
        for name in ["gemini-3.5-flash-lite", "gemini-pro", "gemma-3-27b"] {
            assert!(Profile::Gemini.valid_model(name));
        }
    }

    #[test]
    fn invalid_or_ambiguous_model_identifiers_are_denied() {
        for name in [
            "",
            "https://example.invalid/model",
            "../model",
            "/model",
            "model\nsecret",
            "model?key=secret",
            "model#fragment",
            "model:tag:extra",
            "model//tag",
            "a/..",
            "model:",
            "模型",
        ] {
            assert!(!Profile::Local.valid_model(name), "{name:?}");
            assert!(!Profile::Gemini.valid_model(name), "{name:?}");
        }
        assert!(!Profile::Local.valid_model(&"x".repeat(129)));
        assert!(!Profile::Gemini.valid_model(&"x".repeat(129)));
        assert!(!Profile::Local.valid_model("model:8b-cloud"));
        assert!(!Profile::Local.valid_model("model:CLOUD"));
        assert!(!Profile::Gemini.valid_model("models/gemini-example"));
        assert!(Profile::parse("unknown").is_none());
    }

    #[test]
    fn model_selection_does_not_change_origin_or_credential_scope() {
        assert_eq!(Profile::Local.origin(), "http://127.0.0.1:11434");
        assert_eq!(
            Profile::Gemini.origin(),
            "https://generativelanguage.googleapis.com"
        );
        assert_eq!(Profile::Gemini.credential_env(), Some("GEMINI_API_KEY"));
    }

    #[test]
    fn preference_has_version_and_only_an_identifier_pair() {
        let preference = Preference {
            profile: Profile::Gemini,
            model: "gemini-3.5-flash-lite".to_owned(),
        };
        assert_eq!(
            Preference::parse(preference.encode().as_bytes()),
            Ok(preference)
        );
        assert_eq!(
            Preference::parse(Preference::default().encode().as_bytes()),
            Ok(Preference::default())
        );
        assert!(Preference::parse(&[b'x'; MAX_PREFERENCE_BYTES + 1]).is_err());
        for bad in [
            "version=2\nprofile='local'\nmodel='llama3.2'",
            "version=1\nprofile='unknown'\nmodel='llama3.2'",
            "version=1\nprofile='local'\nmodel='model:cloud'",
            "version=1\nprofile='gemini'\nmodel='https://example.invalid'",
            "version=1\nprofile='local'\nmodel='llama3.2'\nkey='secret'",
            "version=1\nprofile='local'\nmodel='llama3.2'\nmodel='other'",
            "version=1\nprofile='local'",
        ] {
            assert!(Preference::parse(bad.as_bytes()).is_err());
        }
    }
}
