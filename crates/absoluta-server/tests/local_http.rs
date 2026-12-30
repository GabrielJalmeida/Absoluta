#![cfg(feature = "local-http")]
//! The client writes test HTTP/1.1 messages to real local TCP sockets. All
//! paths and data are synthetic; never connect to a remote address.

use std::net::SocketAddr;
use std::time::Duration;

use absoluta_server::http::serve_fixture;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;
use tokio::time::{sleep, timeout};

struct Server {
    addr: SocketAddr,
    shutdown: oneshot::Sender<()>,
    task: JoinHandle<std::io::Result<()>>,
}

impl Server {
    async fn start() -> Self {
        let (ready, addr) = oneshot::channel();
        let (shutdown, stop) = oneshot::channel();
        let task = tokio::spawn(serve_fixture(ready, stop));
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

    async fn stop(self) {
        self.shutdown.send(()).unwrap();
        timeout(Duration::from_secs(10), self.task)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert!(TcpStream::connect(self.addr).await.is_err());
    }

    async fn request(&self, method: &str, path: &str, body: &str, media: &str) -> String {
        let raw = format!(
            "{method} {path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nContent-Type: {media}\r\nContent-Length: {}\r\n\r\n{body}",
            self.addr,
            body.len()
        );
        self.raw(&raw).await
    }

    async fn raw(&self, raw: &str) -> String {
        let mut socket = TcpStream::connect(self.addr).await.unwrap();
        socket.write_all(raw.as_bytes()).await.unwrap();
        read_response(&mut socket).await
    }
}

async fn read_response(socket: &mut TcpStream) -> String {
    let mut result = Vec::new();
    timeout(Duration::from_secs(8), socket.read_to_end(&mut result))
        .await
        .unwrap()
        .unwrap();
    String::from_utf8(result).unwrap()
}

fn status(response: &str, status: u16) {
    assert!(
        response.starts_with(&format!("HTTP/1.1 {status} ")),
        "{response}"
    );
}

fn payload(response: &str) -> &str {
    response.split_once("\r\n\r\n").unwrap().1
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn real_http_health_checked_dispatch_and_route_refusals() {
    let server = Server::start().await;
    let health = server.request("GET", "/health", "", "text/plain").await;
    status(&health, 200);
    assert_eq!(payload(&health), r#"{"status":"ok"}"#);
    assert!(
        health
            .to_ascii_lowercase()
            .contains("cache-control: no-store")
    );
    let result = server
        .request("POST", "/multiply", "[6,7]", "application/json")
        .await;
    status(&result, 200);
    assert_eq!(payload(&result), "42");
    let result = server
        .request("POST", "/echo", r#"["fixture"]"#, "application/json")
        .await;
    status(&result, 200);
    assert_eq!(payload(&result), r#""fixture""#);
    for path in ["/hidden", "/multiply/", "/multiply?x=1", "/%6dultiply"] {
        status(
            &server
                .request("POST", path, "[6,7]", "application/json")
                .await,
            404,
        );
    }
    let wrong = server
        .request("GET", "/multiply", "", "application/json")
        .await;
    status(&wrong, 405);
    assert!(wrong.to_ascii_lowercase().contains("allow: post"));
    status(
        &server
            .request("POST", "/multiply", "[6,7]", "text/plain")
            .await,
        415,
    );
    status(
        &server
            .request("GET", "/health", "[]", "application/json")
            .await,
        400,
    );
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn strict_body_limits_and_redacted_runtime_errors_recover() {
    let server = Server::start().await;
    for body in [
        "[]",
        "[6.0,7]",
        "[6,7,8]",
        r#"["secret fixture",7]"#,
        "[6,7] trailing",
    ] {
        let result = server
            .request("POST", "/multiply", body, "application/json")
            .await;
        status(&result, 400);
        assert_eq!(payload(&result), r#"{"error":"input"}"#);
    }
    let raw = format!(
        "POST /echo HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: 65537\r\nConnection: close\r\n\r\n",
        server.addr
    );
    status(&server.raw(&raw).await, 413);
    let text = "x".repeat(65537);
    let raw = format!(
        "POST /echo HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n{:x}\r\n{text}\r\n0\r\n\r\n",
        server.addr,
        text.len()
    );
    status(&server.raw(&raw).await, 413);
    let runtime_error = server
        .request("POST", "/fail", "[9223372036854775807]", "application/json")
        .await;
    status(&runtime_error, 422);
    assert_eq!(payload(&runtime_error), r#"{"error":"execution"}"#);
    let result = server
        .request("POST", "/multiply", "[2,3]", "application/json")
        .await;
    status(&result, 200);
    assert_eq!(payload(&result), "6");
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn local_boundary_rejects_foreign_host_origin_upgrade_and_duplicate_media() {
    let server = Server::start().await;
    let host = server.addr;
    let bad_headers = [
        "Host: example.invalid\r\n".to_string(),
        format!("Host: {host}\r\nOrigin: https://example.invalid\r\n"),
        format!("Host: {host}\r\nUpgrade: websocket\r\n"),
    ];
    for headers in bad_headers {
        let raw = format!("GET /health HTTP/1.1\r\n{headers}Connection: close\r\n\r\n");
        let result = server.raw(&raw).await;
        status(&result, 400);
        assert_eq!(payload(&result), r#"{"error":"local-only"}"#);
    }
    let raw = format!(
        "POST /multiply HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\nContent-Type: application/json\r\nContent-Length: 5\r\nConnection: close\r\n\r\n[6,7]"
    );
    status(&server.raw(&raw).await, 415);
    server.stop().await;
}

fn error_contract(response: &str, expected_status: u16, code: &str, allow: Option<&str>) {
    status(response, expected_status);
    assert_eq!(payload(response), format!(r#"{{"error":"{code}"}}"#));
    let headers = response.split_once("\r\n\r\n").unwrap().0;
    let values = |name: &str| {
        headers
            .lines()
            .filter_map(|line| line.split_once(':'))
            .filter(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.trim())
            .collect::<Vec<_>>()
    };
    assert_eq!(values("content-type"), vec!["application/json"]);
    assert_eq!(values("cache-control"), vec!["no-store"]);
    assert_eq!(values("connection"), vec!["close"]);
    assert_eq!(values("allow"), allow.into_iter().collect::<Vec<_>>());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn wire_errors_are_redacted_and_headers_consistent() {
    let server = Server::start().await;
    let cases = [
        (
            "POST",
            "/health",
            "",
            "application/json",
            405,
            "method",
            Some("GET"),
        ),
        (
            "GET",
            "/multiply",
            "",
            "application/json",
            405,
            "method",
            Some("POST"),
        ),
        (
            "POST",
            "/unknown",
            "[]",
            "application/json",
            404,
            "route",
            None,
        ),
        (
            "POST",
            "/multiply",
            "[6,7]",
            "text/plain",
            415,
            "media",
            None,
        ),
        (
            "POST",
            "/multiply",
            r#"["synthetic",7]"#,
            "application/json",
            400,
            "input",
            None,
        ),
        (
            "POST",
            "/fail",
            "[9223372036854775807]",
            "application/json",
            422,
            "execution",
            None,
        ),
    ];
    for (method, path, body, media, status, code, allow) in cases {
        let response = server.request(method, path, body, media).await;
        error_contract(&response, status, code, allow);
    }
    let result = server
        .request("POST", "/multiply", "[6,7]", "application/json")
        .await;
    status(&result, 200);
    assert_eq!(payload(&result), "42");
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn fixed_and_chunked_bodies_respect_exact_byte_limit() {
    let server = Server::start().await;
    let padding = " ".repeat(65536 - 5);
    let body = format!("[6,7]{padding}");
    let result = server
        .request("POST", "/multiply", &body, "application/json")
        .await;
    status(&result, 200);
    assert_eq!(payload(&result), "42");

    let raw = format!(
        "POST /multiply HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n5\r\n[6,7]\r\n{:x}\r\n{padding}\r\n0\r\n\r\n",
        server.addr,
        padding.len()
    );
    let result = server.raw(&raw).await;
    status(&result, 200);
    assert_eq!(payload(&result), "42");
    let too_large = format!("{body} ");
    let raw = format!(
        "POST /multiply HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        server.addr,
        too_large.len()
    );
    error_contract(&server.raw(&raw).await, 413, "request-limit", None);
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn health_and_advertised_trailers_are_refused_before_body_poll() {
    let server = Server::start().await;
    // No body/terminator is sent. Both must produce the final 400 without
    // the interim 100 that would indicate the handler started reading.
    let requests = [
        format!(
            "GET /health HTTP/1.1\r\nHost: {}\r\nTransfer-Encoding: chunked\r\nExpect: 100-continue\r\nConnection: close\r\n\r\n",
            server.addr
        ),
        format!(
            "POST /multiply HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\nTrailer: x-fixture\r\nExpect: 100-continue\r\nConnection: close\r\n\r\n",
            server.addr
        ),
    ];
    for raw in requests {
        error_contract(&server.raw(&raw).await, 400, "input", None);
    }
    let response = server.request("GET", "/health", "", "text/plain").await;
    status(&response, 200);
    let response = server
        .request("POST", "/multiply", "[6,7]", "application/json")
        .await;
    status(&response, 200);
    assert_eq!(payload(&response), "42");
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn malformed_transport_is_rejected_and_fresh_connection_recovers() {
    let server = Server::start().await;
    let cases = [
        "Content-Length: invalid\r\n\r\n",
        "Content-Length: 5\r\nContent-Length: 6\r\n\r\n",
        "Transfer-Encoding: gzip\r\n\r\n",
        "Transfer-Encoding: chunked\r\n\r\nz\r\n",
    ];
    for suffix in cases {
        let raw = format!(
            "POST /multiply HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nConnection: close\r\n{suffix}",
            server.addr
        );
        let mut socket = TcpStream::connect(server.addr).await.unwrap();
        socket.write_all(raw.as_bytes()).await.unwrap();
        let mut bytes = Vec::new();
        let read = timeout(Duration::from_secs(8), socket.read_to_end(&mut bytes))
            .await
            .expect("malformed connection was not closed");
        if let Err(error) = read {
            assert!(matches!(
                error.kind(),
                std::io::ErrorKind::ConnectionReset | std::io::ErrorKind::ConnectionAborted
            ));
        }
        // Hyper may reject before the Axum handler; parser responses need
        // not use our JSON contract. A closed connection is also refusal.
        assert!(
            bytes.is_empty()
                || bytes.starts_with(b"HTTP/1.1 400 ")
                || bytes.starts_with(b"HTTP/1.1 501 "),
            "{:?}",
            String::from_utf8_lossy(&bytes)
        );
        let good = server
            .request("POST", "/multiply", "[6,7]", "application/json")
            .await;
        status(&good, 200);
        assert_eq!(payload(&good), "42");
    }
    server.stop().await;
}

async fn read_continue(socket: &mut TcpStream) {
    // Test client only: consume exactly one bounded interim header, never
    // discard the final response. Hyper emits 100 when the body is polled;
    // invoke polls it only after acquiring the invocation permit.
    let header = timeout(Duration::from_secs(5), async {
        let mut header = Vec::new();
        for _ in 0..256 {
            header.push(socket.read_u8().await.unwrap());
            if header.ends_with(b"\r\n\r\n") {
                return header;
            }
        }
        panic!("oversized interim HTTP response");
    })
    .await
    .expect("missing 100 Continue admission acknowledgement");
    status(std::str::from_utf8(&header).unwrap(), 100);
}

async fn hold_body(server: &Server) -> TcpStream {
    let mut held = TcpStream::connect(server.addr).await.unwrap();
    let raw = format!(
        "POST /multiply HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: 5\r\nExpect: 100-continue\r\nConnection: close\r\n\r\n",
        server.addr
    );
    held.write_all(raw.as_bytes()).await.unwrap();
    read_continue(&mut held).await;
    held.write_all(b"[").await.unwrap();
    // A second Expect request receives a final 503 without providing its
    // body or receiving 100. No racing successful probes or retry count.
    let rejected = server.raw(&raw).await;
    status(&rejected, 503);
    assert_eq!(payload(&rejected), r#"{"error":"busy"}"#);
    held
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn admitted_body_is_bounded_health_is_responsive_and_worker_recovers() {
    let server = Server::start().await;
    let mut held = hold_body(&server).await;
    status(
        &server.request("GET", "/health", "", "text/plain").await,
        200,
    );
    held.write_all(b"6,7]").await.unwrap();
    let result = read_response(&mut held).await;
    status(&result, 200);
    assert_eq!(payload(&result), "42");
    let mut held = hold_body(&server).await;
    // Missing body bytes consume the original request deadline. No worker
    // dispatch has happened and the permit is dropped after the timeout.
    let result = read_response(&mut held).await;
    status(&result, 504);
    assert_eq!(payload(&result), r#"{"error":"deadline"}"#);
    let result = server
        .request("POST", "/multiply", "[3,4]", "application/json")
        .await;
    status(&result, 200);
    assert_eq!(payload(&result), "12");
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn shutdown_reclaims_worker_and_incomplete_connections() {
    let server = Server::start().await;
    let _held = hold_body(&server).await;
    let mut partial_header = TcpStream::connect(server.addr).await.unwrap();
    partial_header
        .write_all(b"GET /health HTTP/1.1\r\n")
        .await
        .unwrap();
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn repeated_disconnected_bodies_release_admission_and_recover() {
    let server = Server::start().await;
    for _ in 0..8 {
        let held = hold_body(&server).await;
        drop(held);
        // Disconnect detection is cooperative: a temporary Busy is allowed
        // until transport cleanup, but no invocation may retain the slot
        // beyond the fixture's bounded recovery observation window.
        timeout(Duration::from_secs(6), async {
            loop {
                let result = server
                    .request("POST", "/multiply", "[3,4]", "application/json")
                    .await;
                if result.starts_with("HTTP/1.1 503 ") {
                    assert_eq!(payload(&result), r#"{"error":"busy"}"#);
                    sleep(Duration::from_millis(10)).await;
                    continue;
                }
                status(&result, 200);
                assert_eq!(payload(&result), "12");
                break;
            }
        })
        .await
        .expect("admission did not recover after disconnect");
    }
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn aborting_caller_signals_supervisor_and_releases_listener() {
    let server = Server::start().await;
    let mut held = hold_body(&server).await;
    let mut idle = TcpStream::connect(server.addr).await.unwrap();
    let Server {
        addr,
        mut shutdown,
        task,
    } = server;
    task.abort();
    assert!(task.await.unwrap_err().is_cancelled());
    // Keep the ordinary shutdown sender alive: only caller abandonment
    // should stop the service. A detached supervisor observes this signal.
    timeout(Duration::from_secs(8), shutdown.closed())
        .await
        .expect("supervisor did not observe caller abandonment");
    for socket in [&mut held, &mut idle] {
        let mut bytes = Vec::new();
        let result = timeout(Duration::from_secs(8), socket.read_to_end(&mut bytes))
            .await
            .expect("socket survived supervisor shutdown");
        if let Err(error) = result {
            assert!(matches!(
                error.kind(),
                std::io::ErrorKind::ConnectionReset | std::io::ErrorKind::ConnectionAborted
            ));
        }
        assert!(!bytes.starts_with(b"HTTP/1.1 200 "));
    }
    assert!(TcpStream::connect(addr).await.is_err());

    let fresh = Server::start().await;
    let reply = fresh
        .request("POST", "/multiply", "[6,7]", "application/json")
        .await;
    status(&reply, 200);
    assert_eq!(payload(&reply), "42");
    fresh.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn dropping_shutdown_sender_still_observes_graceful_cleanup() {
    let server = Server::start().await;
    let _held = hold_body(&server).await;
    let Server {
        addr,
        shutdown,
        task,
    } = server;
    drop(shutdown);
    timeout(Duration::from_secs(10), task)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert!(TcpStream::connect(addr).await.is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn closure_mixed_tcp_waves_preserve_admission_health_and_results() {
    let server = Server::start().await;
    let raw = format!(
        "POST /multiply HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: 5\r\nExpect: 100-continue\r\nConnection: close\r\n\r\n",
        server.addr
    );
    // Eight waves. The held request is causally admitted via 100 Continue,
    // not by assuming a TCP connect implies admission. Six concurrent
    // attempts plus the held connection stay within the eight-slot ceiling.
    for n in 1..=8 {
        let mut held = hold_body(&server).await;
        let (health_a, busy_a, health_b, busy_b, health_c, busy_c) = tokio::join!(
            server.request("GET", "/health", "", "text/plain"),
            server.raw(&raw),
            server.request("GET", "/health", "", "text/plain"),
            server.raw(&raw),
            server.request("GET", "/health", "", "text/plain"),
            server.raw(&raw),
        );
        for response in [health_a, health_b, health_c] {
            status(&response, 200);
            assert_eq!(payload(&response), r#"{"status":"ok"}"#);
        }
        for response in [busy_a, busy_b, busy_c] {
            error_contract(&response, 503, "busy", None);
        }
        held.write_all(format!("{n},7]").as_bytes()).await.unwrap();
        let answer = read_response(&mut held).await;
        status(&answer, 200);
        assert_eq!(payload(&answer), (n * 7).to_string());
        let marker = format!("wave-{n}");
        let response = server
            .request(
                "POST",
                "/echo",
                &format!(r#"["{marker}"]"#),
                "application/json",
            )
            .await;
        status(&response, 200);
        assert_eq!(payload(&response), format!(r#""{marker}""#));
    }
    server.stop().await;
    // Every wave: one initial refusal, 6 concurrent attempts, 1 held
    // invocation result, and 1 echo. Count only observed final responses.
    println!("F6C_E7A_MIXED waves=8 health=24 busy=32 multiply=8 echo=8 clean_shutdown=1");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn closure_independent_instances_and_restart_do_not_share_admission() {
    // Two separate local fixtures, each with its own listener and worker.
    let first = Server::start().await;
    let second = Server::start().await;
    assert_ne!(first.addr, second.addr);
    let held = hold_body(&first).await;
    let second_reply = second
        .request("POST", "/multiply", "[3,4]", "application/json")
        .await;
    status(&second_reply, 200);
    assert_eq!(payload(&second_reply), "12");
    drop(held);
    first.stop().await;
    let third = Server::start().await;
    let (reply_second, reply_third) = tokio::join!(
        second.request("POST", "/echo", r#"["second"]"#, "application/json"),
        third.request("POST", "/echo", r#"["third"]"#, "application/json"),
    );
    status(&reply_second, 200);
    assert_eq!(payload(&reply_second), r#""second""#);
    status(&reply_third, 200);
    assert_eq!(payload(&reply_third), r#""third""#);
    second.stop().await;
    third.stop().await;
}
