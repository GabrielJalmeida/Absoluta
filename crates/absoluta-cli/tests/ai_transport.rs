#![cfg(all(feature = "experimental-files", any(windows, unix)))]

// The library target disables unit tests; include this implementation once
// to exercise the exact private wire helper against ephemeral loopback.
#[path = "../src/ai_transport.rs"]
mod ai_transport;
use absoluta_core::ai::profile::Profile;
use absoluta_core::ai::protocol::prepare;
use absoluta_core::ai::runtime::Request;
use ai_transport::{HttpTransport, TransportError};

#[test]
fn authority_and_credentials_are_checked_before_contact() {
    assert!(matches!(
        HttpTransport::new(Profile::Local, Profile::Gemini, None),
        Err(TransportError::Denied)
    ));
    for key in [None, Some(""), Some("invalid\nheader"), Some("a b")] {
        assert!(matches!(
            HttpTransport::new(Profile::Gemini, Profile::Gemini, key),
            Err(TransportError::InvalidCredential)
        ));
    }
    assert!(matches!(
        HttpTransport::new(Profile::Local, Profile::Local, Some("test-only")),
        Err(TransportError::InvalidCredential)
    ));
    let mut local = HttpTransport::new(Profile::Local, Profile::Local, None)
        .unwrap_or_else(|_| panic!("local transport construction failed"));
    let categories = ["A".into()];
    let remote_request = prepare(
        Profile::Gemini,
        Profile::Gemini.default_model(),
        Request {
            intent: "classify@1",
            text: "synthetic",
            categories: &categories,
            response_limit: 64,
        },
    )
    .unwrap_or_else(|_| panic!("fixture construction failed"));
    assert!(matches!(
        local.exchange(&remote_request),
        Err(TransportError::Denied)
    ));
}
