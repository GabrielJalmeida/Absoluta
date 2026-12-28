//! Bounded HTTP client for fixed AI origins. No general script HTTP API.
//! Installed only through an explicitly authorized experimental execution.

use absoluta_core::ai::profile::{Profile, Scope};
use absoluta_core::ai::protocol::{CodecError, PreparedRequest, ProviderReply, local_model_digest};
use absoluta_core::ai::runtime::{LiveTransport, ProviderFailure};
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
    credential: Option<(&'static str, HeaderValue)>,
    deadline: Instant,
    local_digest: Option<String>,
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
) -> Result<Option<(&'static str, HeaderValue)>, TransportError> {
    match (profile, key) {
        (Profile::Local, None) => Ok(None),
        (Profile::Gemini | Profile::OpenAi, Some(key))
            if !key.is_empty()
                && key.len() <= 1024
                && key.bytes().all(|byte| (0x21..=0x7e).contains(&byte)) =>
        {
            let (header, raw) = if profile == Profile::Gemini {
                ("x-goog-api-key", key.to_owned())
            } else {
                ("authorization", format!("Bearer {key}"))
            };
            let mut value =
                HeaderValue::from_str(&raw).map_err(|_| TransportError::InvalidCredential)?;
            value.set_sensitive(true);
            Ok(Some((header, value)))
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
            local_digest: None,
        })
    }

    /// Only a request from the pure codec for this exact fixed origin.
    /// Do not retry any failure or expose raw status bodies/headers.
    pub fn exchange(&mut self, request: &PreparedRequest) -> Result<ProviderReply, TransportError> {
        if request.origin() != self.profile.origin()
            || request.credential_env() != self.profile.credential_env()
        {
            return Err(TransportError::Denied);
        }
        if self.profile == Profile::Local {
            let timeout = self.remaining()?;
            let response = self
                .agent
                .get("http://127.0.0.1:11434/api/tags")
                .config()
                .timeout_global(Some(timeout))
                .build()
                .header("accept", "application/json")
                .header("accept-encoding", "identity")
                .call()
                .map_err(map_error)?;
            let bytes = bounded_response(response)?;
            let digest =
                local_model_digest(&bytes, request.model()).map_err(TransportError::Codec)?;
            if self
                .local_digest
                .as_ref()
                .is_some_and(|previous| previous != &digest)
            {
                return Err(TransportError::Denied);
            }
            self.local_digest = Some(digest);
        }
        let remaining = self.remaining()?;
        let url = format!("{}{}", request.origin(), request.path());
        let bytes = post(
            &self.agent,
            &url,
            request.body(),
            self.credential.as_ref(),
            remaining,
        )?;
        request
            .decode_response(&bytes)
            .map_err(TransportError::Codec)
    }
    fn remaining(&self) -> Result<Duration, TransportError> {
        let remaining = self.deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            Err(TransportError::Timeout)
        } else {
            Ok(remaining.min(CALL_TIMEOUT))
        }
    }
}

impl LiveTransport for HttpTransport {
    fn exchange(&mut self, request: &PreparedRequest) -> Result<ProviderReply, ProviderFailure> {
        HttpTransport::exchange(self, request).map_err(|error| match error {
            TransportError::Denied | TransportError::InvalidCredential => ProviderFailure::Denied,
            TransportError::Timeout => ProviderFailure::Timeout,
            _ => ProviderFailure::Unavailable,
        })
    }
}

fn post(
    agent: &ureq::Agent,
    url: &str,
    body: &[u8],
    credential: Option<&(&'static str, HeaderValue)>,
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
    if let Some((name, key)) = credential {
        request = request.header(*name, key.clone());
    }
    let response = request.send(body).map_err(map_error)?;
    bounded_response(response)
}

fn bounded_response(
    mut response: ureq::http::Response<ureq::Body>,
) -> Result<Vec<u8>, TransportError> {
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

#[cfg(test)]
mod wire_tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::thread::{self, JoinHandle};

    // Ephemeral literal loopback only. No provider contact in this suite.
    fn server(response: Vec<u8>, delay: Duration) -> (String, JoinHandle<Vec<u8>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/fixed", listener.local_addr().unwrap());
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            stream
                .set_write_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut reader = BufReader::new(&mut stream);
            let mut headers = String::new();
            let mut len = 0;
            loop {
                let mut line = String::new();
                assert_ne!(reader.read_line(&mut line).unwrap(), 0);
                if line == "\r\n" {
                    break;
                }
                if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    len = value.trim().parse::<usize>().unwrap();
                }
                headers.push_str(&line);
            }
            let mut body = vec![0; len];
            reader.read_exact(&mut body).unwrap();
            assert!(headers.starts_with("POST /fixed HTTP/1.1"));
            assert!(!headers.to_ascii_lowercase().contains("x-goog-api-key:"));
            thread::sleep(delay);
            // On limit/timeout tests the client may already have disconnected.
            let _ = stream.write_all(&response);
            body
        });
        (url, handle)
    }

    fn reply(status: &str, headers: &str, bytes: &[u8]) -> Vec<u8> {
        let mut response = format!(
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n{headers}\r\n",
            bytes.len()
        )
        .into_bytes();
        response.extend_from_slice(bytes);
        response
    }

    #[test]
    fn exact_body_and_json_response() {
        let fixture = reply("200 OK", "Content-Type: application/json\r\n", b"{}");
        let (url, worker) = server(fixture, Duration::ZERO);
        assert_eq!(
            post(&build_agent(false), &url, b"synthetic", None, CALL_TIMEOUT),
            Ok(b"{}".to_vec())
        );
        assert_eq!(worker.join().unwrap(), b"synthetic");
    }

    #[test]
    fn redirect_never_reaches_second_origin() {
        let other = TcpListener::bind("127.0.0.1:0").unwrap();
        other.set_nonblocking(true).unwrap();
        let location = format!("Location: http://{}/other\r\n", other.local_addr().unwrap());
        let fixture = reply("302 Found", &location, b"");
        let (url, worker) = server(fixture, Duration::ZERO);
        assert_eq!(
            post(&build_agent(false), &url, b"{}", None, CALL_TIMEOUT),
            Err(TransportError::HttpStatus(302))
        );
        worker.join().unwrap();
        assert!(matches!(
            other.accept(),
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock
        ));
    }

    #[test]
    fn oversized_wrong_content_and_timeout_are_rejected() {
        for (response, expected) in [
            (
                reply("200 OK", "Content-Type: text/html\r\n", b"bad"),
                TransportError::InvalidContentType,
            ),
            (
                reply(
                    "200 OK",
                    "Content-Type: application/json\r\n",
                    &vec![b' '; MAX_ENVELOPE as usize + 1],
                ),
                TransportError::EnvelopeLimit,
            ),
            (
                reply("429 Too Many Requests", "", b"no retry"),
                TransportError::HttpStatus(429),
            ),
        ] {
            let (url, worker) = server(response, Duration::ZERO);
            assert_eq!(
                post(&build_agent(false), &url, b"{}", None, CALL_TIMEOUT),
                Err(expected)
            );
            worker.join().unwrap();
        }
        let (url, worker) = server(
            reply("200 OK", "Content-Type: application/json\r\n", b"{}"),
            Duration::from_millis(250),
        );
        assert_eq!(
            post(
                &build_agent(false),
                &url,
                b"{}",
                None,
                Duration::from_millis(50),
            ),
            Err(TransportError::Timeout)
        );
        worker.join().unwrap();
    }
}
