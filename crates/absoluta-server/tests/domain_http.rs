#![cfg(feature = "local-http")]
//! Real loopback sockets; all inventory values are synthetic.

use absoluta_server::http::serve_domain_fixture;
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
