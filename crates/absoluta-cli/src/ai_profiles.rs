//! Host-side model profile catalog. Pure metadata and selection only.
//! No environment reads, credentials, installation, or network requests.

use std::ffi::OsString;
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
    bytes.next().is_some_and(|byte| byte.is_ascii_alphanumeric())
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
}

pub(super) fn command(mut args: impl Iterator<Item = OsString>) -> ExitCode {
    let Some(subcommand) = args.next() else {
        return super::usage_error("expected ai models or ai profile NAME");
    };
    match subcommand.to_str() {
        Some("models") if args.next().is_none() => {
            println!("Built-in AI profiles (catalog only)");
            for profile in Profile::ALL {
                let preferred = if profile == Profile::DEFAULT {
                    " (recommended default)"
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
            println!("Inference is not enabled. No models installed or downloaded.");
            ExitCode::SUCCESS
        }
        Some("profile") => {
            let Some(name) = args.next() else {
                return super::usage_error("missing AI profile name");
            };
            let Some(profile) = name.to_str().and_then(Profile::parse) else {
                return super::usage_error("unknown AI profile");
            };
            let custom = match args.next() {
                None => None,
                Some(flag) if flag == "--model" => {
                    let Some(value) = args.next() else {
                        return super::usage_error("missing AI model name");
                    };
                    Some(value)
                }
                Some(_) => return super::usage_error("unexpected AI profile option"),
            };
            if args.next().is_some() {
                return super::usage_error("unexpected argument");
            }
            let model = match custom.as_ref() {
                Some(value) => {
                    let Some(model) = value.to_str() else {
                        return super::usage_error("expected a UTF-8 model identifier");
                    };
                    model
                }
                None => profile.default_model(),
            };
            if !profile.valid_model(model) {
                return super::usage_error("invalid AI model identifier for profile");
            }
            println!("AI profile preview (not saved)");
            println!("Profile: {}", profile.name());
            println!("Protocol: {}", profile.protocol());
            println!("Model: {model}");
            println!("Origin: {}", profile.origin());
            if let Some(variable) = profile.credential_env() {
                println!("Credential variable: {variable} (not read)");
                println!("Remote consent required for future execution.");
            } else {
                println!("Credential: none; local server required.");
            }
            println!("Inference is not enabled. No network requests made.");
            ExitCode::SUCCESS
        }
        _ => super::usage_error("expected ai models or ai profile NAME"),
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
}
