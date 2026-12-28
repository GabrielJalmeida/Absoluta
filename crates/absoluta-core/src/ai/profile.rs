//! Built-in provider metadata and lexical model validation, shared by the CLI
//! and future adapters. This is a catalog, not authorization or transport.

/// Transport scope is distinct from provider identity and never grants access.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Local,
    Remote,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    Local,
    Gemini,
    OpenAi,
}

impl Profile {
    pub const ALL: [Self; 3] = [Self::Local, Self::Gemini, Self::OpenAi];
    pub const DEFAULT: Self = Self::Local;

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|profile| profile.name() == name)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Gemini => "gemini",
            Self::OpenAi => "openai",
        }
    }

    pub fn scope(self) -> Scope {
        match self {
            Self::Local => Scope::Local,
            Self::Gemini | Self::OpenAi => Scope::Remote,
        }
    }

    pub fn protocol(self) -> &'static str {
        match self {
            Self::Local => "ollama",
            Self::Gemini => "gemini",
            Self::OpenAi => "openai",
        }
    }

    pub fn default_model(self) -> &'static str {
        match self {
            Self::Local => "qwen3:4b-instruct",
            Self::Gemini => "gemini-3.1-flash-lite",
            Self::OpenAi => "gpt-5.4-mini",
        }
    }

    pub fn origin(self) -> &'static str {
        match self {
            Self::Local => "http://127.0.0.1:11434",
            Self::Gemini => "https://generativelanguage.googleapis.com",
            Self::OpenAi => "https://api.openai.com",
        }
    }

    pub fn credential_env(self) -> Option<&'static str> {
        match self {
            Self::Local => None,
            Self::Gemini => Some("GEMINI_API_KEY"),
            Self::OpenAi => Some("OPENAI_API_KEY"),
        }
    }

    pub fn valid_model(self, model: &str) -> bool {
        if model.is_empty() || model.len() > 128 {
            return false;
        }
        match self {
            Self::Gemini | Self::OpenAi => identifier_part(model),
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
        assert_eq!(Profile::Local.scope(), Scope::Local);
        assert_eq!(Profile::Gemini.scope(), Scope::Remote);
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
