#![cfg(feature = "local-http")]
//! Real loopback sockets; all inventory values are synthetic.

use absoluta_server::http::{
    HttpMetrics, HttpMetricsSnapshot, serve_domain_fixture, serve_domain_fixture_observed,
};
use std::net::SocketAddr;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;
use tokio::time::sleep;
use tokio::time::timeout;

struct Server {
    addr: SocketAddr,
    shutdown: oneshot::Sender<()>,
    task: JoinHandle<std::io::Result<()>>,
}
impl Server {
    async fn start() -> Self {
        let (ready, addr) = oneshot::channel();
        let (shutdown, stop) = oneshot::channel();
        let task = tokio::spawn(serve_domain_fixture(ready, stop));
        let addr = timeout(Duration::from_secs(10), addr)
            .await
            .unwrap()
            .unwrap();
        assert!(addr.ip().is_loopback());
        assert_ne!(addr.port(), 0);
        Self {
            addr,
            shutdown,
            task,
        }
    }
    async fn start_observed() -> (Self, HttpMetrics) {
        let (ready, addr) = oneshot::channel();
        let (shutdown, stop) = oneshot::channel();
        let (metrics, future) = serve_domain_fixture_observed(ready, stop);
        let task = tokio::spawn(future);
        let addr = timeout(Duration::from_secs(10), addr)
            .await
            .unwrap()
            .unwrap();
        assert!(addr.ip().is_loopback());
        assert_ne!(addr.port(), 0);
        (
            Self {
                addr,
                shutdown,
                task,
            },
            metrics,
        )
    }

    async fn request(&self, method: &str, path: &str, body: &str, media: &str) -> String {
        request_at(self.addr, method, path, body, media).await
    }
    async fn stop(self) {
        self.shutdown.send(()).unwrap();
        timeout(Duration::from_secs(10), self.task)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert!(TcpStream::connect(self.addr).await.is_err());
    }
}
async fn request_at(addr: SocketAddr, method: &str, path: &str, body: &str, media: &str) -> String {
    request_with_headers(addr, method, path, body, media, "").await
}

async fn request_with_headers(
    addr: SocketAddr,
    method: &str,
    path: &str,
    body: &str,
    media: &str,
    extra_headers: &str,
) -> String {
    let mut socket = TcpStream::connect(addr).await.unwrap();
    let raw = format!(
        "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\nContent-Type: {media}\r\nContent-Length: {}\r\n{extra_headers}\r\n{body}",
        body.len()
    );
    socket.write_all(raw.as_bytes()).await.unwrap();
    let mut response = Vec::new();
    timeout(Duration::from_secs(8), socket.read_to_end(&mut response))
        .await
        .unwrap()
        .unwrap();
    String::from_utf8(response).unwrap()
}

async fn post_eventually(addr: SocketAddr, path: &'static str, body: String) -> String {
    // The fixture admits one invocation at a time and returns 503 busy to
    // spare connections. Retrying a busy response is the client contract;
    // an accepted transition is never replayed by this helper.
    for _ in 0..200 {
        let response = request_at(addr, "POST", path, &body, "application/json").await;
        if !response.starts_with("HTTP/1.1 503 ") || payload(&response) != r#"{"error":"busy"}"# {
            return response;
        }
        sleep(Duration::from_millis(10)).await;
    }
    panic!("request stayed busy: {path} {body}");
}

fn assert_status(response: &str, status: u16) {
    assert!(
        response.starts_with(&format!("HTTP/1.1 {status} ")),
        "{response}"
    );
}
fn payload(response: &str) -> &str {
    response.split_once("\r\n\r\n").unwrap().1
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn domain_http_round_trips_models_lists_optional_and_result() {
    let server = Server::start().await;
    for (path, body, expected) in [
        (
            "/produto",
            r#"[{"nome":"caderno","quantidade":5,"id":1}]"#,
            r#"{"id":1,"nome":"caderno","quantidade":5}"#,
        ),
        (
            "/catalogo",
            r#"[[{"id":1,"nome":"caderno","quantidade":5}]]"#,
            r#"[{"id":1,"nome":"caderno","quantidade":5}]"#,
        ),
        ("/catalogo", "[[]]", "[]"),
        ("/consulta", "[null]", "null"),
        (
            "/consulta",
            r#"[{"id":1,"nome":"caderno","quantidade":1}]"#,
            r#"{"id":1,"nome":"caderno","quantidade":1}"#,
        ),
        ("/resultado", r#"[{"ok":[]}]"#, r#"{"ok":[]}"#),
        (
            "/resultado",
            r#"[{"fail":"Sem estoque"}]"#,
            r#"{"fail":"Sem estoque"}"#,
        ),
        (
            "/estoque",
            r#"[{"id":1,"nome":"caderno","quantidade":2}]"#,
            r#"{"ok":{"id":1,"nome":"caderno","quantidade":2}}"#,
        ),
        (
            "/estoque",
            r#"[{"id":1,"nome":"caderno","quantidade":0}]"#,
            r#"{"fail":"Sem estoque"}"#,
        ),
        (
            "/resultado-erro",
            r#"[{"fail":{"codigo":"sem_estoque","mensagem":"Sem estoque"}}]"#,
            r#"{"fail":{"codigo":"sem_estoque","mensagem":"Sem estoque"}}"#,
        ),
        (
            "/pedido",
            r#"[{"cliente":{"nome":"Ana"},"itens":[{"id":1,"nome":"caderno","quantidade":2}],"observacao":null,"principal":null,"brindes":[]}]"#,
            r#"{"cliente":{"nome":"Ana"},"itens":[{"id":1,"nome":"caderno","quantidade":2}],"observacao":null,"principal":null,"brindes":[]}"#,
        ),
    ] {
        let response = server.request("POST", path, body, "application/json").await;
        assert_status(&response, 200);
        assert_eq!(payload(&response), expected);
    }
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn invalid_models_variants_and_untrusted_source_fail_closed_then_recover() {
    let server = Server::start().await;
    for (path, body) in [
        ("/produto", r#"[{"id":1,"nome":"private"}]"#),
        (
            "/produto",
            r#"[{"id":1,"id":2,"nome":"private","quantidade":0}]"#,
        ),
        (
            "/produto",
            r#"[{"id":1,"nome":"private","quantidade":"0"}]"#,
        ),
        (
            "/produto",
            r#"[{"id":1,"nome":"private","quantidade":0,"extra":2}]"#,
        ),
        ("/produto", r#"["show private"]"#),
        ("/resultado", r#"[{"ok":[],"fail":"private"}]"#),
        (
            "/pedido",
            r#"[{"cliente":{"nome":"private","extra":1},"itens":[],"observacao":null,"principal":null,"brindes":null}]"#,
        ),
        ("/resultado-erro", r#"[{"fail":"private"}]"#),
    ] {
        let response = server.request("POST", path, body, "application/json").await;
        assert_status(&response, 400);
        assert_eq!(payload(&response), r#"{"error":"input"}"#);
        assert!(!response.contains("private"));
    }
    let response = server
        .request("POST", "/consulta", "[null]", "application/json")
        .await;
    assert_status(&response, 200);
    assert_eq!(payload(&response), "null");
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn separated_route_table_health_and_protocol_limits_remain_intact() {
    let server = Server::start().await;
    assert_status(
        &server.request("GET", "/health", "", "text/plain").await,
        200,
    );
    for path in ["/multiply", "/produto?x=1", "/produto/", "/verificar"] {
        assert_status(
            &server.request("POST", path, "[]", "application/json").await,
            404,
        );
    }
    assert_status(
        &server
            .request("GET", "/produto", "", "application/json")
            .await,
        405,
    );
    assert_status(
        &server.request("POST", "/produto", "[]", "text/plain").await,
        415,
    );
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn stateful_crud_persists_isolates_and_fails_without_mutating() {
    let server = Server::start().await;
    let other = Server::start().await;

    let response = server
        .request("POST", "/produtos/listar", "[]", "application/json")
        .await;
    assert_status(&response, 200);
    assert_eq!(payload(&response), "[]");

    for (path, body, expected) in [
        (
            "/produtos/criar",
            r#"[{"id":1,"nome":"caderno","quantidade":4}]"#,
            r#"{"ok":[{"id":1,"nome":"caderno","quantidade":4}]}"#,
        ),
        (
            "/produtos/criar",
            r#"[{"id":2,"nome":"caneta","quantidade":10}]"#,
            r#"{"ok":[{"id":1,"nome":"caderno","quantidade":4},{"id":2,"nome":"caneta","quantidade":10}]}"#,
        ),
        (
            "/produtos/atualizar",
            r#"[{"id":2,"nome":"caneta azul","quantidade":7}]"#,
            r#"{"ok":[{"id":1,"nome":"caderno","quantidade":4},{"id":2,"nome":"caneta azul","quantidade":7}]}"#,
        ),
    ] {
        let response = server.request("POST", path, body, "application/json").await;
        assert_status(&response, 200);
        assert_eq!(payload(&response), expected);
    }

    let before = server
        .request("POST", "/produtos/listar", "[]", "application/json")
        .await;
    assert_status(&before, 200);
    assert_eq!(
        payload(&before),
        r#"[{"id":1,"nome":"caderno","quantidade":4},{"id":2,"nome":"caneta azul","quantidade":7}]"#
    );

    for (path, body, status, expected) in [
        (
            "/produtos/criar",
            r#"[{"id":1,"nome":"duplicado","quantidade":1}]"#,
            200,
            r#"{"fail":"produto duplicado"}"#,
        ),
        (
            "/produtos/atualizar",
            r#"[{"id":99,"nome":"ausente","quantidade":1}]"#,
            200,
            r#"{"fail":"produto nao encontrado"}"#,
        ),
        (
            "/produtos/excluir",
            "[99]",
            200,
            r#"{"fail":"produto nao encontrado"}"#,
        ),
        (
            "/produtos/criar",
            r#"[{"id":3,"nome":"regua","quantidade":"1"}]"#,
            400,
            r#"{"error":"input"}"#,
        ),
        (
            "/produtos/criar",
            r#"[{"id":3,"nome":"regua","quantidade":1,"extra":true}]"#,
            400,
            r#"{"error":"input"}"#,
        ),
    ] {
        let response = server.request("POST", path, body, "application/json").await;
        assert_status(&response, status);
        assert_eq!(payload(&response), expected);
        let listed = server
            .request("POST", "/produtos/listar", "[]", "application/json")
            .await;
        assert_eq!(payload(&listed), payload(&before));
    }

    let response = other
        .request("POST", "/produtos/listar", "[]", "application/json")
        .await;
    assert_status(&response, 200);
    assert_eq!(payload(&response), "[]");

    let response = server
        .request("POST", "/produtos/excluir", "[1]", "application/json")
        .await;
    assert_status(&response, 200);
    assert_eq!(
        payload(&response),
        r#"{"ok":[{"id":2,"nome":"caneta azul","quantidade":7}]}"#
    );

    server.stop().await;
    other.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_writes_are_serialized_without_lost_updates() {
    let server = Server::start().await;
    let mut creates = Vec::new();
    for id in 1..=8 {
        let addr = server.addr;
        creates.push(tokio::spawn(async move {
            post_eventually(
                addr,
                "/produtos/criar",
                format!(r#"[{{"id":{id},"nome":"p{id}","quantidade":{id}}}]"#),
            )
            .await
        }));
    }
    for create in creates {
        let response = create.await.unwrap();
        assert_status(&response, 200);
        assert!(payload(&response).starts_with(r#"{"ok":["#), "{response}");
    }

    let listed = server
        .request("POST", "/produtos/listar", "[]", "application/json")
        .await;
    assert_status(&listed, 200);
    for id in 1..=8 {
        assert_eq!(
            payload(&listed).matches(&format!(r#""id":{id}"#)).count(),
            1
        );
    }

    let mut updates = Vec::new();
    for quantidade in [20, 30] {
        let addr = server.addr;
        updates.push(tokio::spawn(async move {
            post_eventually(
                addr,
                "/produtos/atualizar",
                format!(r#"[{{"id":1,"nome":"p1","quantidade":{quantidade}}}]"#),
            )
            .await
        }));
    }
    for update in updates {
        let response = update.await.unwrap();
        assert_status(&response, 200);
        assert!(payload(&response).starts_with(r#"{"ok":["#), "{response}");
    }
    let listed = server
        .request("POST", "/produtos/listar", "[]", "application/json")
        .await;
    assert_eq!(payload(&listed).matches(r#""id":"#).count(), 8);
    assert!(
        payload(&listed).contains(r#""id":1,"nome":"p1","quantidade":20"#)
            || payload(&listed).contains(r#""id":1,"nome":"p1","quantidade":30"#),
        "{}",
        payload(&listed)
    );

    server.stop().await;
}

// Characterization of the legacy, deliberately unauthenticated local fixture.
// These headers are test data, not accepted credential formats. A future
// authenticated fixture must have a separate, explicitly reviewed policy.
const UNTRUSTED_METADATA: &str = concat!(
    "Authorization: Fixture synthetic-marker\r\n",
    "Cookie: fixture=synthetic-marker\r\n",
    "X-User-Id: synthetic-marker\r\n",
    "X-Tenant-Id: synthetic-marker\r\n",
    "X-Role: synthetic-marker\r\n",
    "X-Capabilities: synthetic-marker\r\n",
    "X-Forwarded-Host: synthetic-marker\r\n",
);

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn legacy_fixture_metadata_is_not_identity_or_instance_selection() {
    let first = Server::start().await;
    let second = Server::start().await;
    let body = r#"[{"id":1,"nome":"caderno","quantidade":4}]"#;
    let response = request_with_headers(
        first.addr,
        "POST",
        "/produtos/criar",
        body,
        "application/json",
        UNTRUSTED_METADATA,
    )
    .await;
    assert_status(&response, 200);
    assert_eq!(
        payload(&response),
        r#"{"ok":[{"id":1,"nome":"caderno","quantidade":4}]}"#
    );
    assert!(!response.contains("synthetic-marker"));

    // A caller without these headers sees the same instance. This is
    // intentionally NOT proof of authentication or tenant isolation.
    let plain = first
        .request("POST", "/produtos/listar", "[]", "application/json")
        .await;
    assert_status(&plain, 200);
    assert_eq!(payload(&plain), body);
    for (addr, expected) in [(first.addr, body), (second.addr, "[]")] {
        let response = request_with_headers(
            addr,
            "POST",
            "/produtos/listar",
            "[]",
            "application/json",
            UNTRUSTED_METADATA,
        )
        .await;
        assert_status(&response, 200);
        assert_eq!(payload(&response), expected);
        assert!(!response.contains("synthetic-marker"));
        let headers = response.to_ascii_lowercase();
        assert!(headers.contains("cache-control: no-store\r\n"));
    }
    first.stop().await;
    second.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn legacy_fixture_rejects_scope_and_root_injection_without_state_change() {
    let server = Server::start().await;
    let response = server
        .request(
            "POST",
            "/produtos/criar",
            r#"[{"id":1,"nome":"caderno","quantidade":4}]"#,
            "application/json",
        )
        .await;
    assert_status(&response, 200);
    let before = r#"[{"id":1,"nome":"caderno","quantidade":4}]"#;
    for (path, body, status, expected) in [
        (
            "/produtos/criar?tenant=synthetic-marker",
            r#"[{"id":2,"nome":"caneta","quantidade":1}]"#,
            404,
            r#"{"error":"route"}"#,
        ),
        (
            "/produtos/excluir?root=synthetic-marker",
            "[1]",
            404,
            r#"{"error":"route"}"#,
        ),
        (
            "/produtos/synthetic-marker",
            "[1]",
            404,
            r#"{"error":"route"}"#,
        ),
        (
            "/produtos/criar",
            r#"[{"id":2,"nome":"caneta","quantidade":1,"tenant":"synthetic-marker"}]"#,
            400,
            r#"{"error":"input"}"#,
        ),
        (
            "/produtos/excluir",
            r#"[1,{"role":"synthetic-marker","root":"excluir"}]"#,
            400,
            r#"{"error":"input"}"#,
        ),
        (
            "/produtos/listar",
            r#"[{"capabilities":["synthetic-marker"]}]"#,
            400,
            r#"{"error":"input"}"#,
        ),
    ] {
        let response = request_with_headers(
            server.addr,
            "POST",
            path,
            body,
            "application/json",
            UNTRUSTED_METADATA,
        )
        .await;
        assert_status(&response, status);
        assert_eq!(payload(&response), expected);
        assert!(!response.contains("synthetic-marker"));
        let headers = response.to_ascii_lowercase();
        assert!(headers.contains("cache-control: no-store\r\n"));

        let listed = server
            .request("POST", "/produtos/listar", "[]", "application/json")
            .await;
        assert_status(&listed, 200);
        assert_eq!(payload(&listed), before);
    }
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn local_security_headers_cover_success_and_application_refusals() {
    let server = Server::start().await;
    for (path, body, media, extra, status) in [
        ("/produtos/listar", "[]", "application/json", "", 200),
        ("/unknown", "[]", "application/json", "", 404),
        ("/produtos/listar", "[1]", "application/json", "", 400),
        ("/produtos/listar", "[]", "text/plain", "", 415),
        (
            "/produtos/listar",
            "[]",
            "application/json",
            "Origin: http://example.invalid\r\n",
            400,
        ),
    ] {
        let response = request_with_headers(server.addr, "POST", path, body, media, extra).await;
        assert_status(&response, status);
        let (head, _) = response.split_once("\r\n\r\n").unwrap();
        let head = head.to_ascii_lowercase();
        for expected in [
            "cache-control: no-store",
            "x-content-type-options: nosniff",
            "referrer-policy: no-referrer",
        ] {
            assert!(head.lines().any(|line| line == expected), "{head}");
        }
    }
    server.stop().await;
}

fn profile_ns(start: std::time::Instant) -> u64 {
    u64::try_from(start.elapsed().as_nanos()).expect("bounded fixture duration")
}

fn latency_profile(samples: &[u64]) -> serde_json::Value {
    assert!(!samples.is_empty());
    let mut ordered = samples.to_vec();
    ordered.sort_unstable();
    let rank = |percent: usize| ordered[(ordered.len() * percent).div_ceil(100) - 1];
    serde_json::json!({
        "count": samples.len(),
        "min_ns": ordered[0],
        "p50_ns": rank(50),
        "p95_ns": rank(95),
        "max_ns": ordered[ordered.len() - 1],
        "samples_ns": samples,
    })
}

#[test]
fn f6g_baseline_profile_uses_nearest_rank_and_keeps_raw_samples() {
    let profile = latency_profile(&[100, 1, 4, 2, 3]);
    assert_eq!(
        profile,
        serde_json::json!({
            "count": 5, "min_ns": 1, "p50_ns": 3, "p95_ns": 100,
            "max_ns": 100, "samples_ns": [100, 1, 4, 2, 3]
        })
    );
    let single = latency_profile(&[7]);
    assert_eq!(single["p50_ns"], 7);
    assert_eq!(single["p95_ns"], 7);
}

async fn timed_profile_request(
    server: &Server,
    method: &str,
    path: &str,
    body: &str,
) -> (String, u64) {
    let start = std::time::Instant::now();
    let response = server.request(method, path, body, "application/json").await;
    (response, profile_ns(start))
}

async fn profile_hold_read(server: &Server) -> TcpStream {
    profile_hold_body(server, "/produtos/listar", 2).await
}

async fn profile_hold_body(server: &Server, path: &str, length: usize) -> TcpStream {
    let mut socket = TcpStream::connect(server.addr).await.unwrap();
    let headers = format!(
        "POST {path} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: {length}\r\nExpect: 100-continue\r\nConnection: close\r\n\r\n",
        server.addr
    );
    socket.write_all(headers.as_bytes()).await.unwrap();
    let interim = timeout(Duration::from_secs(5), async {
        let mut bytes = Vec::new();
        for _ in 0..256 {
            bytes.push(socket.read_u8().await.unwrap());
            if bytes.ends_with(b"\r\n\r\n") {
                return bytes;
            }
        }
        panic!("oversized interim response");
    })
    .await
    .expect("missing admission acknowledgement");
    assert_status(std::str::from_utf8(&interim).unwrap(), 100);
    socket
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn f6g_loopback_operation_baseline() {
    use serde_json::{Value, json};
    use std::time::Instant;

    let start = Instant::now();
    let server = Server::start().await;
    let startup_ns = profile_ns(start);

    let mut expected = Vec::new();
    for id in 1..=8 {
        let product = json!({"id": id, "nome": format!("p{id}"), "quantidade": id});
        let body = json!([&product]).to_string();
        expected.push(product);
        let response = server
            .request("POST", "/produtos/criar", &body, "application/json")
            .await;
        assert_status(&response, 200);
        assert_eq!(
            serde_json::from_str::<Value>(payload(&response)).unwrap(),
            json!({"ok": &expected})
        );
    }
    let assert_snapshot = |response: &str, expected: &[Value]| {
        assert_status(response, 200);
        assert_eq!(
            serde_json::from_str::<Value>(payload(response)).unwrap(),
            json!(expected)
        );
    };

    for _ in 0..4 {
        let response = server
            .request("POST", "/produtos/listar", "[]", "application/json")
            .await;
        assert_snapshot(&response, &expected);
    }

    let mut reads = Vec::new();
    for _ in 0..32 {
        let (response, elapsed) =
            timed_profile_request(&server, "POST", "/produtos/listar", "[]").await;
        assert_snapshot(&response, &expected);
        reads.push(elapsed);
    }
    let mut writes = Vec::new();
    for quantity in 20..36 {
        let changed = json!({"id": 1, "nome": "p1", "quantidade": quantity});
        let body = json!([&changed]).to_string();
        expected[0] = changed;
        let (response, elapsed) =
            timed_profile_request(&server, "POST", "/produtos/atualizar", &body).await;
        assert_status(&response, 200);
        assert_eq!(
            serde_json::from_str::<Value>(payload(&response)).unwrap(),
            json!({"ok": &expected})
        );
        writes.push(elapsed);
    }

    let mut health = Vec::new();
    let mut busy = Vec::new();
    let mut admitted = Vec::new();
    for _ in 0..8 {
        // Only the acknowledged request owns the invocation permit. Four
        // other attempts overlap it, below the eight-connection ceiling.
        let mut held = profile_hold_read(&server).await;
        let (h1, b1, h2, b2) = tokio::join!(
            timed_profile_request(&server, "GET", "/health", ""),
            timed_profile_request(&server, "POST", "/produtos/listar", "[]"),
            timed_profile_request(&server, "GET", "/health", ""),
            timed_profile_request(&server, "POST", "/produtos/listar", "[]"),
        );
        for (response, elapsed) in [h1, h2] {
            assert_status(&response, 200);
            assert_eq!(payload(&response), r#"{"status":"ok"}"#);
            health.push(elapsed);
        }
        for (response, elapsed) in [b1, b2] {
            assert_status(&response, 503);
            assert_eq!(payload(&response), r#"{"error":"busy"}"#);
            busy.push(elapsed);
        }
        let start = Instant::now();
        held.write_all(b"[]").await.unwrap();
        let mut bytes = Vec::new();
        timeout(Duration::from_secs(8), held.read_to_end(&mut bytes))
            .await
            .unwrap()
            .unwrap();
        let elapsed = profile_ns(start);
        assert_snapshot(std::str::from_utf8(&bytes).unwrap(), &expected);
        admitted.push(elapsed);
    }

    let final_read = server
        .request("POST", "/produtos/listar", "[]", "application/json")
        .await;
    assert_snapshot(&final_read, &expected);
    let start = Instant::now();
    server.stop().await;
    let shutdown_ns = profile_ns(start);

    let start = Instant::now();
    let restarted = Server::start().await;
    let restart_ns = profile_ns(start);
    let empty = restarted
        .request("POST", "/produtos/listar", "[]", "application/json")
        .await;
    assert_snapshot(&empty, &[]);
    let start = Instant::now();
    restarted.stop().await;
    let restarted_shutdown_ns = profile_ns(start);

    // No timing threshold or retry: each sample has one checked final
    // response. Timings are runner-local observations, not a product SLO.
    let profile = json!({
        "schema": 1,
        "profile": "local-domain-memory-http",
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "debug_assertions": cfg!(debug_assertions),
        "available_parallelism": std::thread::available_parallelism().ok().map(|n| n.get()),
        "seed_products": 8,
        "warmup_reads": 4,
        "waves": 8,
        "startup_ns": startup_ns,
        "shutdown_ns": shutdown_ns,
        "restart_ns": restart_ns,
        "restarted_shutdown_ns": restarted_shutdown_ns,
        "serial_list": latency_profile(&reads),
        "serial_update": latency_profile(&writes),
        "saturated_health": latency_profile(&health),
        "saturated_busy": latency_profile(&busy),
        "admitted_body_completion": latency_profile(&admitted),
        "final_snapshot_verified": true,
        "restart_empty_snapshot_verified": true,
        "clean_shutdowns": 2,
    });
    println!("F6G_LOCAL_HTTP_BASELINE {profile}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn observed_fixture_counts_redacted_outcomes_without_exposing_metrics() {
    let (first, metrics) = Server::start_observed().await;
    let (second, independent) = Server::start_observed().await;
    let clone = metrics.clone();
    assert_eq!(metrics.snapshot(), HttpMetricsSnapshot::default());
    assert_eq!(independent.snapshot(), HttpMetricsSnapshot::default());

    for (method, path, body, status) in [
        ("GET", "/health", "", 200),
        ("POST", "/produtos/criar", "not-json", 400),
        ("GET", "/metrics", "", 404),
    ] {
        let response = first.request(method, path, body, "application/json").await;
        assert_status(&response, status);
    }
    assert_eq!(independent.snapshot(), HttpMetricsSnapshot::default());

    let mut held = profile_hold_read(&first).await;
    let pending = metrics.snapshot();
    assert_eq!(pending.started, 4);
    assert_eq!(pending.in_flight, 1);
    let busy = first
        .request("POST", "/produtos/listar", "[]", "application/json")
        .await;
    assert_status(&busy, 503);
    assert_eq!(payload(&busy), r#"{"error":"busy"}"#);
    let health = first.request("GET", "/health", "", "text/plain").await;
    assert_status(&health, 200);
    assert_eq!(metrics.snapshot().in_flight, 1);
    held.write_all(b"[]").await.unwrap();
    let mut response = Vec::new();
    timeout(Duration::from_secs(8), held.read_to_end(&mut response))
        .await
        .unwrap()
        .unwrap();
    let response = std::str::from_utf8(&response).unwrap();
    assert_status(response, 200);
    assert_eq!(payload(response), "[]");

    let health = second.request("GET", "/health", "", "text/plain").await;
    assert_status(&health, 200);
    first.stop().await;
    second.stop().await;

    let s = metrics.snapshot();
    assert_eq!(s.started, 6);
    assert_eq!(s.in_flight, 0);
    assert_eq!(s.peak_in_flight, 2);
    assert_eq!(s.responses_2xx, 3);
    assert_eq!(s.responses_4xx, 2);
    assert_eq!(s.responses_503, 1);
    assert_eq!(s.responses_504, 0);
    assert_eq!(s.responses_other_5xx, 0);
    assert_eq!(s.responses_other, 0);
    assert_eq!(s.dropped, 0);
    assert!(s.completed_duration_ns >= s.max_completed_duration_ns);
    assert_eq!(clone.snapshot(), s);
    let other = independent.snapshot();
    assert_eq!(other.started, 1);
    assert_eq!(other.responses_2xx, 1);
    assert_eq!(other.in_flight, 0);
}

// Split supervisor completion (including worker join and reservation drain)
// from the operating system's post-stop connection refusal. No retry.
async fn profile_stop(server: Server) -> serde_json::Value {
    use std::time::Instant;

    let start = Instant::now();
    server.shutdown.send(()).unwrap();
    timeout(Duration::from_secs(10), server.task)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let supervisor_ns = profile_ns(start);
    let start = Instant::now();
    let result = timeout(Duration::from_secs(8), TcpStream::connect(server.addr))
        .await
        .expect("post-stop connect probe did not finish");
    let error = result.expect_err("stopped listener accepted a connection");
    let refusal_ns = profile_ns(start);
    serde_json::json!({
        "supervisor_ns": supervisor_ns,
        "post_stop_connect_ns": refusal_ns,
        "post_stop_error_kind": format!("{:?}", error.kind()),
    })
}

async fn profile_metrics_case(observed: bool) -> serde_json::Value {
    use std::time::Instant;

    let start = Instant::now();
    let (server, metrics) = if observed {
        let (server, metrics) = Server::start_observed().await;
        (server, Some(metrics))
    } else {
        (Server::start().await, None)
    };
    let startup_ns = profile_ns(start);
    for _ in 0..4 {
        let response = server
            .request("POST", "/produtos/listar", "[]", "application/json")
            .await;
        assert_status(&response, 200);
        assert_eq!(payload(&response), "[]");
    }
    let mut samples = Vec::new();
    for _ in 0..16 {
        let (response, elapsed) =
            timed_profile_request(&server, "POST", "/produtos/listar", "[]").await;
        assert_status(&response, 200);
        assert_eq!(payload(&response), "[]");
        samples.push(elapsed);
    }
    let shutdown = profile_stop(server).await;
    let metrics = metrics.map(|metrics| {
        let s = metrics.snapshot();
        assert_eq!(s.started, 20);
        assert_eq!(s.responses_2xx, 20);
        assert_eq!(s.in_flight, 0);
        assert_eq!(s.peak_in_flight, 1);
        assert_eq!(s.dropped, 0);
        assert!(s.completed_duration_ns >= s.max_completed_duration_ns);
        serde_json::json!({
            "started": s.started,
            "responses_2xx": s.responses_2xx,
            "in_flight": s.in_flight,
            "completed_duration_ns": s.completed_duration_ns,
            "max_completed_duration_ns": s.max_completed_duration_ns,
        })
    });
    serde_json::json!({
        "observed": observed,
        "startup_ns": startup_ns,
        "serial_list": latency_profile(&samples),
        "shutdown": shutdown,
        "metrics": metrics,
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn f6g_load_failure_and_shutdown_profile() {
    use serde_json::{Value, json};
    use std::time::Instant;

    // A/B then B/A on fresh fixtures in one runner. Same catalog, warmup,
    // client and sample count; no snapshot during timed requests.
    let mut cases = Vec::new();
    for observed in [false, true, true, false] {
        cases.push(profile_metrics_case(observed).await);
    }

    let (server, metrics) = Server::start_observed().await;
    let original = json!({"id": 1, "nome": "p1", "quantidade": 1});
    let seed = json!([&original]).to_string();
    let response = server
        .request("POST", "/produtos/criar", &seed, "application/json")
        .await;
    assert_status(&response, 200);
    assert_eq!(
        serde_json::from_str::<Value>(payload(&response)).unwrap(),
        json!({"ok": [&original]})
    );
    let mut health = Vec::new();
    let mut busy = Vec::new();
    let mut admitted = Vec::new();
    for _ in 0..12 {
        let mut held = profile_hold_read(&server).await;
        let (h1, b1, h2, b2) = tokio::join!(
            timed_profile_request(&server, "GET", "/health", ""),
            timed_profile_request(&server, "POST", "/produtos/listar", "[]"),
            timed_profile_request(&server, "GET", "/health", ""),
            timed_profile_request(&server, "POST", "/produtos/listar", "[]"),
        );
        for (response, elapsed) in [h1, h2] {
            assert_status(&response, 200);
            assert_eq!(payload(&response), r#"{"status":"ok"}"#);
            health.push(elapsed);
        }
        for (response, elapsed) in [b1, b2] {
            assert_status(&response, 503);
            assert_eq!(payload(&response), r#"{"error":"busy"}"#);
            busy.push(elapsed);
        }
        let start = Instant::now();
        held.write_all(b"[]").await.unwrap();
        let mut bytes = Vec::new();
        timeout(Duration::from_secs(8), held.read_to_end(&mut bytes))
            .await
            .unwrap()
            .unwrap();
        admitted.push(profile_ns(start));
        let response = std::str::from_utf8(&bytes).unwrap();
        assert_status(response, 200);
        assert_eq!(
            serde_json::from_str::<Value>(payload(response)).unwrap(),
            json!([&original])
        );
    }

    // Admit a synthetic update, but withhold the body until the existing
    // absolute request deadline returns 504. No write reached the worker.
    let changed = json!({"id": 1, "nome": "p1", "quantidade": 9});
    let body = json!([&changed]).to_string();
    let start = Instant::now();
    let mut held = profile_hold_body(&server, "/produtos/atualizar", body.len()).await;
    let mut bytes = Vec::new();
    timeout(Duration::from_secs(8), held.read_to_end(&mut bytes))
        .await
        .unwrap()
        .unwrap();
    let expired_ns = profile_ns(start);
    let response = std::str::from_utf8(&bytes).unwrap();
    assert_status(response, 504);
    assert_eq!(payload(response), r#"{"error":"deadline"}"#);

    let before = server
        .request("POST", "/produtos/listar", "[]", "application/json")
        .await;
    assert_status(&before, 200);
    assert_eq!(
        serde_json::from_str::<Value>(payload(&before)).unwrap(),
        json!([&original])
    );
    let updated = server
        .request("POST", "/produtos/atualizar", &body, "application/json")
        .await;
    assert_status(&updated, 200);
    assert_eq!(
        serde_json::from_str::<Value>(payload(&updated)).unwrap(),
        json!({"ok": [&changed]})
    );
    let after = server
        .request("POST", "/produtos/listar", "[]", "application/json")
        .await;
    assert_status(&after, 200);
    assert_eq!(
        serde_json::from_str::<Value>(payload(&after)).unwrap(),
        json!([&changed])
    );

    let shutdown = profile_stop(server).await;
    let s = metrics.snapshot();
    assert_eq!(s.started, 65);
    assert_eq!(s.in_flight, 0);
    assert!((2..=5).contains(&s.peak_in_flight));
    assert_eq!(s.responses_2xx, 40);
    assert_eq!(s.responses_503, 24);
    assert_eq!(s.responses_504, 1);
    assert_eq!(s.responses_4xx, 0);
    assert_eq!(s.responses_other_5xx, 0);
    assert_eq!(s.responses_other, 0);
    assert_eq!(s.dropped, 0);
    println!(
        "F6G_LOAD_FAILURE_PROFILE {}",
        json!({
            "schema": 1,
            "profile": "local-domain-memory-http-load-failure",
            "os": std::env::consts::OS,
            "arch": std::env::consts::ARCH,
            "debug_assertions": cfg!(debug_assertions),
            "available_parallelism": std::thread::available_parallelism().ok().map(|n| n.get()),
            "paired_cases": cases,
            "pressure": {
                "waves": 12,
                "health": latency_profile(&health),
                "busy": latency_profile(&busy),
                "admitted": latency_profile(&admitted),
                "withheld_update_deadline_ns": expired_ns,
                "unchanged_after_timeout": true,
                "successful_update_after_timeout": true,
                "shutdown": shutdown,
                "metrics": {
                    "started": s.started, "in_flight": s.in_flight,
                    "peak_in_flight": s.peak_in_flight, "responses_2xx": s.responses_2xx,
                    "responses_503": s.responses_503, "responses_504": s.responses_504,
                    "dropped": s.dropped,
                },
            },
        })
    );
}
