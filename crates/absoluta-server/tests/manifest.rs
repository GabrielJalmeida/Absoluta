//! Operator manifest contract tests: synthetic, no network or real effects.

use std::time::{Duration, Instant};

use absoluta_core::backend_codec::CodecLimits;
use absoluta_core::backend_contract::{ReturnKind, ScalarKind};
use absoluta_core::backend_control::CancellationToken;
use absoluta_core::backend_invoke::InvokeError;
use absoluta_core::{
    CheckedProgram, FileId, SourceFile, check_program, lower_program, parse_program,
    resolve_program,
};
use absoluta_server::{
    BootError, DispatchError, Gateway, Lifecycle, ManifestRoute, Method, Reply, Request,
};

const SOURCE: &str = "fn square(int n) -> int:\n    n * n\nfn identity(int n) -> int:\n    n\nfn mixed(int n, text name) -> int:\n    n\nfn hidden():\n    show 9\nx = 1 / 0";
const SQUARE: ManifestRoute<'static> = ManifestRoute {
    path: "/square",
    root_name: "square",
    parameters: &[ScalarKind::Int],
    result: ReturnKind::Scalar(ScalarKind::Int),
};
const IDENTITY: ManifestRoute<'static> = ManifestRoute {
    path: "/identity",
    root_name: "identity",
    parameters: &[ScalarKind::Int],
    result: ReturnKind::Scalar(ScalarKind::Int),
};
const MIXED: ManifestRoute<'static> = ManifestRoute {
    path: "/mixed",
    root_name: "mixed",
    parameters: &[ScalarKind::Int, ScalarKind::Text],
    result: ReturnKind::Scalar(ScalarKind::Int),
};

fn checked(text: &str) -> CheckedProgram {
    let source = SourceFile::from_bytes(
        FileId::new(1),
        "manifest_fixture.abs".into(),
        text.as_bytes().to_vec(),
    )
    .unwrap();
    check_program(resolve_program(lower_program(parse_program(&source).unwrap())).unwrap()).unwrap()
}

fn send(gateway: &mut Gateway<'_>, path: &str, body: &[u8]) -> Result<Reply, DispatchError> {
    gateway.dispatch(
        Request {
            method: Method::Post,
            path,
            content_type: Some("application/json"),
            body,
        },
        &CancellationToken::new(),
        Instant::now() + Duration::from_secs(30),
    )
}

#[test]
fn exact_names_preserve_binding_when_same_signature_roots_move() {
    let original = checked(SOURCE);
    let reordered = checked(
        "fn identity(int n) -> int:\n    n\nfn square(int n) -> int:\n    n * n\nx = 1 / 0",
    );
    for program in [&original, &reordered] {
        let mut gateway =
            Gateway::boot_manifest(program, &[IDENTITY, SQUARE], CodecLimits::default()).unwrap();
        assert_eq!(gateway.lifecycle(), Lifecycle::Ready);
        assert_eq!(
            send(&mut gateway, "/square", b"[6]"),
            Ok(Reply::Value(b"36".to_vec()))
        );
        assert_eq!(
            send(&mut gateway, "/identity", b"[6]"),
            Ok(Reply::Value(b"6".to_vec()))
        );
        assert_eq!(
            send(&mut gateway, "/hidden", b"[]"),
            Err(DispatchError::NotFound)
        );
    }
}

#[test]
fn missing_or_misspelled_root_is_refused() {
    let program = checked(SOURCE);
    for name in ["", "Square", "missing"] {
        let manifest = [ManifestRoute {
            root_name: name,
            ..SQUARE
        }];
        assert!(matches!(
            Gateway::boot_manifest(&program, &manifest, CodecLimits::default()),
            Err(BootError::UnknownRoot)
        ));
    }
}

#[test]
fn verified_contract_checks_arity_types_and_parameter_order() {
    let program = checked(SOURCE);
    let default = CodecLimits::default();
    for parameters in [
        &[ScalarKind::Int][..],
        &[ScalarKind::Int, ScalarKind::Bool][..],
        &[ScalarKind::Text, ScalarKind::Int][..],
        &[ScalarKind::Int, ScalarKind::Text, ScalarKind::Int][..],
    ] {
        let manifest = [ManifestRoute {
            parameters,
            ..MIXED
        }];
        assert!(matches!(
            Gateway::boot_manifest(&program, &manifest, default),
            Err(BootError::SignatureMismatch)
        ));
    }
    let mut gateway = Gateway::boot_manifest(&program, &[MIXED], default).unwrap();
    assert_eq!(
        send(&mut gateway, "/mixed", br#"[12,"fixture"]"#),
        Ok(Reply::Value(b"12".to_vec()))
    );
}

#[test]
fn verified_contract_checks_result_kind_including_unit() {
    let program = checked(SOURCE);
    for result in [ReturnKind::Unit, ReturnKind::Scalar(ScalarKind::Text)] {
        let manifest = [ManifestRoute { result, ..SQUARE }];
        assert!(matches!(
            Gateway::boot_manifest(&program, &manifest, CodecLimits::default()),
            Err(BootError::SignatureMismatch)
        ));
    }
}

#[test]
fn changed_checked_signature_refuses_entire_manifest() {
    let program = checked("fn identity(int n) -> int:\n    n\nfn square(text n) -> text:\n    n");
    assert!(matches!(
        Gateway::boot_manifest(&program, &[IDENTITY, SQUARE], CodecLimits::default()),
        Err(BootError::SignatureMismatch)
    ));
}

#[test]
fn manifest_does_not_bypass_path_or_pure_entrypoint_admission() {
    let program = checked(SOURCE);
    let default = CodecLimits::default();
    for (path, expected) in [
        ("/health", BootError::ReservedPath),
        ("/a?b", BootError::InvalidPath),
    ] {
        let manifest = [ManifestRoute { path, ..SQUARE }];
        assert!(matches!(
            Gateway::boot_manifest(&program, &manifest, default),
            Err(error) if error == expected
        ));
    }
    assert!(matches!(
        Gateway::boot_manifest(
            &program,
            &[
                SQUARE,
                ManifestRoute {
                    path: "/square",
                    ..IDENTITY
                }
            ],
            default,
        ),
        Err(BootError::DuplicatePath)
    ));
    assert!(matches!(
        Gateway::boot_manifest(
            &program,
            &[
                SQUARE,
                ManifestRoute {
                    path: "/alias",
                    ..SQUARE
                }
            ],
            default,
        ),
        Err(BootError::Admission(InvokeError::DuplicateEntrypoint))
    ));
    let hidden = ManifestRoute {
        path: "/hidden",
        root_name: "hidden",
        parameters: &[],
        result: ReturnKind::Unit,
    };
    assert!(matches!(
        Gateway::boot_manifest(&program, &[SQUARE, hidden], default),
        Err(BootError::Admission(InvokeError::PotentialEffect(_)))
    ));
}

#[test]
fn manifest_cannot_expand_route_or_codec_limits() {
    let program = checked(SOURCE);
    let defaults = CodecLimits::default();
    for manifest in [&[][..], &[SQUARE; 17][..]] {
        assert!(matches!(
            Gateway::boot_manifest(&program, manifest, defaults),
            Err(BootError::RouteCount)
        ));
    }
    assert!(matches!(
        Gateway::boot_manifest(
            &program,
            &[MIXED],
            CodecLimits {
                max_arguments: 1,
                ..defaults
            },
        ),
        Err(BootError::ParameterLimit)
    ));
    assert!(matches!(
        Gateway::boot_manifest(
            &program,
            &[SQUARE],
            CodecLimits {
                max_request_bytes: usize::MAX,
                ..defaults
            },
        ),
        Err(BootError::InvalidLimits)
    ));
}
