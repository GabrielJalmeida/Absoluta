use super::*;
use absoluta_postgres_port::{CheckOutcome, PortCounters};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::time::timeout;

use crate::local_security::scoped::{
    CatalogScope, RouteGrant, ScopeBinding, ScopedDispatchError, ScopedPersistentGateway,
};
use crate::local_security::{AccessDenied, Decision, FixtureIdentity, FixturePrincipal};

struct Service {
    addr: SocketAddr,
    stop: oneshot::Sender<()>,
    task: tokio::task::JoinHandle<io::Result<()>>,
}

impl Service {
    async fn start(worker: PathBuf, config: FixtureConfig, scope: FixtureScope) -> Self {
        let (ready, address) = oneshot::channel();
        let (stop, shutdown) = oneshot::channel();
        let task = tokio::spawn(serve_persistent_fixture(
            ready, shutdown, worker, config, scope,
        ));
        let addr = timeout(Duration::from_secs(5), address)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(addr.ip(), Ipv4Addr::LOCALHOST);
        Self { addr, stop, task }
    }

    async fn stop(self) {
        self.stop.send(()).unwrap();
        timeout(Duration::from_secs(10), self.task)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
    }

    async fn rpc(&self, path: &str, body: &str, status: u16) -> Value {
        request(self.addr, "POST", path, body, "", status).await
    }

    async fn health(&self, status: u16) -> Value {
        request(self.addr, "GET", HEALTH_PATH, "", "", status).await
    }
}

async fn request(
    addr: SocketAddr,
    method: &str,
    path: &str,
    body: &str,
    extra: &str,
    status: u16,
) -> Value {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    let raw = format!(
        "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n{extra}\r\n{body}",
        body.len()
    );
    stream.write_all(raw.as_bytes()).await.unwrap();
    let mut response = String::new();
    timeout(Duration::from_secs(8), stream.read_to_string(&mut response))
        .await
        .unwrap()
        .unwrap();
    let (head, body) = response.split_once("\r\n\r\n").unwrap();
    assert!(head.starts_with(&format!("HTTP/1.1 {status} ")), "{head}");
    let headers = head.to_ascii_lowercase();
    assert!(headers.contains("\r\ncontent-type: application/json"));
    assert!(headers.contains("\r\ncache-control: no-store"));
    assert!(headers.contains("\r\nx-content-type-options: nosniff"));
    assert!(headers.contains("\r\nreferrer-policy: no-referrer"));
    serde_json::from_str(body).unwrap()
}

fn config(port: u16) -> FixtureConfig {
    FixtureConfig::new(port, "synthetic-http-fixture".to_owned()).unwrap()
}

fn worker_path() -> PathBuf {
    PathBuf::from(std::env::var_os("ABS_PG_HOST_WORKER").expect("trusted worker path required"))
}

fn real_config() -> FixtureConfig {
    FixtureConfig::from_fixture_env().unwrap()
}

fn initial_a() -> Value {
    json!([{"id":i64::MAX,"nome":"A\0","quantidade":i64::MAX}])
}

#[test]
fn preflight_uncertainty_is_never_a_domain_failure_or_a_retry_signal() {
    for reason in [
        TransactionFailure::UnconfirmedResolution,
        TransactionFailure::Connection(CheckOutcome::DeadlineExceeded),
        TransactionFailure::Connection(CheckOutcome::CleanupUnconfirmed),
    ] {
        assert_eq!(
            transport_error(PersistentDispatchError::Write(
                ProductTransitionError::CommitUnknown(reason)
            )),
            DispatchError::Internal
        );
    }
    assert_eq!(
        transport_error(PersistentDispatchError::Write(
            ProductTransitionError::WritesBlocked
        )),
        DispatchError::NotReady
    );
    assert_eq!(
        transport_error(PersistentDispatchError::Read(ProductReadError::Control(
            ControlExit::DeadlineExceeded
        ))),
        DispatchError::Control(ControlExit::DeadlineExceeded)
    );
}

#[tokio::test]
async fn preflight_relative_worker_never_publishes_address() {
    let (ready, address) = oneshot::channel();
    let (_stop, shutdown) = oneshot::channel();
    assert!(
        serve_persistent_fixture(
            ready,
            shutdown,
            PathBuf::from("relative-worker"),
            config(1),
            FixtureScope::A
        )
        .await
        .is_err()
    );
    assert!(address.await.is_err());
}

#[tokio::test]
async fn preflight_only_persistent_routes_and_no_memory_fallback() {
    // A real executable is a file, so a child path beneath it cannot spawn.
    let absent = std::env::current_exe().unwrap().join("not-a-worker");
    let service = Service::start(absent, config(1), FixtureScope::A).await;
    assert_eq!(
        service.rpc("/produto", "[]", 404).await,
        json!({"error":"route"})
    );
    assert_eq!(
        service.rpc("/produtos/listar?scope=B", "[]", 404).await,
        json!({"error":"route"})
    );
    assert_eq!(
        service.rpc("/produtos/listar", "[1]", 400).await,
        json!({"error":"input"})
    );
    assert_eq!(
        service
            .rpc(
                "/produtos/criar",
                r#"[{"id":1,"nome":"p","quantidade":1,"scope":2}]"#,
                400
            )
            .await,
        json!({"error":"input"})
    );
    assert_eq!(
        request(
            service.addr,
            "POST",
            "/produtos/listar",
            "[]",
            "Origin: http://example.invalid\r\n",
            400
        )
        .await,
        json!({"error":"local-only"})
    );
    assert_eq!(
        request(service.addr, "GET", "/produtos/listar", "", "", 405).await,
        json!({"error":"method"})
    );
    assert_eq!(service.health(503).await, json!({"error":"not-ready"}));
    let unavailable = json!({"error":"not-ready"});
    assert_eq!(
        service.rpc("/produtos/listar", "[]", 503).await,
        unavailable
    );
    assert_eq!(
        service
            .rpc(
                "/produtos/criar",
                r#"[{"id":1,"nome":"p","quantidade":1}]"#,
                503
            )
            .await,
        unavailable
    );
    service.stop().await;
}

#[tokio::test]
#[ignore = "requires trusted separately built PostgreSQL worker"]
async fn synthetic_health_uses_exclusive_worker_and_original_deadline() {
    let peer = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let service = Service::start(
        worker_path(),
        config(peer.local_addr().unwrap().port()),
        FixtureScope::A,
    )
    .await;
    let addr = service.addr;
    let health = tokio::spawn(async move { request(addr, "GET", HEALTH_PATH, "", "", 504).await });
    let (socket, _) = timeout(Duration::from_secs(5), peer.accept())
        .await
        .unwrap()
        .unwrap();
    // The real worker is blocked waiting for the synthetic PG peer.
    // A second invocation must not spawn another child or wait in a queue.
    assert_eq!(
        service.rpc("/produtos/listar", "[]", 503).await,
        json!({"error":"busy"})
    );
    assert_eq!(health.await.unwrap(), json!({"error":"deadline"}));
    drop(socket);
    assert!(
        timeout(Duration::from_millis(100), peer.accept())
            .await
            .is_err()
    );
    service.stop().await;
}

#[tokio::test]
#[ignore = "requires disposable PostgreSQL fixture with controlled bridge seed"]
async fn real_crud_through_loopback_http_and_separate_host_owners() {
    let a = Service::start(worker_path(), real_config(), FixtureScope::A).await;
    assert_eq!(a.health(200).await, json!({"status":"ok"}));
    assert_eq!(a.rpc("/produtos/listar", "[]", 200).await, initial_a());
    let create = r#"[{"id":7101,"nome":"ação\u0000🚀","quantidade":3}]"#;
    let created = json!([{"id":i64::MAX,"nome":"A\0","quantidade":i64::MAX},{"id":7101,"nome":"ação\0🚀","quantidade":3}]);
    assert_eq!(
        a.rpc("/produtos/criar", create, 200).await,
        json!({"ok":created})
    );
    assert_eq!(
        a.rpc("/produtos/criar", create, 200).await,
        json!({"fail":"produto duplicado"})
    );
    assert_eq!(a.rpc("/produtos/listar", "[]", 200).await, created);
    a.stop().await;

    let b = Service::start(worker_path(), real_config(), FixtureScope::B).await;
    assert_eq!(
        b.rpc("/produtos/listar", "[]", 200).await,
        json!([{"id":i64::MAX,"nome":"B","quantidade":2}])
    );
    b.stop().await;
    let a = Service::start(worker_path(), real_config(), FixtureScope::A).await;
    assert_eq!(a.rpc("/produtos/listar", "[]", 200).await, created);
    let updated = a
        .rpc(
            "/produtos/atualizar",
            r#"[{"id":7101,"nome":"novo","quantidade":7}]"#,
            200,
        )
        .await;
    assert_eq!(
        updated["ok"][1],
        json!({"id":7101,"nome":"novo","quantidade":7})
    );
    assert_eq!(
        a.rpc("/produtos/excluir", "[7101]", 200).await,
        json!({"ok":initial_a()})
    );
    assert_eq!(
        a.rpc("/produtos/excluir", "[7101]", 200).await,
        json!({"fail":"produto nao encontrado"})
    );
    assert_eq!(a.rpc("/produtos/listar", "[]", 200).await, initial_a());
    a.stop().await;
}

#[tokio::test]
#[ignore = "requires disposable PostgreSQL and dedicated commit-loss test worker"]
async fn real_lost_commit_response_is_redacted_and_writes_stay_blocked() {
    let fault = PathBuf::from(
        std::env::var_os("ABS_PG_HOST_TX_LOSS_WORKER").expect("commit-loss test worker"),
    );
    let a = Service::start(fault, real_config(), FixtureScope::A).await;
    let create = r#"[{"id":7102,"nome":"lost","quantidade":9}]"#;
    assert_eq!(
        a.rpc("/produtos/criar", create, 500).await,
        json!({"error":"internal"})
    );
    assert_eq!(a.health(503).await, json!({"error":"not-ready"}));
    assert_eq!(
        a.rpc("/produtos/excluir", "[7102]", 503).await,
        json!({"error":"not-ready"})
    );
    // Ordinary independent observer proves COMMIT really occurred.
    // No replay of create; explicitly remove the synthetic test row.
    let observer = Service::start(worker_path(), real_config(), FixtureScope::A).await;
    assert_eq!(
        observer.rpc("/produtos/listar", "[]", 200).await,
        json!([
            {"id":i64::MAX,"nome":"A\0","quantidade":i64::MAX},
            {"id":7102,"nome":"lost","quantidade":9}
        ])
    );
    assert_eq!(
        observer.rpc("/produtos/excluir", "[7102]", 200).await,
        json!({"ok":initial_a()})
    );
    observer.stop().await;
    a.stop().await;
}

#[tokio::test]
#[ignore = "requires disposable PostgreSQL fixture with controlled bridge seed"]
async fn real_two_http_owners_commit_without_lost_update_or_duplicate() {
    let a = Service::start(worker_path(), real_config(), FixtureScope::A).await;
    let b = Service::start(worker_path(), real_config(), FixtureScope::A).await;
    assert_eq!(a.rpc("/produtos/listar", "[]", 200).await, initial_a());

    // Independent listeners, threads and supervised database workers.
    // Both commands must complete; no replay after a failed response.
    let (first, second) = tokio::join!(
        a.rpc(
            "/produtos/criar",
            r#"[{"id":7201,"nome":"concorrente A","quantidade":2}]"#,
            200
        ),
        b.rpc(
            "/produtos/criar",
            r#"[{"id":7202,"nome":"concorrente B","quantidade":3}]"#,
            200
        )
    );
    assert!(first.get("ok").is_some());
    assert!(second.get("ok").is_some());
    let expected = [
        json!({"id":7201,"nome":"concorrente A","quantidade":2}),
        json!({"id":7202,"nome":"concorrente B","quantidade":3}),
    ];
    let listed = a.rpc("/produtos/listar", "[]", 200).await;
    let rows = listed.as_array().unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0], initial_a()[0]);
    assert!(expected.iter().all(|row| rows.contains(row)));

    // The same identity races through different owners. Because the
    // snapshot is read under the scope lock, only one creation may win.
    let duplicate = r#"[{"id":7203,"nome":"duplicado","quantidade":4}]"#;
    let (left, right) = tokio::join!(
        a.rpc("/produtos/criar", duplicate, 200),
        b.rpc("/produtos/criar", duplicate, 200)
    );
    assert_ne!(left.get("ok").is_some(), right.get("ok").is_some());
    let loser = if left.get("ok").is_some() {
        right
    } else {
        left
    };
    assert_eq!(loser, json!({"fail":"produto duplicado"}));
    let listed = b.rpc("/produtos/listar", "[]", 200).await;
    let rows = listed.as_array().unwrap();
    assert_eq!(rows.len(), 4);
    assert_eq!(rows.iter().filter(|row| row["id"] == 7203).count(), 1);
    assert!(expected.iter().all(|row| rows.contains(row)));

    let other = Service::start(worker_path(), real_config(), FixtureScope::B).await;
    assert_eq!(
        other.rpc("/produtos/listar", "[]", 200).await,
        json!([{"id":i64::MAX,"nome":"B","quantidade":2}])
    );
    other.stop().await;
    for id in [7201, 7202, 7203] {
        assert!(
            a.rpc("/produtos/excluir", &format!("[{id}]"), 200)
                .await
                .get("ok")
                .is_some()
        );
    }
    assert_eq!(b.rpc("/produtos/listar", "[]", 200).await, initial_a());
    a.stop().await;
    b.stop().await;
}

const SCOPED_BINDINGS: [ScopeBinding; 3] = [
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
const READ_A: RouteGrant<'static> = RouteGrant {
    identity: FixtureIdentity::A,
    scope: CatalogScope::A,
    path: "/produtos/listar",
    decision: Decision::Allow,
};
const WRITE_A: RouteGrant<'static> = RouteGrant {
    path: "/produtos/criar",
    ..READ_A
};
const DELETE_A: RouteGrant<'static> = RouteGrant {
    path: "/produtos/excluir",
    ..READ_A
};
const READ_B: RouteGrant<'static> = RouteGrant {
    identity: FixtureIdentity::B,
    scope: CatalogScope::B,
    ..READ_A
};
const WRITE_B: RouteGrant<'static> = RouteGrant {
    path: "/produtos/criar",
    ..READ_B
};
const DELETE_B: RouteGrant<'static> = RouteGrant {
    path: "/produtos/excluir",
    ..READ_B
};
const READ_C: RouteGrant<'static> = RouteGrant {
    identity: FixtureIdentity::C,
    ..READ_A
};
const SCOPED_RULES: [RouteGrant<'static>; 7] =
    [READ_A, WRITE_A, DELETE_A, READ_B, WRITE_B, DELETE_B, READ_C];

fn scoped_project() -> (
    ModuleProject,
    Vec<crate::domain::DomainManifestRoute<'static>>,
) {
    let routes: Vec<_> = crate::contract::candidate_routes()
        .into_iter()
        .copied()
        .collect();
    let exports: Vec<_> = routes.iter().map(|route| route.root).collect();
    let project = ModuleProject::load_with("estoque", &exports, |name, limit| {
        (name == "estoque.abs" && DOMAIN_FIXTURE.len() <= limit)
            .then(|| DOMAIN_FIXTURE.as_bytes().to_vec())
    })
    .unwrap();
    (project, routes)
}

fn scoped_call(
    gateway: &mut ScopedPersistentGateway<'_>,
    principal: Option<&FixturePrincipal>,
    path: &str,
    body: &str,
) -> Result<Value, ScopedDispatchError> {
    match gateway.dispatch(
        principal,
        Request {
            method: Method::Post,
            path,
            content_type: Some("application/json"),
            body: body.as_bytes(),
        },
        &CancellationToken::new(),
        Instant::now() + Duration::from_secs(10),
    )? {
        Reply::Value(bytes) => Ok(serde_json::from_slice(&bytes).unwrap()),
        Reply::Healthy => panic!("unexpected health reply"),
    }
}

#[test]
fn preflight_scoped_denial_never_starts_either_worker_or_falls_back() {
    let (project, routes) = scoped_project();
    let absent = std::env::current_exe().unwrap().join("not-a-worker");
    let mut gateway = ScopedPersistentGateway::boot(
        &project,
        &routes,
        CodecLimits::default(),
        &SCOPED_BINDINGS,
        &SCOPED_RULES,
        absent,
        [config(1), config(1)],
    )
    .unwrap();
    let a = FixturePrincipal::from_host(FixtureIdentity::A);
    let c = FixturePrincipal::from_host(FixtureIdentity::C);
    for (principal, path, body) in [
        (None, "/produtos/listar", "[]"),
        (Some(&c), "/produtos/criar", "invalid"),
        (Some(&a), "/produtos/excluir?scope=B", "[1]"),
        (Some(&a), "/health", ""),
    ] {
        assert_eq!(
            scoped_call(&mut gateway, principal, path, body),
            Err(ScopedDispatchError::Denied(AccessDenied))
        );
        for scope in [CatalogScope::A, CatalogScope::B] {
            assert_eq!(gateway.scope_counters(scope), PortCounters::default());
        }
    }
    assert!(matches!(
        scoped_call(&mut gateway, Some(&a), "/produtos/listar", "[]"),
        Err(ScopedDispatchError::Persistent(_))
    ));
    assert_eq!(
        gateway.scope_counters(CatalogScope::B),
        PortCounters::default()
    );
    assert!(gateway.try_stop());
}

#[test]
#[ignore = "requires disposable PostgreSQL fixture with controlled bridge seed"]
fn real_scoped_principals_bind_to_fixed_persistent_owners() {
    let (project, routes) = scoped_project();
    let mut gateway = ScopedPersistentGateway::boot(
        &project,
        &routes,
        CodecLimits::default(),
        &SCOPED_BINDINGS,
        &SCOPED_RULES,
        worker_path(),
        [real_config(), real_config()],
    )
    .unwrap();
    let a = FixturePrincipal::from_host(FixtureIdentity::A);
    let b = FixturePrincipal::from_host(FixtureIdentity::B);
    let c = FixturePrincipal::from_host(FixtureIdentity::C);
    let initial_b = json!([{"id":i64::MAX,"nome":"B","quantidade":2}]);
    assert_eq!(
        scoped_call(&mut gateway, Some(&a), "/produtos/listar", "[]").unwrap(),
        initial_a()
    );
    assert_eq!(
        scoped_call(&mut gateway, Some(&b), "/produtos/listar", "[]").unwrap(),
        initial_b
    );

    let created_a = scoped_call(
        &mut gateway,
        Some(&a),
        "/produtos/criar",
        r#"[{"id":7301,"nome":"scoped-A","quantidade":4}]"#,
    )
    .unwrap();
    let list_a = json!([
        initial_a()[0],
        {"id":7301,"nome":"scoped-A","quantidade":4}
    ]);
    assert_eq!(created_a, json!({"ok":list_a}));
    assert_eq!(
        scoped_call(&mut gateway, Some(&b), "/produtos/excluir", "[7301]").unwrap(),
        json!({"fail":"produto nao encontrado"})
    );
    assert_eq!(
        scoped_call(&mut gateway, Some(&b), "/produtos/listar", "[]").unwrap(),
        initial_b
    );
    assert_eq!(
        scoped_call(
            &mut gateway,
            Some(&b),
            "/produtos/criar",
            r#"[{"id":7301,"nome":"scoped-B","quantidade":9}]"#
        )
        .unwrap(),
        json!({"ok":[initial_b[0],{"id":7301,"nome":"scoped-B","quantidade":9}]})
    );
    let list_b = json!([initial_b[0],{"id":7301,"nome":"scoped-B","quantidade":9}]);
    assert_eq!(
        scoped_call(&mut gateway, Some(&c), "/produtos/listar", "[]").unwrap(),
        list_a
    );
    let before = [
        gateway.scope_counters(CatalogScope::A),
        gateway.scope_counters(CatalogScope::B),
    ];
    for (principal, path, body) in [
        (None, "/produtos/listar", "[]"),
        (Some(&c), "/produtos/excluir", "[7301]"),
        (Some(&b), "/produtos/excluir?scope=A", "[7301]"),
    ] {
        assert_eq!(
            scoped_call(&mut gateway, principal, path, body),
            Err(ScopedDispatchError::Denied(AccessDenied))
        );
    }
    assert_eq!(
        [
            gateway.scope_counters(CatalogScope::A),
            gateway.scope_counters(CatalogScope::B)
        ],
        before
    );
    assert_eq!(
        scoped_call(&mut gateway, Some(&a), "/produtos/listar", "[]").unwrap(),
        list_a
    );
    assert_eq!(
        scoped_call(&mut gateway, Some(&b), "/produtos/listar", "[]").unwrap(),
        list_b
    );
    assert_eq!(
        scoped_call(&mut gateway, Some(&b), "/produtos/excluir", "[7301]").unwrap(),
        json!({"ok":initial_b})
    );
    assert_eq!(
        scoped_call(&mut gateway, Some(&a), "/produtos/listar", "[]").unwrap(),
        list_a
    );
    assert_eq!(
        scoped_call(&mut gateway, Some(&a), "/produtos/excluir", "[7301]").unwrap(),
        json!({"ok":initial_a()})
    );
    assert_eq!(
        scoped_call(&mut gateway, Some(&b), "/produtos/listar", "[]").unwrap(),
        initial_b
    );
    assert!(gateway.try_stop());
}

#[test]
fn preflight_scoped_allowed_invalid_inputs_do_not_start_either_worker() {
    use crate::postgres_probe::{PersistentDispatchError, ProductTransitionError};

    let (project, routes) = scoped_project();
    let absent = std::env::current_exe().unwrap().join("not-a-worker");
    let codec = CodecLimits {
        max_request_bytes: 128,
        ..CodecLimits::default()
    };
    let mut gateway = ScopedPersistentGateway::boot(
        &project,
        &routes,
        codec,
        &SCOPED_BINDINGS,
        &SCOPED_RULES,
        absent,
        [config(1), config(1)],
    )
    .unwrap();
    let a = FixturePrincipal::from_host(FixtureIdentity::A);
    let b = FixturePrincipal::from_host(FixtureIdentity::B);
    let oversized = " ".repeat(129);
    for principal in [&a, &b] {
        for (path, media, body, error) in [
            (
                "/produtos/listar",
                Some("text/plain"),
                "[]",
                DispatchError::UnsupportedMediaType,
            ),
            (
                "/produtos/criar",
                None,
                "[]",
                DispatchError::UnsupportedMediaType,
            ),
            (
                "/produtos/listar",
                Some("application/json"),
                oversized.as_str(),
                DispatchError::RequestTooLarge,
            ),
            (
                "/produtos/criar",
                Some("application/json"),
                r#"[{"id":7,"nome":"p","quantidade":1,"scope":"B"}]"#,
                DispatchError::InvalidInput,
            ),
            (
                "/produtos/listar",
                Some("application/json"),
                "[1]",
                DispatchError::InvalidInput,
            ),
        ] {
            let expected = if path == "/produtos/criar" {
                PersistentDispatchError::Write(ProductTransitionError::Gateway(error))
            } else {
                PersistentDispatchError::Gateway(error)
            };
            assert_eq!(
                gateway.dispatch(
                    Some(principal),
                    Request {
                        method: Method::Post,
                        path,
                        content_type: media,
                        body: body.as_bytes(),
                    },
                    &CancellationToken::new(),
                    Instant::now() + Duration::from_secs(10)
                ),
                Err(ScopedDispatchError::Persistent(expected))
            );
            for scope in [CatalogScope::A, CatalogScope::B] {
                assert_eq!(gateway.scope_counters(scope), PortCounters::default());
            }
        }
        let cancelled = CancellationToken::new();
        cancelled.cancel();
        assert_eq!(
            gateway.dispatch(
                Some(principal),
                Request {
                    method: Method::Post,
                    path: "/produtos/listar",
                    content_type: Some("application/json"),
                    body: b"[]",
                },
                &cancelled,
                Instant::now() + Duration::from_secs(10)
            ),
            Err(ScopedDispatchError::Persistent(
                PersistentDispatchError::Gateway(DispatchError::Control(ControlExit::Cancelled))
            ))
        );
        for scope in [CatalogScope::A, CatalogScope::B] {
            assert_eq!(gateway.scope_counters(scope), PortCounters::default());
        }
    }
    assert!(gateway.try_stop());
}

fn pg_profile_ns(start: Instant) -> u64 {
    u64::try_from(start.elapsed().as_nanos()).expect("bounded fixture duration")
}

fn pg_profile_series(samples: &[u64]) -> Value {
    assert!(!samples.is_empty());
    let mut ordered = samples.to_vec();
    ordered.sort_unstable();
    let rank = |percent: usize| ordered[(ordered.len() * percent).div_ceil(100) - 1];
    json!({
        "count": samples.len(),
        "min_ns": ordered[0],
        "p50_ns": rank(50),
        "p95_ns": rank(95),
        "max_ns": ordered[ordered.len() - 1],
        "samples_ns": samples,
    })
}

async fn pg_profile_rpc(service: &Service, path: &str, body: &str, status: u16) -> (Value, u64) {
    let start = Instant::now();
    let response = service.rpc(path, body, status).await;
    (response, pg_profile_ns(start))
}

async fn pg_profile_health(service: &Service, status: u16) -> (Value, u64) {
    let start = Instant::now();
    let response = service.health(status).await;
    (response, pg_profile_ns(start))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires disposable PostgreSQL fixture and dedicated commit-loss test worker"]
async fn f6g_postgres_http_profile() {
    // Only the existing operator-selected synthetic fixture is used.
    // Published address measures host boot, not database readiness.
    let start = Instant::now();
    let a = Service::start(worker_path(), real_config(), FixtureScope::A).await;
    let host_boot_ns = pg_profile_ns(start);
    let b = Service::start(worker_path(), real_config(), FixtureScope::B).await;
    let initial_b = json!([{"id":i64::MAX,"nome":"B","quantidade":2}]);
    assert_eq!(a.rpc("/produtos/listar", "[]", 200).await, initial_a());
    assert_eq!(b.rpc("/produtos/listar", "[]", 200).await, initial_b);
    let mut expected = initial_a();
    let row = json!({"id":7401,"nome":"perfil","quantidade":1});
    expected.as_array_mut().unwrap().push(row.clone());
    let body = json!([&row]).to_string();
    assert_eq!(
        a.rpc("/produtos/criar", &body, 200).await,
        json!({"ok":&expected})
    );
    for _ in 0..4 {
        assert_eq!(a.rpc("/produtos/listar", "[]", 200).await, expected);
        assert_eq!(a.health(200).await, json!({"status":"ok"}));
    }

    let mut reads = Vec::new();
    for _ in 0..16 {
        let (response, elapsed) = pg_profile_rpc(&a, "/produtos/listar", "[]", 200).await;
        assert_eq!(response, expected);
        reads.push(elapsed);
    }
    let mut health = Vec::new();
    for _ in 0..8 {
        let (response, elapsed) = pg_profile_health(&a, 200).await;
        assert_eq!(response, json!({"status":"ok"}));
        health.push(elapsed);
    }
    let mut updates = Vec::new();
    for quantity in 10..18 {
        let changed = json!({"id":7401,"nome":"perfil","quantidade":quantity});
        let body = json!([&changed]).to_string();
        expected[1] = changed;
        let (response, elapsed) = pg_profile_rpc(&a, "/produtos/atualizar", &body, 200).await;
        assert_eq!(response, json!({"ok":&expected}));
        updates.push(elapsed);
    }

    // Two independent owners, same scope, paired client-side concurrency.
    // No retries or proof of a particular database scheduler ordering.
    let other_a = Service::start(worker_path(), real_config(), FixtureScope::A).await;
    let mut concurrent = Vec::new();
    let mut added = Vec::new();
    for pair in 0..4 {
        let id = 7402 + pair * 2;
        let left_row = json!({"id":id,"nome":"par A","quantidade":2});
        let right_row = json!({"id":id+1,"nome":"par B","quantidade":3});
        let left_body = json!([&left_row]).to_string();
        let right_body = json!([&right_row]).to_string();
        let ((left, left_ns), (right, right_ns)) = tokio::join!(
            pg_profile_rpc(&a, "/produtos/criar", &left_body, 200),
            pg_profile_rpc(&other_a, "/produtos/criar", &right_body, 200),
        );
        assert!(left["ok"].as_array().unwrap().contains(&left_row));
        assert!(right["ok"].as_array().unwrap().contains(&right_row));
        concurrent.extend([left_ns, right_ns]);
        added.extend([left_row, right_row]);
    }
    let listed = other_a.rpc("/produtos/listar", "[]", 200).await;
    let rows = listed.as_array().unwrap();
    assert_eq!(rows.len(), 10);
    assert_eq!(&rows[..2], expected.as_array().unwrap().as_slice());
    assert!(added.iter().all(|row| rows.contains(row)));
    assert_eq!(b.rpc("/produtos/listar", "[]", 200).await, initial_b);
    for id in 7401..=7409 {
        assert!(
            a.rpc("/produtos/excluir", &format!("[{id}]"), 200)
                .await
                .get("ok")
                .is_some()
        );
    }
    assert_eq!(
        other_a.rpc("/produtos/listar", "[]", 200).await,
        initial_a()
    );
    other_a.stop().await;
    let start = Instant::now();
    a.stop().await;
    let host_shutdown_ns = pg_profile_ns(start);

    // Separate, pre-existing fault worker discards the response after the
    // actual commit. No replay of the ambiguous mutation.
    let fault_worker = PathBuf::from(
        std::env::var_os("ABS_PG_HOST_TX_LOSS_WORKER").expect("commit-loss test worker"),
    );
    let fault = Service::start(fault_worker, real_config(), FixtureScope::A).await;
    let fault_row = json!({"id":7410,"nome":"perfil perdido","quantidade":9});
    let body = json!([&fault_row]).to_string();
    let (response, lost_ns) = pg_profile_rpc(&fault, "/produtos/criar", &body, 500).await;
    assert_eq!(response, json!({"error":"internal"}));
    let (response, not_ready_ns) = pg_profile_health(&fault, 503).await;
    assert_eq!(response, json!({"error":"not-ready"}));
    let (response, blocked_ns) = pg_profile_rpc(&fault, "/produtos/excluir", "[7410]", 503).await;
    assert_eq!(response, json!({"error":"not-ready"}));

    // A fresh ordinary owner observes the actual commit once, and removes
    // only the synthetic test row. The quarantined owner stays blocked.
    let observer = Service::start(worker_path(), real_config(), FixtureScope::A).await;
    let (response, observe_ns) = pg_profile_rpc(&observer, "/produtos/listar", "[]", 200).await;
    let mut committed = initial_a();
    committed.as_array_mut().unwrap().push(fault_row);
    assert_eq!(response, committed);
    let (response, cleanup_ns) =
        pg_profile_rpc(&observer, "/produtos/excluir", "[7410]", 200).await;
    assert_eq!(response, json!({"ok":initial_a()}));
    assert_eq!(
        observer.rpc("/produtos/listar", "[]", 200).await,
        initial_a()
    );
    assert_eq!(b.rpc("/produtos/listar", "[]", 200).await, initial_b);
    assert_eq!(fault.health(503).await, json!({"error":"not-ready"}));
    observer.stop().await;
    fault.stop().await;
    b.stop().await;

    println!(
        "F6G_POSTGRES_HTTP_PROFILE {}",
        json!({
            "schema": 1,
            "profile": "local-persistent-domain-http",
            "os": std::env::consts::OS,
            "arch": std::env::consts::ARCH,
            "debug_assertions": cfg!(debug_assertions),
            "available_parallelism": std::thread::available_parallelism().ok().map(|n| n.get()),
            "host_boot_ns": host_boot_ns,
            "host_shutdown_ns": host_shutdown_ns,
            "warmup_reads": 4,
            "warmup_health": 4,
            "serial_list": pg_profile_series(&reads),
            "serial_health": pg_profile_series(&health),
            "serial_update": pg_profile_series(&updates),
            "paired_create": pg_profile_series(&concurrent),
            "paired_waves": 4,
            "concurrent_catalog_verified": true,
            "fault": {
                "lost_commit_response_ns": lost_ns,
                "not_ready_health_ns": not_ready_ns,
                "blocked_write_ns": blocked_ns,
                "independent_observation_ns": observe_ns,
                "explicit_cleanup_ns": cleanup_ns,
                "statuses": [500, 503, 503, 200, 200],
                "committed_row_observed": true,
                "owner_still_blocked": true,
                "no_replay": true,
            },
            "scope_b_unchanged": true,
            "fixture_restored": true,
        })
    );
}
