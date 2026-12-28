//! Host-side model catalog and explicit per-user preference.
//! No provider credentials, model installation, or network requests.

use absoluta_core::ai::profile::{CustomEndpoint, Profile};
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const PREFERENCE_FILE: &str = "ai-profile.toml";
const MAX_PREFERENCE_BYTES: usize = 1024;

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Preference {
    pub(crate) profile: Profile,
    pub(crate) model: String,
    pub(crate) custom: Option<CustomEndpoint>,
}

impl Default for Preference {
    fn default() -> Self {
        Self {
            profile: Profile::DEFAULT,
            model: Profile::DEFAULT.default_model().to_owned(),
            custom: None,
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
        let custom = if profile == Profile::Custom {
            if table.len() != 5 || version.and_then(toml::Value::as_integer) != Some(2) {
                return Err("invalid custom AI preference version or fields");
            }
            Some(
                CustomEndpoint::parse(
                    table
                        .get("url")
                        .and_then(toml::Value::as_str)
                        .ok_or("invalid saved AI URL")?,
                    table
                        .get("key_env")
                        .and_then(toml::Value::as_str)
                        .ok_or("invalid saved key variable")?,
                )
                .ok_or("invalid custom AI configuration")?,
            )
        } else {
            if table.len() != 3 || version.and_then(toml::Value::as_integer) != Some(1) {
                return Err("invalid AI preference version or fields");
            }
            None
        };
        Ok(Self {
            profile,
            model: model.to_owned(),
            custom,
        })
    }

    fn encode(&self) -> String {
        if let Some(endpoint) = &self.custom {
            return format!(
                "version = 2\nprofile = \"custom\"\nmodel = \"{}\"\nurl = \"{}\"\nkey_env = \"{}\"\n",
                self.model,
                endpoint.url(),
                endpoint.key_env()
            );
        }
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

#[cfg(all(feature = "experimental-files", any(windows, unix)))]
pub(super) fn authorized_preference(profile: Profile) -> Result<Preference, &'static str> {
    let preference = load_preference(&preference_dir()?)?.unwrap_or_default();
    if preference.profile != profile {
        return Err("AI grant must match the selected preference");
    }
    Ok(preference)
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
    if let Some(endpoint) = &preference.custom {
        println!("URL: {}", endpoint.url());
    } else {
        println!("Origin: {}", profile.origin());
    }
    if let Some(variable) = preference
        .custom
        .as_ref()
        .map(CustomEndpoint::key_env)
        .or_else(|| profile.credential_env())
    {
        println!("Credential variable: {variable} (not read)");
        println!("Remote consent required for each real execution.");
    } else {
        println!("Credential: none; local server required.");
    }
    println!("Inference is not enabled by this command. No provider requests made.");
}

fn set_preference(mut args: impl Iterator<Item = OsString>) -> Result<Preference, &'static str> {
    let name = args.next().ok_or("missing AI profile name")?;
    let profile = name
        .to_str()
        .and_then(Profile::parse)
        .ok_or("unknown AI profile")?;
    let mut model = None;
    let mut url = None;
    let mut key_env = None;
    while let Some(flag) = args.next() {
        let slot = match flag.to_str() {
            Some("--model") if model.is_none() => &mut model,
            Some("--url") if profile == Profile::Custom && url.is_none() => &mut url,
            Some("--key-env") if profile == Profile::Custom && key_env.is_none() => &mut key_env,
            _ => return Err("unexpected or duplicate AI profile option"),
        };
        *slot = Some(
            args.next()
                .ok_or("missing AI profile option value")?
                .into_string()
                .map_err(|_| "expected UTF-8 AI profile option")?,
        );
    }
    let custom = if profile == Profile::Custom {
        Some(
            CustomEndpoint::parse(
                url.as_deref().ok_or("missing custom AI URL")?,
                key_env.as_deref().ok_or("missing custom AI key variable")?,
            )
            .ok_or("invalid custom AI configuration")?,
        )
    } else {
        None
    };
    let model = model.as_deref().unwrap_or(profile.default_model());
    if !profile.valid_model(model) {
        return Err("invalid AI model identifier for profile");
    }
    let preference = Preference {
        profile,
        model: model.to_owned(),
        custom,
    };
    save_preference(&preference_dir()?, &preference)?;
    Ok(preference)
}

pub(super) fn command(verb: &str, mut args: impl Iterator<Item = OsString>) -> ExitCode {
    if !args.next().is_some_and(|resource| resource == "ai") {
        return super::usage_error("expected list ai, set ai NAME, or show ai");
    }
    match verb {
        "list" if args.next().is_none() => {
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
            println!("custom: operator-configured OpenAI-compatible API");
            println!("Inference is not enabled by this command. No model download performed.");
            ExitCode::SUCCESS
        }
        "set" => match set_preference(args) {
            Ok(preference) => {
                println!("AI preference saved.");
                show_preference(&preference);
                ExitCode::SUCCESS
            }
            Err(message) => super::usage_error(message),
        },
        "show" if args.next().is_none() => {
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
        _ => super::usage_error("expected list ai, set ai NAME, or show ai"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preference_has_version_and_only_an_identifier_pair() {
        let preference = Preference {
            profile: Profile::Gemini,
            model: "gemini-3.5-flash-lite".to_owned(),
            custom: None,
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
