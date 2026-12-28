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
    Custom,
}

impl Profile {
    pub const ALL: [Self; 3] = [Self::Local, Self::Gemini, Self::OpenAi];
    pub const DEFAULT: Self = Self::Local;

    pub fn parse(name: &str) -> Option<Self> {
        if name == "custom" {
            Some(Self::Custom)
        } else {
            Self::ALL.into_iter().find(|profile| profile.name() == name)
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Gemini => "gemini",
            Self::OpenAi => "openai",
            Self::Custom => "custom",
        }
    }

    pub fn scope(self) -> Scope {
        match self {
            Self::Local => Scope::Local,
            Self::Gemini | Self::OpenAi | Self::Custom => Scope::Remote,
        }
    }

    pub fn protocol(self) -> &'static str {
        match self {
            Self::Local => "ollama",
            Self::Gemini => "gemini",
            Self::OpenAi | Self::Custom => "openai",
        }
    }

    pub fn default_model(self) -> &'static str {
        match self {
            Self::Local => "qwen3:4b-instruct",
            Self::Gemini => "gemini-3.1-flash-lite",
            Self::OpenAi => "gpt-5.4-mini",
            Self::Custom => "",
        }
    }

    pub fn origin(self) -> &'static str {
        match self {
            Self::Local => "http://127.0.0.1:11434",
            Self::Gemini => "https://generativelanguage.googleapis.com",
            Self::OpenAi => "https://api.openai.com",
            Self::Custom => "",
        }
    }

    pub fn credential_env(self) -> Option<&'static str> {
        match self {
            Self::Local => None,
            Self::Gemini => Some("GEMINI_API_KEY"),
            Self::OpenAi => Some("OPENAI_API_KEY"),
            Self::Custom => None,
        }
    }

    pub fn valid_model(self, model: &str) -> bool {
        if model.is_empty() || model.len() > 128 {
            return false;
        }
        match self {
            Self::Gemini | Self::OpenAi => identifier_part(model),
            Self::Custom => model
                .split('/')
                .all(|part| part.split(':').all(identifier_part)),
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

/// Explicitly configured OpenAI-compatible API base.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CustomEndpoint {
    url: String,
    origin_bytes: usize,
    key_env: String,
}

impl CustomEndpoint {
    pub fn parse(url: &str, key_env: &str) -> Option<Self> {
        if url.len() > 384
            || key_env.is_empty()
            || key_env.len() > 128
            || !key_env.as_bytes()[0].is_ascii_uppercase()
            || !key_env
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
        {
            return None;
        }
        let url = url.strip_suffix('/').unwrap_or(url);
        let (scheme, rest) = url.split_once("://")?;
        let (authority, path) = rest.split_once('/')?;
        if path.is_empty()
            || path == "chat/completions"
            || path.ends_with("/chat/completions")
            || !path.split('/').all(identifier_part)
        {
            return None;
        }
        let (host, port) = authority
            .split_once(':')
            .map_or((authority, None), |(host, port)| (host, Some(port)));
        match scheme {
            "http" => {
                if host != "127.0.0.1"
                    || !port.is_some_and(|p| {
                        p.parse::<u16>().is_ok_and(|n| n > 0 && n.to_string() == p)
                    })
                {
                    return None;
                }
            }
            "https" => {
                if !valid_host(host) || port.is_some_and(|p| p != "443") {
                    return None;
                }
            }
            _ => return None,
        }
        Some(Self {
            url: url.to_owned(),
            origin_bytes: scheme.len() + 3 + authority.len(),
            key_env: key_env.to_owned(),
        })
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn origin(&self) -> &str {
        &self.url[..self.origin_bytes]
    }

    pub fn path(&self) -> String {
        format!("{}/chat/completions", &self.url[self.origin_bytes..])
    }

    pub fn key_env(&self) -> &str {
        &self.key_env
    }

    pub fn https(&self) -> bool {
        self.url.starts_with("https://")
    }
}

fn valid_host(host: &str) -> bool {
    host.len() <= 253
        && host.contains('.')
        && host.rsplit_once('.').is_some_and(|(_, suffix)| {
            suffix.bytes().all(|b| b.is_ascii_lowercase())
                && !matches!(suffix, "local" | "localhost" | "internal" | "lan" | "home")
        })
        && host.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && label.as_bytes()[0].is_ascii_alphanumeric()
                && label.as_bytes()[label.len() - 1].is_ascii_alphanumeric()
                && label
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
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

#[cfg(test)]
mod custom_tests {
    use super::*;

    #[test]
    fn custom_endpoint_has_one_canonical_origin_and_fixed_completion_path() {
        let endpoint =
            CustomEndpoint::parse("https://api.example.invalid/api/v1/", "OTHER_API_KEY").unwrap();
        assert_eq!(endpoint.origin(), "https://api.example.invalid");
        assert_eq!(endpoint.path(), "/api/v1/chat/completions");
        assert_eq!(endpoint.key_env(), "OTHER_API_KEY");
        assert!(endpoint.https());
        assert!(CustomEndpoint::parse("http://127.0.0.1:1234/v1", "LOCAL_KEY").is_some());
        for url in [
            "http://example.invalid/v1",
            "http://localhost:1234/v1",
            "https://127.0.0.1/v1",
            "https://api.local/v1",
            "https://api.example.invalid:444/v1",
            "https://user@api.example.invalid/v1",
            "https://api.example.invalid/v1?secret=x",
            "https://api.example.invalid/v1#fragment",
            "https://api.example.invalid/a/../v1",
            "https://api.example.invalid/%2e/v1",
            "https://api.example.invalid/v1/chat/completions",
            "http://127.0.0.1:0001/v1",
            "http://127.0.0.1:0/v1",
        ] {
            assert!(
                CustomEndpoint::parse(url, "OTHER_API_KEY").is_none(),
                "{url}"
            );
        }
        assert!(CustomEndpoint::parse(endpoint.url(), "actual-key").is_none());
        assert!(Profile::Custom.valid_model("author/model:tag"));
    }
}
