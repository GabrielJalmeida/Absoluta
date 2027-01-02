//! Stateful domain gateway tests. The host owns one snapshot per instance;
//! checked `.abs` transitions decide the complete next snapshot.

use absoluta_core::backend_codec::CodecLimits;
use absoluta_core::backend_compound::DataKind;
use absoluta_core::backend_contract::ScalarKind;
use absoluta_core::backend_control::{CancellationToken, ControlExit};
use absoluta_core::backend_project::ModuleProject;
use absoluta_server::domain::{
    AtomSpec, DomainGateway, DomainManifestRoute, DomainOperation, FieldSpec, KindSpec, ModelSpec,
    ReturnSpec,
};
use absoluta_server::{BootError, DispatchError, Method, Reply, Request};
use std::time::{Duration, Instant};

const PRODUCT: ModelSpec<'static> = ModelSpec {
    name: "estoque.Produto",
    fields: &[
        ("id", FieldSpec::Data(DataKind::Scalar(ScalarKind::Int))),
        ("nome", FieldSpec::Data(DataKind::Scalar(ScalarKind::Text))),
        (
            "quantidade",
            FieldSpec::Data(DataKind::Scalar(ScalarKind::Int)),
        ),
    ],
};
const PRODUCT_VALUE: KindSpec<'static> = KindSpec::Atom(AtomSpec::Model(PRODUCT));
const CATALOG: KindSpec<'static> = KindSpec::Atom(AtomSpec::ModelList(PRODUCT));
const INT: KindSpec<'static> = KindSpec::Atom(AtomSpec::Data(DataKind::Scalar(ScalarKind::Int)));
const RESULT_LIST: KindSpec<'static> = KindSpec::Result {
    success: AtomSpec::ModelList(PRODUCT),
    failure: AtomSpec::Data(DataKind::Scalar(ScalarKind::Text)),
};

const ROUTES: [DomainManifestRoute<'static>; 4] = [
    DomainManifestRoute {
        path: "/produtos/criar",
        caller: "estoque",
        target: "estoque",
        root: "criar",
        parameters: &[CATALOG, PRODUCT_VALUE],
        result: ReturnSpec::Value(RESULT_LIST),
        operation: DomainOperation::Transition,
    },
    DomainManifestRoute {
        path: "/produtos/listar",
        caller: "estoque",
        target: "estoque",
        root: "listar",
        parameters: &[CATALOG],
        result: ReturnSpec::Value(CATALOG),
        operation: DomainOperation::SnapshotList,
    },
    DomainManifestRoute {
        path: "/produtos/atualizar",
        caller: "estoque",
        target: "estoque",
        root: "atualizar",
        parameters: &[CATALOG, PRODUCT_VALUE],
        result: ReturnSpec::Value(RESULT_LIST),
        operation: DomainOperation::Transition,
    },
    DomainManifestRoute {
        path: "/produtos/excluir",
        caller: "estoque",
        target: "estoque",
        root: "excluir",
        parameters: &[CATALOG, INT],
        result: ReturnSpec::Value(RESULT_LIST),
        operation: DomainOperation::Transition,
    },
];

const SOURCE: &str = include_str!("../fixtures/domain_http.abs");

fn project() -> ModuleProject {
    let exports: Vec<_> = ROUTES.iter().map(|route| route.root).collect();
    ModuleProject::load_with("estoque", &exports, |name, limit| {
        (name == "estoque.abs" && SOURCE.len() <= limit).then(|| SOURCE.as_bytes().to_vec())
    })
    .unwrap()
}

fn gateway(project: &ModuleProject) -> DomainGateway<'_> {
    DomainGateway::boot_manifest(project, &ROUTES, CodecLimits::default()).unwrap()
}

fn dispatch(
    gateway: &mut DomainGateway<'_>,
    path: &str,
    body: &str,
) -> Result<Reply, DispatchError> {
    gateway.dispatch(
        Request {
            method: Method::Post,
            path,
            content_type: Some("application/json"),
            body: body.as_bytes(),
        },
        &CancellationToken::new(),
        Instant::now() + Duration::from_secs(60),
    )
}

fn value(gateway: &mut DomainGateway<'_>, path: &str, body: &str) -> String {
    match dispatch(gateway, path, body).unwrap() {
        Reply::Value(bytes) => String::from_utf8(bytes).unwrap(),
        Reply::Healthy => panic!("unexpected health reply"),
    }
}

fn list(gateway: &mut DomainGateway<'_>) -> String {
    value(gateway, "/produtos/listar", "[]")
}

#[test]
fn crud_persists_between_requests_and_instances_are_isolated() {
    let project = project();
    let mut first = gateway(&project);
    let mut second = gateway(&project);

    assert_eq!(list(&mut first), "[]");
    assert_eq!(
        value(
            &mut first,
            "/produtos/criar",
            r#"[{"id":1,"nome":"caderno","quantidade":4}]"#
        ),
        r#"{"ok":[{"id":1,"nome":"caderno","quantidade":4}]}"#
    );
    assert_eq!(
        value(
            &mut first,
            "/produtos/criar",
            r#"[{"id":2,"nome":"caneta","quantidade":10}]"#
        ),
        r#"{"ok":[{"id":1,"nome":"caderno","quantidade":4},{"id":2,"nome":"caneta","quantidade":10}]}"#
    );
    assert_eq!(list(&mut second), "[]");
    assert_eq!(
        value(
            &mut first,
            "/produtos/atualizar",
            r#"[{"id":2,"nome":"caneta azul","quantidade":7}]"#
        ),
        r#"{"ok":[{"id":1,"nome":"caderno","quantidade":4},{"id":2,"nome":"caneta azul","quantidade":7}]}"#
    );
    assert_eq!(
        value(&mut first, "/produtos/excluir", "[1]"),
        r#"{"ok":[{"id":2,"nome":"caneta azul","quantidade":7}]}"#
    );
    assert_eq!(
        list(&mut first),
        r#"[{"id":2,"nome":"caneta azul","quantidade":7}]"#
    );
    assert_eq!(list(&mut second), "[]");
}

#[test]
fn domain_failures_and_invalid_json_never_publish_a_snapshot() {
    let project = project();
    let mut gateway = gateway(&project);
    value(
        &mut gateway,
        "/produtos/criar",
        r#"[{"id":1,"nome":"caderno","quantidade":4}]"#,
    );
    let before = list(&mut gateway);

    for (path, body, expected) in [
        (
            "/produtos/criar",
            r#"[{"id":1,"nome":"outro","quantidade":1}]"#,
            r#"{"fail":"produto duplicado"}"#,
        ),
        (
            "/produtos/criar",
            r#"[{"id":0,"nome":"zero","quantidade":1}]"#,
            r#"{"fail":"id deve ser positivo"}"#,
        ),
        (
            "/produtos/criar",
            r#"[{"id":2,"nome":"","quantidade":1}]"#,
            r#"{"fail":"nome nao pode ser vazio"}"#,
        ),
        (
            "/produtos/criar",
            r#"[{"id":2,"nome":"caneta","quantidade":-1}]"#,
            r#"{"fail":"quantidade nao pode ser negativa"}"#,
        ),
        (
            "/produtos/atualizar",
            r#"[{"id":99,"nome":"ausente","quantidade":1}]"#,
            r#"{"fail":"produto nao encontrado"}"#,
        ),
        (
            "/produtos/excluir",
            "[99]",
            r#"{"fail":"produto nao encontrado"}"#,
        ),
        (
            "/produtos/excluir",
            "[0]",
            r#"{"fail":"id deve ser positivo"}"#,
        ),
    ] {
        assert_eq!(value(&mut gateway, path, body), expected);
        assert_eq!(list(&mut gateway), before);
    }

    for (path, body) in [
        ("/produtos/criar", r#"[{"id":2,"nome":"caneta"}]"#),
        (
            "/produtos/criar",
            r#"[{"id":2,"id":3,"nome":"caneta","quantidade":1}]"#,
        ),
        (
            "/produtos/criar",
            r#"[{"id":2,"nome":"caneta","quantidade":"1"}]"#,
        ),
        (
            "/produtos/criar",
            r#"[{"id":2,"nome":"caneta","quantidade":1,"extra":true}]"#,
        ),
        ("/produtos/criar", "[]"),
        ("/produtos/listar", "[[]]"),
        ("/produtos/excluir", r#"["1"]"#),
        ("/produtos/excluir", "[1,2]"),
    ] {
        assert_eq!(
            dispatch(&mut gateway, path, body),
            Err(DispatchError::InvalidInput),
            "{path} {body}"
        );
        assert_eq!(list(&mut gateway), before);
    }
}

#[test]
fn capacity_is_enforced_by_the_stateful_transition() {
    let project = project();
    let mut gateway = gateway(&project);
    for id in 1..=1000 {
        let body = format!(r#"[{{"id":{id},"nome":"p","quantidade":0}}]"#);
        let response = value(&mut gateway, "/produtos/criar", &body);
        assert!(response.starts_with(r#"{"ok":["#), "id {id}: {response}");
    }
    assert_eq!(
        value(
            &mut gateway,
            "/produtos/criar",
            r#"[{"id":1001,"nome":"p","quantidade":0}]"#
        ),
        r#"{"fail":"capacidade maxima atingida"}"#
    );
    let listed = list(&mut gateway);
    assert_eq!(listed.matches(r#""id":"#).count(), 1000);
    assert!(listed.contains(r#""id":1000"#));
    assert!(!listed.contains(r#""id":1001"#));
}

#[test]
fn cancelled_deadline_and_response_limit_do_not_publish() {
    let project = project();
    let mut gateway = gateway(&project);
    let body = br#"[{"id":1,"nome":"caderno","quantidade":4}]"#;
    let request = || Request {
        method: Method::Post,
        path: "/produtos/criar",
        content_type: Some("application/json"),
        body,
    };

    let cancelled = CancellationToken::new();
    cancelled.cancel();
    assert_eq!(
        gateway.dispatch(
            request(),
            &cancelled,
            Instant::now() + Duration::from_secs(60)
        ),
        Err(DispatchError::Control(ControlExit::Cancelled))
    );
    assert_eq!(list(&mut gateway), "[]");

    assert_eq!(
        gateway.dispatch(
            request(),
            &CancellationToken::new(),
            Instant::now() - Duration::from_secs(1)
        ),
        Err(DispatchError::Control(ControlExit::DeadlineExceeded))
    );
    assert_eq!(list(&mut gateway), "[]");

    let mut limited = DomainGateway::boot_manifest(
        &project,
        &ROUTES,
        CodecLimits {
            max_response_bytes: 16,
            ..CodecLimits::default()
        },
    )
    .unwrap();
    assert_eq!(
        dispatch(
            &mut limited,
            "/produtos/criar",
            r#"[{"id":1,"nome":"caderno","quantidade":4}]"#
        ),
        Err(DispatchError::ResponseTooLarge)
    );
    assert_eq!(list(&mut limited), "[]");
}

#[test]
fn execution_failure_does_not_publish_a_partial_snapshot() {
    const FAILING_SOURCE: &str = r#"
model Produto:
    int id
    text nome
    int quantidade

pub fn criar(list Produto produtos, Produto novo) -> result list Produto text:
    produtos[0] = novo
    result list Produto text resposta = ok(produtos)
    return resposta

pub fn listar(list Produto produtos) -> list Produto:
    return produtos

pub fn atualizar(list Produto produtos, Produto atualizado) -> result list Produto text:
    result list Produto text resposta = ok(produtos)
    return resposta

pub fn excluir(list Produto produtos, int id) -> result list Produto text:
    result list Produto text resposta = ok(produtos)
    return resposta
"#;
    let exports: Vec<_> = ROUTES.iter().map(|route| route.root).collect();
    let project = ModuleProject::load_with("estoque", &exports, |name, limit| {
        (name == "estoque.abs" && FAILING_SOURCE.len() <= limit)
            .then(|| FAILING_SOURCE.as_bytes().to_vec())
    })
    .unwrap();
    let mut gateway = gateway(&project);
    assert_eq!(
        dispatch(
            &mut gateway,
            "/produtos/criar",
            r#"[{"id":1,"nome":"caderno","quantidade":4}]"#
        ),
        Err(DispatchError::ExecutionFailed)
    );
    assert_eq!(list(&mut gateway), "[]");
}

#[test]
fn boot_rejects_stateful_routes_with_the_wrong_checked_shape() {
    let project = project();
    let mut wrong_transition = ROUTES;
    wrong_transition[0].operation = DomainOperation::SnapshotList;
    assert!(matches!(
        DomainGateway::boot_manifest(&project, &wrong_transition, CodecLimits::default()),
        Err(BootError::SignatureMismatch)
    ));

    let mut wrong_list = ROUTES;
    wrong_list[1].operation = DomainOperation::Transition;
    assert!(matches!(
        DomainGateway::boot_manifest(&project, &wrong_list, CodecLimits::default()),
        Err(BootError::SignatureMismatch)
    ));
}

#[cfg(feature = "local-http")]
#[test]
fn host_identity_probe_denies_before_checked_domain_dispatch() {
    use absoluta_server::local_security::{
        AccessDenied, Decision, FixtureIdentity, FixtureOperation, FixturePolicy, FixturePrincipal,
        Rule,
    };

    let project = project();
    let mut gateway = gateway(&project);
    let a = FixturePrincipal::from_host(FixtureIdentity::A);
    let b = FixturePrincipal::from_host(FixtureIdentity::B);
    let policy = FixturePolicy::from_rules(&[Rule {
        identity: FixtureIdentity::A,
        operation: FixtureOperation::Mutation,
        decision: Decision::Allow,
    }])
    .unwrap();
    let body = r#"[{"id":1,"nome":"caderno","quantidade":4}]"#;

    for principal in [None, Some(&b)] {
        assert_eq!(
            policy.run_if_allowed(principal, FixtureOperation::Mutation, || {
                value(&mut gateway, "/produtos/criar", body)
            }),
            Err(AccessDenied)
        );
        assert_eq!(list(&mut gateway), "[]");
    }
    assert_eq!(
        policy.run_if_allowed(Some(&a), FixtureOperation::Mutation, || {
            value(&mut gateway, "/produtos/criar", body)
        }),
        Ok(r#"{"ok":[{"id":1,"nome":"caderno","quantidade":4}]}"#.to_owned())
    );
    assert_eq!(list(&mut gateway), body);

    // This probe tests a host-owned call site, not an HTTP route, resource
    // ownership or isolation between principals. The list above is a direct
    // host inspection of the synthetic snapshot, outside the probe decision.
}

#[cfg(feature = "local-http")]
mod scoped_security {
    use super::*;
    use absoluta_core::backend_project::ProjectError;
    use absoluta_server::local_security::scoped::{
        CatalogScope, RouteGrant, ScopeBinding, ScopedBootError, ScopedDispatchError,
        ScopedMemoryGateway, ScopedPolicyError,
    };
    use absoluta_server::local_security::{
        AccessDenied, Decision, FixtureIdentity, FixturePrincipal,
    };

    const BINDINGS: [ScopeBinding; 3] = [
        ScopeBinding {
            identity: FixtureIdentity::A,
            scope: CatalogScope::A,
        },
        ScopeBinding {
            identity: FixtureIdentity::B,
            scope: CatalogScope::B,
        },
        ScopeBinding {
            identity: FixtureIdentity::C,
            scope: CatalogScope::A,
        },
    ];

    const A_LIST: RouteGrant<'static> = RouteGrant {
        identity: FixtureIdentity::A,
        scope: CatalogScope::A,
        path: "/produtos/listar",
        decision: Decision::Allow,
    };
    const A_CREATE: RouteGrant<'static> = RouteGrant {
        path: "/produtos/criar",
        ..A_LIST
    };
    const A_DELETE: RouteGrant<'static> = RouteGrant {
        path: "/produtos/excluir",
        ..A_LIST
    };
    const B_LIST: RouteGrant<'static> = RouteGrant {
        identity: FixtureIdentity::B,
        scope: CatalogScope::B,
        ..A_LIST
    };
    const B_CREATE: RouteGrant<'static> = RouteGrant {
        path: "/produtos/criar",
        ..B_LIST
    };
    const B_DELETE: RouteGrant<'static> = RouteGrant {
        path: "/produtos/excluir",
        ..B_LIST
    };
    const C_LIST: RouteGrant<'static> = RouteGrant {
        identity: FixtureIdentity::C,
        ..A_LIST
    };
    const C_DELETE_DENIED: RouteGrant<'static> = RouteGrant {
        path: "/produtos/excluir",
        decision: Decision::Deny,
        ..C_LIST
    };
    const DENIED: ScopedDispatchError = ScopedDispatchError::Denied(AccessDenied);

    fn boot<'a>(project: &'a ModuleProject, rules: &[RouteGrant<'_>]) -> ScopedMemoryGateway<'a> {
        ScopedMemoryGateway::boot(project, &ROUTES, CodecLimits::default(), &BINDINGS, rules)
            .unwrap()
    }

    fn call(
        gateway: &mut ScopedMemoryGateway<'_>,
        principal: Option<&FixturePrincipal>,
        path: &str,
        body: &str,
    ) -> Result<Reply, ScopedDispatchError> {
        gateway.dispatch(
            principal,
            Request {
                method: Method::Post,
                path,
                content_type: Some("application/json"),
                body: body.as_bytes(),
            },
            &CancellationToken::new(),
            Instant::now() + Duration::from_secs(60),
        )
    }

    fn listed(gateway: &mut ScopedMemoryGateway<'_>, principal: &FixturePrincipal) -> String {
        let Reply::Value(bytes) = call(gateway, Some(principal), "/produtos/listar", "[]").unwrap()
        else {
            panic!("unexpected health reply");
        };
        String::from_utf8(bytes).unwrap()
    }

    #[test]
    fn absent_identity_unbound_identity_and_absent_rule_deny_before_decode() {
        let project = project();
        let a = FixturePrincipal::from_host(FixtureIdentity::A);
        let b = FixturePrincipal::from_host(FixtureIdentity::B);
        let c = FixturePrincipal::from_host(FixtureIdentity::C);
        let mut gateway = ScopedMemoryGateway::boot(
            &project,
            &ROUTES,
            CodecLimits::default(),
            &BINDINGS[..2],
            &[A_LIST],
        )
        .unwrap();
        for principal in [None, Some(&b), Some(&c)] {
            assert_eq!(
                call(&mut gateway, principal, "/produtos/listar", "not-json"),
                Err(DENIED)
            );
        }
        assert_eq!(
            call(&mut gateway, Some(&a), "/produtos/criar", "not-json"),
            Err(DENIED)
        );
        assert_eq!(listed(&mut gateway, &a), "[]");
    }

    #[test]
    fn exact_route_and_method_are_authorized_not_a_caller_selected_label() {
        let project = project();
        let a = FixturePrincipal::from_host(FixtureIdentity::A);
        let mut gateway = boot(&project, &[A_LIST, A_CREATE]);
        let body = r#"[{"id":1,"nome":"caderno","quantidade":4}]"#;
        assert!(call(&mut gateway, Some(&a), "/produtos/criar", body).is_ok());
        for (path, input) in [
            ("/produtos/excluir", "[1]"),
            ("/produtos/atualizar", body),
            ("/produtos/criar?scope=B", body),
            ("/produtos/criar/", body),
            ("/health", ""),
            ("/not-registered", body),
        ] {
            assert_eq!(call(&mut gateway, Some(&a), path, input), Err(DENIED));
            assert_eq!(listed(&mut gateway, &a), body);
        }
        assert_eq!(
            gateway.dispatch(
                Some(&a),
                Request {
                    method: Method::Get,
                    path: "/produtos/listar",
                    content_type: Some("application/json"),
                    body: b"[]",
                },
                &CancellationToken::new(),
                Instant::now() + Duration::from_secs(60)
            ),
            Err(DENIED)
        );
        assert_eq!(listed(&mut gateway, &a), body);
    }

    #[test]
    fn resource_membership_is_immutable_and_same_ids_are_isolated() {
        let project = project();
        let a = FixturePrincipal::from_host(FixtureIdentity::A);
        let b = FixturePrincipal::from_host(FixtureIdentity::B);
        let c = FixturePrincipal::from_host(FixtureIdentity::C);
        let mut gateway = boot(
            &project,
            &[
                A_LIST,
                A_CREATE,
                A_DELETE,
                B_LIST,
                B_CREATE,
                B_DELETE,
                C_LIST,
                C_DELETE_DENIED,
            ],
        );
        let body_a = r#"[{"id":1,"nome":"A","quantidade":4}]"#;
        let body_b = r#"[{"id":1,"nome":"B","quantidade":8}]"#;
        assert!(call(&mut gateway, Some(&a), "/produtos/criar", body_a).is_ok());
        assert_eq!(listed(&mut gateway, &b), "[]");
        assert_eq!(
            call(&mut gateway, Some(&b), "/produtos/excluir", "[1]"),
            Ok(Reply::Value(
                br#"{"fail":"produto nao encontrado"}"#.to_vec()
            ))
        );
        assert!(call(&mut gateway, Some(&b), "/produtos/criar", body_b).is_ok());
        assert_eq!(listed(&mut gateway, &a), body_a);
        assert_eq!(listed(&mut gateway, &c), body_a);
        assert_eq!(listed(&mut gateway, &b), body_b);
        assert_eq!(
            call(&mut gateway, Some(&c), "/produtos/excluir", "[1]"),
            Err(DENIED)
        );
        assert_eq!(
            call(
                &mut gateway,
                Some(&b),
                "/produtos/criar",
                r#"[{"id":2,"nome":"bogus","quantidade":1,"scope":"A"}]"#
            ),
            Err(ScopedDispatchError::Domain(DispatchError::InvalidInput))
        );
        assert_eq!(listed(&mut gateway, &a), body_a);
        assert_eq!(listed(&mut gateway, &b), body_b);
        assert!(call(&mut gateway, Some(&b), "/produtos/excluir", "[1]").is_ok());
        assert_eq!(listed(&mut gateway, &a), body_a);
        assert_eq!(listed(&mut gateway, &b), "[]");
    }

    #[test]
    fn invalid_policy_or_manifest_never_boots_an_owner() {
        let project = project();
        let invalid = [
            (
                RouteGrant {
                    scope: CatalogScope::B,
                    ..A_LIST
                },
                ScopedPolicyError::WrongScope,
            ),
            (
                RouteGrant {
                    path: "/not-registered",
                    ..A_LIST
                },
                ScopedPolicyError::UnknownRoute,
            ),
        ];
        for (rule, expected) in invalid {
            assert!(matches!(
                ScopedMemoryGateway::boot(
                    &project,
                    &ROUTES,
                    CodecLimits::default(),
                    &BINDINGS,
                    &[rule]
                ),
                Err(ScopedBootError::Policy(error)) if error == expected
            ));
        }
        let conflict = RouteGrant {
            decision: Decision::Deny,
            ..A_LIST
        };
        for rules in [[A_LIST, A_LIST], [A_LIST, conflict], [conflict, A_LIST]] {
            assert!(matches!(
                ScopedMemoryGateway::boot(
                    &project,
                    &ROUTES,
                    CodecLimits::default(),
                    &BINDINGS,
                    &rules
                ),
                Err(ScopedBootError::Policy(ScopedPolicyError::DuplicateRule))
            ));
        }
        assert!(matches!(
            ScopedMemoryGateway::boot(
                &project,
                &ROUTES,
                CodecLimits::default(),
                &[BINDINGS[0], BINDINGS[0]],
                &[A_LIST]
            ),
            Err(ScopedBootError::Policy(ScopedPolicyError::DuplicateBinding))
        ));
        assert!(matches!(
            ScopedMemoryGateway::boot(
                &project,
                &ROUTES,
                CodecLimits::default(),
                &[BINDINGS[0]; 4],
                &[A_LIST]
            ),
            Err(ScopedBootError::Policy(ScopedPolicyError::TooManyBindings))
        ));
        assert!(matches!(
            ScopedMemoryGateway::boot(
                &project,
                &ROUTES,
                CodecLimits::default(),
                &BINDINGS,
                &[A_LIST; 49]
            ),
            Err(ScopedBootError::Policy(ScopedPolicyError::TooManyRules))
        ));
        let stateless = DomainManifestRoute {
            operation: DomainOperation::Stateless,
            ..ROUTES[1]
        };
        assert!(matches!(
            ScopedMemoryGateway::boot(
                &project,
                &[stateless],
                CodecLimits::default(),
                &BINDINGS,
                &[A_LIST]
            ),
            Err(ScopedBootError::Policy(
                ScopedPolicyError::UnsupportedManifest
            ))
        ));
    }

    #[test]
    fn allowed_operation_does_not_grant_effects_or_accept_scope_or_capabilities_in_json() {
        let project = project();
        let a = FixturePrincipal::from_host(FixtureIdentity::A);
        let mut gateway = boot(&project, &[A_LIST, A_CREATE]);
        for body in [
            r#"[{"id":1,"nome":"p","quantidade":1,"capabilities":["file.read"]}]"#,
            r#"[{"id":1,"nome":"p","quantidade":1,"credential":"fixture-marker"}]"#,
            r#"[{"id":1,"nome":"p","quantidade":1,"scope":"B"}]"#,
        ] {
            assert_eq!(
                call(&mut gateway, Some(&a), "/produtos/criar", body),
                Err(ScopedDispatchError::Domain(DispatchError::InvalidInput))
            );
            assert_eq!(listed(&mut gateway, &a), "[]");
        }
        let normalized = SOURCE.replace("\r\n", "\n");
        let effectful = normalized.replace(
            "pub fn listar(list Produto produtos) -> list Produto:\n    return produtos",
            concat!(
                "pub fn listar(list Produto produtos) -> list Produto:\n",
                "    show len(produtos)\n",
                "    return produtos"
            ),
        );
        assert_ne!(effectful, normalized);
        let exports: Vec<_> = ROUTES.iter().map(|route| route.root).collect();
        assert!(matches!(
            ModuleProject::load_with("estoque", &exports, |name, limit| {
                (name == "estoque.abs" && effectful.len() <= limit)
                    .then(|| effectful.as_bytes().to_vec())
            }),
            Err(ProjectError::InvalidExport { .. })
        ));
    }

    #[test]
    fn authorised_work_keeps_original_control_and_response_boundaries() {
        let project = project();
        let a = FixturePrincipal::from_host(FixtureIdentity::A);
        let mut gateway = boot(&project, &[A_LIST, A_CREATE]);
        let body = br#"[{"id":1,"nome":"p","quantidade":1}]"#;
        let request = || Request {
            method: Method::Post,
            path: "/produtos/criar",
            content_type: Some("application/json"),
            body,
        };
        let cancelled = CancellationToken::new();
        cancelled.cancel();
        assert_eq!(
            gateway.dispatch(
                Some(&a),
                request(),
                &cancelled,
                Instant::now() + Duration::from_secs(60)
            ),
            Err(ScopedDispatchError::Domain(DispatchError::Control(
                ControlExit::Cancelled
            )))
        );
        assert_eq!(
            gateway.dispatch(
                Some(&a),
                request(),
                &CancellationToken::new(),
                Instant::now() - Duration::from_secs(1)
            ),
            Err(ScopedDispatchError::Domain(DispatchError::Control(
                ControlExit::DeadlineExceeded
            )))
        );
        assert_eq!(listed(&mut gateway, &a), "[]");
        gateway.stop();
        assert_eq!(
            call(&mut gateway, Some(&a), "/produtos/listar", "[]"),
            Err(ScopedDispatchError::Domain(DispatchError::NotReady))
        );
    }

    #[test]
    fn every_identity_and_route_combination_is_explicit_and_fail_closed() {
        let project = project();
        let a = FixturePrincipal::from_host(FixtureIdentity::A);
        let b = FixturePrincipal::from_host(FixtureIdentity::B);
        let c = FixturePrincipal::from_host(FixtureIdentity::C);
        let mut gateway = boot(
            &project,
            &[A_CREATE, A_LIST, B_LIST, B_DELETE, C_LIST, C_DELETE_DENIED],
        );
        // Order mirrors ROUTES: create, list, update, delete. Invalid JSON is
        // observable only after an explicit allow; no request can mutate.
        for (principal, allowed) in [
            (None, [false, false, false, false]),
            (Some(&a), [true, true, false, false]),
            (Some(&b), [false, true, false, true]),
            (Some(&c), [false, true, false, false]),
        ] {
            for (route, allow) in ROUTES.iter().zip(allowed) {
                let expected = if allow {
                    ScopedDispatchError::Domain(DispatchError::InvalidInput)
                } else {
                    DENIED
                };
                assert_eq!(
                    call(&mut gateway, principal, route.path, "not-json"),
                    Err(expected)
                );
                let cancelled = CancellationToken::new();
                cancelled.cancel();
                assert_eq!(
                    gateway.dispatch(
                        principal,
                        Request {
                            method: Method::Get,
                            path: route.path,
                            content_type: Some("application/json"),
                            body: b"not-json",
                        },
                        &cancelled,
                        Instant::now() - Duration::from_secs(1),
                    ),
                    Err(DENIED)
                );
            }
        }
        for principal in [&a, &b, &c] {
            assert_eq!(listed(&mut gateway, principal), "[]");
        }
        let mut empty = boot(&project, &[]);
        for principal in [None, Some(&a), Some(&b), Some(&c)] {
            for route in &ROUTES {
                assert_eq!(
                    call(&mut empty, principal, route.path, "not-json"),
                    Err(DENIED)
                );
            }
        }
    }

    #[test]
    fn ambiguous_or_invalid_manifest_is_rejected_before_owner_creation() {
        let project = project();
        let original = ROUTES[0];
        let health = DomainManifestRoute {
            path: "/health",
            ..original
        };
        let query = DomainManifestRoute {
            path: "/produtos/criar?scope=B",
            ..original
        };
        for manifest in [
            &[][..],
            &[original; 17][..],
            &[original, original][..],
            &[health][..],
            &[query][..],
        ] {
            assert!(matches!(
                ScopedMemoryGateway::boot(
                    &project,
                    manifest,
                    CodecLimits::default(),
                    &BINDINGS,
                    &[]
                ),
                Err(ScopedBootError::Policy(
                    ScopedPolicyError::UnsupportedManifest
                ))
            ));
        }
    }
}
