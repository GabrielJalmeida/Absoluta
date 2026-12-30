//! Synthetic E7a dispatch tests without sockets or real host effects.

use std::time::{Duration, Instant};

use absoluta_core::backend_codec::CodecLimits;
use absoluta_core::backend_control::{CancellationToken, ControlExit};
use absoluta_core::backend_invoke::InvokeError;
use absoluta_core::{
    CheckedProgram, FileId, SourceFile, check_program, lower_program, parse_program,
    resolve_program,
};
use absoluta_server::{
    BootError, DispatchError, Gateway, Lifecycle, Method, Reply, Request, RouteSpec,
};

const SOURCE: &str = "fn multiply(int a, int b) -> int:\n    a * b\nfn echo(text value) -> text:\n    value\nfn hidden():\n    show 9\nfn fail(int n) -> int:\n    n * n\nx = 1 / 0";

fn checked(text: &str) -> CheckedProgram {
    let source = SourceFile::from_bytes(
        FileId::new(1),
        "fixture.abs".into(),
        text.as_bytes().to_vec(),
    )
    .unwrap();
    check_program(resolve_program(lower_program(parse_program(&source).unwrap())).unwrap()).unwrap()
}

fn route<'a>(program: &'a CheckedProgram, path: &'a str, index: usize) -> RouteSpec<'a> {
    RouteSpec {
        path,
        root: &program.functions()[index],
    }
}

fn gateway(program: &CheckedProgram) -> Gateway<'_> {
    Gateway::boot(
        program,
        &[
            route(program, "/multiply", 0),
            route(program, "/echo", 1),
            route(program, "/fail", 3),
        ],
        CodecLimits::default(),
    )
    .unwrap()
}

fn request<'a>(method: Method, path: &'a str, body: &'a [u8]) -> Request<'a> {
    Request {
        method,
        path,
        content_type: Some("application/json"),
        body,
    }
}

fn send(gateway: &mut Gateway<'_>, request: Request<'_>) -> Result<Reply, DispatchError> {
    gateway.dispatch(
        request,
        &CancellationToken::new(),
        Instant::now() + Duration::from_secs(30),
    )
}

#[test]
fn verified_route_invokes_only_the_bound_root_and_skips_top_level() {
    let program = checked(SOURCE);
    let mut gateway = gateway(&program);
    assert_eq!(
        send(&mut gateway, request(Method::Get, "/health", b"")),
        Ok(Reply::Healthy)
    );
    for body in [b"[6,7]".as_slice(), b"[7,6]"] {
        assert_eq!(
            send(&mut gateway, request(Method::Post, "/multiply", body)),
            Ok(Reply::Value(b"42".to_vec()))
        );
    }
    assert_eq!(
        send(
            &mut gateway,
            request(Method::Post, "/echo", br#"["fixture"]"#)
        ),
        Ok(Reply::Value(br#""fixture""#.to_vec()))
    );
    assert_eq!(
        send(&mut gateway, request(Method::Post, "/hidden", b"[]")),
        Err(DispatchError::NotFound)
    );
}

#[test]
fn boot_is_atomic_and_rejects_invalid_or_ambiguous_bindings() {
    let program = checked(SOURCE);
    let defaults = CodecLimits::default();
    assert!(matches!(
        Gateway::boot(&program, &[], defaults),
        Err(BootError::RouteCount)
    ));
    assert!(matches!(
        Gateway::boot(&program, &[route(&program, "/health", 0)], defaults),
        Err(BootError::ReservedPath)
    ));
    for path in [
        "", "/", "multiply", "/a/", "/a//b", "/../a", "/a?b", "/%61", "/A",
    ] {
        assert!(matches!(
            Gateway::boot(&program, &[route(&program, path, 0)], defaults),
            Err(BootError::InvalidPath)
        ));
    }
    assert!(matches!(
        Gateway::boot(
            &program,
            &[route(&program, "/a", 0), route(&program, "/a", 1)],
            defaults,
        ),
        Err(BootError::DuplicatePath)
    ));
    assert!(matches!(
        Gateway::boot(
            &program,
            &[route(&program, "/a", 0), route(&program, "/b", 0)],
            defaults,
        ),
        Err(BootError::Admission(InvokeError::DuplicateEntrypoint))
    ));
    assert!(matches!(
        Gateway::boot(
            &program,
            &[route(&program, "/a", 0), route(&program, "/b", 2)],
            defaults,
        ),
        Err(BootError::Admission(InvokeError::PotentialEffect(_)))
    ));
    let foreign = checked(SOURCE);
    assert!(matches!(
        Gateway::boot(&program, &[route(&foreign, "/a", 0)], defaults),
        Err(BootError::Admission(InvokeError::Contract(_)))
    ));
}

#[test]
fn boot_checks_limits_against_the_verified_contract() {
    let program = checked(SOURCE);
    let route = route(&program, "/multiply", 0);
    assert!(matches!(
        Gateway::boot(
            &program,
            &[route],
            CodecLimits {
                max_arguments: 1,
                ..CodecLimits::default()
            },
        ),
        Err(BootError::ParameterLimit)
    ));
    assert!(matches!(
        Gateway::boot(
            &program,
            &[route],
            CodecLimits {
                max_request_bytes: usize::MAX,
                ..CodecLimits::default()
            },
        ),
        Err(BootError::InvalidLimits)
    ));
}

#[test]
fn dispatch_rejects_unknown_paths_wrong_methods_and_non_json_bodies() {
    let program = checked(SOURCE);
    let mut gateway = gateway(&program);
    for path in ["/multiply/", "/MULTIPLY", "/multiply?x=1", "/%6dultiply"] {
        assert_eq!(
            send(&mut gateway, request(Method::Post, path, b"[6,7]")),
            Err(DispatchError::NotFound)
        );
    }
    for method in [Method::Get, Method::Other] {
        assert_eq!(
            send(&mut gateway, request(method, "/multiply", b"[6,7]")),
            Err(DispatchError::MethodNotAllowed)
        );
    }
    assert_eq!(
        send(&mut gateway, request(Method::Post, "/health", b"")),
        Err(DispatchError::MethodNotAllowed)
    );
    assert_eq!(
        send(&mut gateway, request(Method::Get, "/health", b"[]")),
        Err(DispatchError::UnexpectedBody)
    );
    for content_type in [None, Some("text/plain")] {
        assert_eq!(
            send(
                &mut gateway,
                Request {
                    content_type,
                    ..request(Method::Post, "/multiply", b"[6,7]")
                },
            ),
            Err(DispatchError::UnsupportedMediaType)
        );
    }
}

#[test]
fn strict_codec_errors_are_redacted_and_next_invocation_recovers() {
    let program = checked(SOURCE);
    let mut gateway = gateway(&program);
    for body in [
        b"[]".as_slice(),
        b"[6,7,8]",
        b"[6.0,7]",
        b"[\"secret fixture\",7]",
        b"[[6],7]",
        b"[6,7] trailing",
    ] {
        assert_eq!(
            send(&mut gateway, request(Method::Post, "/multiply", body)),
            Err(DispatchError::InvalidInput)
        );
    }
    assert_eq!(
        send(
            &mut gateway,
            request(Method::Post, "/fail", b"[9223372036854775807]")
        ),
        Err(DispatchError::ExecutionFailed)
    );
    assert_eq!(
        send(&mut gateway, request(Method::Post, "/multiply", b"[2,3]")),
        Ok(Reply::Value(b"6".to_vec()))
    );
}

#[test]
fn request_and_encoded_response_are_bounded() {
    let program = checked(SOURCE);
    let mut gateway = Gateway::boot(
        &program,
        &[route(&program, "/echo", 1)],
        CodecLimits {
            max_request_bytes: 10,
            max_response_bytes: 3,
            ..CodecLimits::default()
        },
    )
    .unwrap();
    assert_eq!(
        send(&mut gateway, request(Method::Post, "/echo", b"12345678901")),
        Err(DispatchError::RequestTooLarge)
    );
    assert_eq!(
        send(&mut gateway, request(Method::Post, "/echo", br#"["abcd"]"#)),
        Err(DispatchError::ResponseTooLarge)
    );
    assert_eq!(
        send(&mut gateway, request(Method::Post, "/echo", br#"["a"]"#)),
        Ok(Reply::Value(br#""a""#.to_vec()))
    );
}

#[test]
fn control_and_lifecycle_refuse_new_work_without_resetting_deadline() {
    let program = checked(SOURCE);
    let mut gateway = gateway(&program);
    let token = CancellationToken::new();
    let deadline = Instant::now();
    assert_eq!(
        gateway.dispatch(
            request(Method::Post, "/multiply", b"[6,7]"),
            &token,
            deadline
        ),
        Err(DispatchError::Control(ControlExit::DeadlineExceeded))
    );
    token.cancel();
    assert_eq!(
        gateway.dispatch(
            request(Method::Post, "/multiply", b"[6,7]"),
            &token,
            deadline
        ),
        Err(DispatchError::Control(ControlExit::Cancelled))
    );
    assert_eq!(gateway.lifecycle(), Lifecycle::Ready);
    gateway.begin_drain();
    assert_eq!(gateway.lifecycle(), Lifecycle::Draining);
    assert_eq!(
        send(&mut gateway, request(Method::Get, "/health", b"")),
        Err(DispatchError::NotReady)
    );
    assert_eq!(
        send(&mut gateway, request(Method::Post, "/multiply", b"[6,7]")),
        Err(DispatchError::NotReady)
    );
    gateway.stop();
    gateway.begin_drain();
    assert_eq!(gateway.lifecycle(), Lifecycle::Stopped);
    assert_eq!(
        send(&mut gateway, request(Method::Post, "/multiply", b"[6,7]")),
        Err(DispatchError::NotReady)
    );
}
