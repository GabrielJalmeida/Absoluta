//! Bounded HTTP client for fixed AI origins. No general script HTTP API.
//! This slice is not installed in the runtime or the CLI execution route.

use absoluta_core::ai::profile::{Profile, Scope};
use absoluta_core::ai::protocol::{CodecError, PreparedRequest, ProviderReply};
use std::time::{Duration, Instant};
use ureq::http::HeaderValue;

const MAX_ENVELOPE: u64 = 256 * 1024;
const CALL_TIMEOUT: Duration = Duration::from_secs(30);
const SESSION_TIMEOUT: Duration = Duration::from_secs(180);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportError {
    Denied,
    InvalidCredential,
    Timeout,
    Unavailable,
    HttpStatus(u16),
    InvalidContentType,
    EnvelopeLimit,
    Codec(CodecError),
}

// Intentionally no Debug: headers and provider responses may contain secrets.
pub struct HttpTransport {
    profile: Profile,
    agent: ureq::Agent,
    credential: Option<HeaderValue>,
    deadline: Instant,
}

fn build_agent(https: bool) -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .proxy(None)
        .https_only(https)
        .max_redirects(0)
        .http_status_as_error(false)
        .max_response_header_size(16 * 1024)
        .max_idle_connections(0)
        .timeout_global(Some(CALL_TIMEOUT))
        .timeout_resolve(Some(Duration::from_secs(5)))
        .build();
    ureq::Agent::new_with_config(config)
}

fn materialize_credential(
    profile: Profile,
    key: Option<&str>,
) -> Result<Option<HeaderValue>, TransportError> {
    match (profile, key) {
        (Profile::Local, None) => Ok(None),
        (Profile::Gemini, Some(key))
            if !key.is_empty()
                && key.len() <= 1024
                && key.bytes().all(|byte| (0x21..=0x7e).contains(&byte)) =>
        {
            let mut value = HeaderValue::from_str(key)
                .map_err(|_| TransportError::InvalidCredential)?;
            value.set_sensitive(true);
            Ok(Some(value))
        }
        _ => Err(TransportError::InvalidCredential),
    }
}

fn map_error(error: ureq::Error) -> TransportError {
    match error {
        ureq::Error::Timeout(_) => TransportError::Timeout,
        ureq::Error::BodyExceedsLimit(_) => TransportError::EnvelopeLimit,
        _ => TransportError::Unavailable,
    }
}

impl HttpTransport {
    /// Trusted host only: authorization must match the selected profile.
    /// Creating the transport performs no DNS, server calls or env reads.
    pub fn new(
        selected: Profile,
        explicitly_authorized: Profile,
        key: Option<&str>,
    ) -> Result<Self, TransportError> {
        if selected != explicitly_authorized {
            return Err(TransportError::Denied);
        }
        let credential = materialize_credential(selected, key)?;
        Ok(Self {
            profile: selected,
            agent: build_agent(selected.scope() == Scope::Remote),
            credential,
            deadline: Instant::now() + SESSION_TIMEOUT,
        })
    }

    /// Only a request from the pure codec for this exact fixed origin.
    /// Do not retry any failure or expose raw status bodies/headers.
    pub fn exchange(&self, request: &PreparedRequest) -> Result<ProviderReply, TransportError> {
        if request.origin() != self.profile.origin()
            || request.credential_env() != self.profile.credential_env()
        {
            return Err(TransportError::Denied);
        }
        let remaining = self.deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(TransportError::Timeout);
        }
        let url = format!("{}{}", request.origin(), request.path());
        let bytes = post(
            &self.agent,
            &url,
            request.body(),
            self.credential.as_ref(),
            remaining.min(CALL_TIMEOUT),
        )?;
        request.decode_response(&bytes).map_err(TransportError::Codec)
    }
}

fn post(
    agent: &ureq::Agent,
    url: &str,
    body: &[u8],
    credential: Option<&HeaderValue>,
    timeout: Duration,
) -> Result<Vec<u8>, TransportError> {
    let mut request = agent
        .post(url)
        .config()
        .timeout_global(Some(timeout))
        .build()
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .header("accept-encoding", "identity");
    if let Some(key) = credential {
        request = request.header("x-goog-api-key", key.clone());
    }
    let mut response = request.send(body).map_err(map_error)?;
    let status = response.status().as_u16();
    if status != 200 {
        return Err(TransportError::HttpStatus(status));
    }
    let content_type = response
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next());
    if !content_type.is_some_and(|v| v.trim().eq_ignore_ascii_case("application/json")) {
        return Err(TransportError::InvalidContentType);
    }
    if response
        .headers()
        .get("content-encoding")
        .is_some_and(|v| v.as_bytes() != b"identity")
    {
        return Err(TransportError::InvalidContentType);
    }
    response
        .body_mut()
        .with_config()
        .limit(MAX_ENVELOPE)
        .read_to_vec()
        .map_err(map_error)
}
