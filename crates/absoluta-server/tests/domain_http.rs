#![cfg(feature = "local-http")]
//! Real loopback sockets; all inventory values are synthetic.

use absoluta_server::http::serve_domain_fixture;
use std::net::SocketAddr;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;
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
        let mut socket = TcpStream::connect(self.addr).await.unwrap();
        let raw = format!(
            "{method} {path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nContent-Type: {media}\r\nContent-Length: {}\r\n\r\n{body}",
            self.addr,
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
