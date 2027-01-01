//! Independent manifest tests for strict domain boot and dispatch.
use absoluta_core::backend_codec::CodecLimits;
use absoluta_core::backend_compound::DataKind;
use absoluta_core::backend_contract::ScalarKind;
use absoluta_core::backend_control::CancellationToken;
use absoluta_core::backend_project::ModuleProject;
use absoluta_server::domain::{
    AtomSpec, DomainGateway, DomainManifestRoute, DomainOperation, FieldSpec, KindSpec, ModelSpec,
    ReturnSpec,
};
use absoluta_server::{BootError, DispatchError, Method, Reply, Request};
use std::time::{Duration, Instant};

const MODEL: ModelSpec<'static> = ModelSpec {
    name: "estoque.Produto",
    fields: &[("id", FieldSpec::Data(DataKind::Scalar(ScalarKind::Int)))],
};
const OPTIONAL: KindSpec<'static> = KindSpec::Optional(AtomSpec::Model(MODEL));
const ROUTE: DomainManifestRoute<'static> = DomainManifestRoute {
    path: "/consulta",
    caller: "estoque",
    target: "estoque",
    root: "consulta",
    parameters: &[OPTIONAL],
    result: ReturnSpec::Value(OPTIONAL),
    operation: DomainOperation::Stateless,
};
const SOURCE: &str = "model Produto:\n    int id\npub fn consulta(optional Produto p) -> optional Produto:\n    return p\npub fn privada(optional Produto p) -> optional Produto:\n    return p";

fn project() -> ModuleProject {
    ModuleProject::load_with("estoque", &["consulta"], |_, _| {
        Some(SOURCE.as_bytes().to_vec())
    })
    .unwrap()
}

#[test]
fn manifest_checks_nominal_schema_variant_and_exact_export_before_ready() {
    let project = project();
    assert!(DomainGateway::boot_manifest(&project, &[ROUTE], CodecLimits::default()).is_ok());
    let wrong = KindSpec::Optional(AtomSpec::Model(ModelSpec {
        name: "estoque.Outro",
        fields: MODEL.fields,
    }));
    let wrong_fields = KindSpec::Optional(AtomSpec::Model(ModelSpec {
        name: MODEL.name,
        fields: &[("id", FieldSpec::Data(DataKind::Scalar(ScalarKind::Float)))],
    }));
    for kind in [wrong, wrong_fields, KindSpec::Atom(AtomSpec::Model(MODEL))] {
        let route = DomainManifestRoute {
            result: ReturnSpec::Value(kind),
            ..ROUTE
        };
        assert!(matches!(
            DomainGateway::boot_manifest(&project, &[route], CodecLimits::default()),
            Err(BootError::SignatureMismatch)
        ));
    }
    assert!(matches!(
        DomainGateway::boot_manifest(
            &project,
            &[DomainManifestRoute {
                root: "privada",
                ..ROUTE
            }],
            CodecLimits::default()
        ),
        Err(BootError::UnknownRoot)
    ));
    assert!(matches!(
        DomainGateway::boot_manifest(
            &project,
            &[
                ROUTE,
                DomainManifestRoute {
                    path: "/other",
                    ..ROUTE
                }
            ],
            CodecLimits::default()
        ),
        Err(BootError::Admission(_))
    ));
}

#[test]
fn gateway_dispatch_is_local_pure_and_terminal_after_stop() {
    let project = project();
    let mut gateway =
        DomainGateway::boot_manifest(&project, &[ROUTE], CodecLimits::default()).unwrap();
    let token = CancellationToken::new();
    let deadline = Instant::now() + Duration::from_secs(60);
    let request = || Request {
        method: Method::Post,
        path: "/consulta",
        content_type: Some("application/json"),
        body: b"[null]",
    };
    assert_eq!(
        gateway.dispatch(request(), &token, deadline),
        Ok(Reply::Value(b"null".to_vec()))
    );
    gateway.stop();
    assert_eq!(
        gateway.dispatch(request(), &token, deadline),
        Err(DispatchError::NotReady)
    );
}
