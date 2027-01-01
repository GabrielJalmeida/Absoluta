use super::*;
use absoluta_postgres_port::CheckOutcome;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::time::timeout;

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
