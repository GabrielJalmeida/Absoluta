//! Host-side model catalog and explicit per-user preference.
//! No provider credentials, model installation, or network requests.

use absoluta_core::ai::profile::Profile;
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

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

#[cfg(all(feature = "experimental-files", any(windows, unix)))]
pub(super) fn authorized_model(profile: Profile) -> Result<String, &'static str> {
    let preference = load_preference(&preference_dir()?)?.unwrap_or_default();
    if preference.profile != profile {
        return Err("AI grant must match the selected preference");
    }
    Ok(preference.model)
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
