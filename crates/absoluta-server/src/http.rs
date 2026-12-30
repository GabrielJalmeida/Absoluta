//! F6c.5b: opt-in, loopback-only HTTP/1 fixture. Not a deployment server.
//!
//! A dedicated synchronous worker owns the checked program. A single permit
//! covers body collection, delivery and invocation; releasing the request
//! future does not release a permit still owned by the worker.

use std::future::Future;
use std::io;
use std::net::{Ipv4Addr, SocketAddr};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::thread;
use std::time::{Duration, Instant};

use absoluta_core::backend_codec::CodecLimits;
use absoluta_core::backend_contract::{ReturnKind, ScalarKind};
use absoluta_core::backend_control::{CancellationToken, ControlExit};
use absoluta_core::{
    CheckedProgram, FileId, SourceFile, check_program, lower_program, parse_program,
    resolve_program,
};
use axum::Router;
use axum::body::{Body, Bytes, to_bytes};
use axum::extract::{Request as HttpRequest, State};
use axum::http::{HeaderMap, HeaderValue, Method as HttpMethod, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::routing::any;
use axum::serve::Listener;
use http_body_util::LengthLimitError;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, mpsc, oneshot};
use tokio::time::{Sleep, sleep, timeout_at};
use tower::ServiceBuilder;

use crate::{DispatchError, Gateway, HEALTH_PATH, ManifestRoute, Method, Reply, Request};

const FIXTURE: &str = include_str!("../fixtures/local_http.abs");
// A single checked operator contract serves both routing and worker boot.
const ROUTES: [ManifestRoute<'static>; 3] = [
    ManifestRoute {
        path: "/multiply",
        root_name: "multiply",
        parameters: &[ScalarKind::Int, ScalarKind::Int],
        result: ReturnKind::Scalar(ScalarKind::Int),
    },
    ManifestRoute {
        path: "/echo",
        root_name: "echo",
        parameters: &[ScalarKind::Text],
        result: ReturnKind::Scalar(ScalarKind::Text),
    },
    ManifestRoute {
        path: "/fail",
        root_name: "fail",
        parameters: &[ScalarKind::Int],
        result: ReturnKind::Scalar(ScalarKind::Int),
    },
];
const REQUEST_BYTES: usize = 64 * 1024;
const CONNECTIONS: usize = 8;
const REQUEST_TIME: Duration = Duration::from_secs(2);
const CONNECTION_TIME: Duration = Duration::from_secs(5);

/// Restrict accepted sockets as well as admitted invocation bodies. The OS
/// listen backlog is separate from these permits. Each accepted stream has a
/// fixed lifetime, including idle or incomplete headers, not a sliding timer.
struct BoundedListener {
    inner: TcpListener,
    slots: Arc<Semaphore>,
    lifetime: Duration,
}

struct BoundedIo {
    stream: TcpStream,
    expiry: Pin<Box<Sleep>>,
    _slot: OwnedSemaphorePermit,
}

impl BoundedIo {
    fn poll_expiry(&mut self, cx: &mut Context<'_>) -> io::Result<()> {
        if self.expiry.as_mut().poll(cx).is_ready() {
            Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "local connection expired",
            ))
        } else {
            Ok(())
        }
    }
}

impl AsyncRead for BoundedIo {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        this.poll_expiry(cx)?;
        Pin::new(&mut this.stream).poll_read(cx, buf)
    }
}

impl AsyncWrite for BoundedIo {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        this.poll_expiry(cx)?;
        Pin::new(&mut this.stream).poll_write(cx, buf)
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        this.poll_expiry(cx)?;
        Pin::new(&mut this.stream).poll_flush(cx)
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().stream).poll_shutdown(cx)
    }
}

impl Listener for BoundedListener {
    type Io = BoundedIo;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        // The semaphore is private and is never closed.
        let slot = self
            .slots
            .clone()
            .acquire_owned()
            .await
            .expect("open slots");
        let (stream, addr) = Listener::accept(&mut self.inner).await;
        (
            BoundedIo {
                stream,
                expiry: Box::pin(sleep(self.lifetime)),
                _slot: slot,
            },
            addr,
        )
    }

    fn local_addr(&self) -> io::Result<Self::Addr> {
        self.inner.local_addr()
    }
}

struct Job {
    path: &'static str,
    body: Bytes,
    token: CancellationToken,
    deadline: Instant,
    reply: oneshot::Sender<Result<Reply, DispatchError>>,
    permit: OwnedSemaphorePermit,
}

#[derive(Debug, Clone, Copy)]
enum AdmissionError {
    Busy,
    Unavailable,
}

struct AppState {
    host: String,
    jobs: mpsc::Sender<Job>,
    flight: Arc<Semaphore>,
    // Short critical sections only; no I/O or await while locked. This is
    // the linearization point between final admission and shutdown.
    accepting: Mutex<bool>,
}

impl AppState {
    fn ready(&self) -> bool {
        self.accepting.lock().is_ok_and(|open| *open) && !self.jobs.is_closed()
    }

    fn close(&self) {
        if let Ok(mut open) = self.accepting.lock() {
            *open = false;
        }
    }

    fn enqueue(&self, job: Job) -> Result<(), AdmissionError> {
        let open = self
            .accepting
            .lock()
            .map_err(|_| AdmissionError::Unavailable)?;
        if !*open {
            return Err(AdmissionError::Unavailable);
        }
        self.jobs.try_send(job).map_err(|error| match error {
            mpsc::error::TrySendError::Full(_) => AdmissionError::Busy,
            mpsc::error::TrySendError::Closed(_) => AdmissionError::Unavailable,
        })
    }
}

struct CancelOnDrop(CancellationToken);

impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        self.0.cancel();
    }
}

fn checked_fixture() -> Option<CheckedProgram> {
    let source = SourceFile::from_bytes(
        FileId::new(1),
        "local_http.abs".into(),
        FIXTURE.as_bytes().to_vec(),
    )
    .ok()?;
    let resolved = resolve_program(lower_program(parse_program(&source).ok()?)).ok()?;
    check_program(resolved).ok()
}

fn worker(mut jobs: mpsc::Receiver<Job>, boot: oneshot::Sender<bool>) {
    let Some(program) = checked_fixture() else {
        let _ = boot.send(false);
        return;
    };
    let Ok(mut gateway) = Gateway::boot_manifest(&program, &ROUTES, CodecLimits::default()) else {
        let _ = boot.send(false);
        return;
    };
    if boot.send(true).is_err() {
        return;
    }
    while let Some(job) = jobs.blocking_recv() {
        let Job {
            path,
            body,
            token,
            deadline,
            reply,
            permit,
        } = job;
        let outcome = gateway.dispatch(
            Request {
                method: Method::Post,
                path,
                content_type: Some("application/json"),
                body: &body,
            },
            &token,
            deadline,
        );
        // Release only after the evaluator and body are no longer retained.
        drop(body);
        drop(permit);
        let _ = reply.send(outcome);
    }
    gateway.begin_drain();
    gateway.stop();
}

fn json(status: StatusCode, body: Body) -> Response {
    let mut response = Response::new(body);
    *response.status_mut() = status;
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    response
}

fn error(status: StatusCode, code: &'static str) -> Response {
    // Only calls with fixed ASCII codes in this module; never input text.
    json(status, Body::from(format!(r#"{{"error":"{code}"}}"#)))
}

fn unavailable() -> Response {
    error(StatusCode::SERVICE_UNAVAILABLE, "not-ready")
}

fn busy() -> Response {
    error(StatusCode::SERVICE_UNAVAILABLE, "busy")
}

fn deadline_error() -> Response {
    error(StatusCode::GATEWAY_TIMEOUT, "deadline")
}

fn method_error(allowed: &'static str) -> Response {
    let mut response = error(StatusCode::METHOD_NOT_ALLOWED, "method");
    response
        .headers_mut()
        .insert(header::ALLOW, HeaderValue::from_static(allowed));
    response
}

fn reply_response(result: Result<Reply, DispatchError>) -> Response {
    match result {
        Ok(Reply::Value(bytes)) => json(StatusCode::OK, Body::from(bytes)),
        Ok(Reply::Healthy) => json(StatusCode::OK, Body::from(r#"{"status":"ok"}"#)),
        Err(DispatchError::NotReady | DispatchError::Control(ControlExit::Cancelled)) => {
            unavailable()
        }
        Err(DispatchError::Control(ControlExit::DeadlineExceeded)) => deadline_error(),
        Err(DispatchError::NotFound) => error(StatusCode::NOT_FOUND, "route"),
        Err(DispatchError::MethodNotAllowed) => method_error("POST"),
        Err(DispatchError::UnsupportedMediaType) => {
            error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "media")
        }
        Err(DispatchError::UnexpectedBody | DispatchError::InvalidInput) => {
            error(StatusCode::BAD_REQUEST, "input")
        }
        Err(DispatchError::RequestTooLarge) => {
            error(StatusCode::PAYLOAD_TOO_LARGE, "request-limit")
        }
        Err(DispatchError::ExecutionFailed) => error(StatusCode::UNPROCESSABLE_ENTITY, "execution"),
        Err(DispatchError::ResponseTooLarge | DispatchError::Internal) => {
            error(StatusCode::INTERNAL_SERVER_ERROR, "internal")
        }
    }
}

fn one_header(headers: &HeaderMap, name: header::HeaderName) -> Option<&HeaderValue> {
    let all = headers.get_all(name);
    let mut values = all.iter();
    let first = values.next()?;
    values.next().is_none().then_some(first)
}

/// Tower-composed boundary shared by every route, including fallbacks.
/// Loopback is not authentication. This fixture refuses browser origins,
/// upgrades and nonliteral Host values; it does not implement CORS or TLS.
async fn boundaries(
    State(state): State<Arc<AppState>>,
    request: HttpRequest,
    next: Next,
) -> Response {
    let valid_host = one_header(request.headers(), header::HOST)
        .is_some_and(|host| host.as_bytes() == state.host.as_bytes());
    let mut response = if !valid_host
        || request.uri().scheme().is_some()
        || request.uri().authority().is_some()
        || request.headers().contains_key(header::ORIGIN)
        || request.headers().contains_key(header::UPGRADE)
    {
        error(StatusCode::BAD_REQUEST, "local-only")
    } else {
        next.run(request).await
    };
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
        .headers_mut()
        .insert(header::CONNECTION, HeaderValue::from_static("close"));
    response
}

#[derive(Clone, Copy)]
enum BodyFailure {
    Limit,
    Invalid,
    Deadline,
}

impl BodyFailure {
    fn response(self) -> Response {
        match self {
            Self::Limit => error(StatusCode::PAYLOAD_TOO_LARGE, "request-limit"),
            Self::Invalid => error(StatusCode::BAD_REQUEST, "input"),
            Self::Deadline => deadline_error(),
        }
    }
}

fn declared_length(headers: &HeaderMap) -> Option<u64> {
    one_header(headers, header::CONTENT_LENGTH)?
        .to_str()
        .ok()?
        .parse()
        .ok()
}

async fn read_body(body: Body, limit: usize, deadline: Instant) -> Result<Bytes, BodyFailure> {
    match timeout_at(deadline.into(), to_bytes(body, limit)).await {
        Err(_) => Err(BodyFailure::Deadline),
        Ok(Ok(bytes)) => {
            if Instant::now() >= deadline {
                Err(BodyFailure::Deadline)
            } else {
                Ok(bytes)
            }
        }
        Ok(Err(error)) => {
            if std::error::Error::source(&error)
                .is_some_and(|source| source.is::<LengthLimitError>())
            {
                Err(BodyFailure::Limit)
            } else {
                Err(BodyFailure::Invalid)
            }
        }
    }
}

async fn health(State(state): State<Arc<AppState>>, request: HttpRequest) -> Response {
    let deadline = Instant::now() + REQUEST_TIME;
    if request.uri().path_and_query().map(|value| value.as_str()) != Some(HEALTH_PATH) {
        return error(StatusCode::NOT_FOUND, "route");
    }
    if request.method() != HttpMethod::GET {
        return method_error("GET");
    }
    if declared_length(request.headers()).is_some_and(|length| length != 0) {
        return error(StatusCode::BAD_REQUEST, "input");
    }
    match read_body(request.into_body(), 1, deadline).await {
        Ok(bytes) if bytes.is_empty() && state.ready() => reply_response(Ok(Reply::Healthy)),
        Ok(bytes) if bytes.is_empty() => unavailable(),
        Ok(_) | Err(BodyFailure::Limit) => error(StatusCode::BAD_REQUEST, "input"),
        Err(failure) => failure.response(),
    }
}

async fn invoke(State(state): State<Arc<AppState>>, request: HttpRequest) -> Response {
    // Start the request's original monotonic deadline before reading any body.
    let deadline = Instant::now() + REQUEST_TIME;
    let path = request.uri().path_and_query().map(|value| value.as_str());
    let Some(path) = ROUTES
        .iter()
        .map(|route| route.path)
        .find(|&name| Some(name) == path)
    else {
        return error(StatusCode::NOT_FOUND, "route");
    };
    if request.method() != HttpMethod::POST {
        return method_error("POST");
    }
    if !state.ready() {
        return unavailable();
    }
    if declared_length(request.headers()).is_some_and(|length| length > REQUEST_BYTES as u64) {
        return error(StatusCode::PAYLOAD_TOO_LARGE, "request-limit");
    }
    if !one_header(request.headers(), header::CONTENT_TYPE)
        .is_some_and(|value| value.as_bytes() == b"application/json")
        || request.headers().contains_key(header::CONTENT_ENCODING)
    {
        return error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "media");
    }
    // No waiting queue of materialized bodies. A spare connection may return
    // Busy even while the admitted caller is still sending its body.
    let Ok(permit) = state.flight.clone().try_acquire_owned() else {
        return busy();
    };
    let body = match read_body(request.into_body(), REQUEST_BYTES, deadline).await {
        Ok(body) => body,
        Err(failure) => return failure.response(),
    };
    let cancellation = CancelOnDrop(CancellationToken::new());
    let (reply, result) = oneshot::channel();
    let job = Job {
        path,
        body,
        token: cancellation.0.clone(),
        deadline,
        reply,
        permit,
    };
    if let Err(error) = state.enqueue(job) {
        return match error {
            AdmissionError::Busy => busy(),
            AdmissionError::Unavailable => unavailable(),
        };
    }
    match timeout_at(deadline.into(), result).await {
        Ok(Ok(outcome)) if Instant::now() < deadline => reply_response(outcome),
        Ok(Err(_)) => unavailable(),
        Ok(Ok(_)) | Err(_) => deadline_error(),
    }
}

async fn unknown() -> Response {
    error(StatusCode::NOT_FOUND, "route")
}

fn router(state: Arc<AppState>) -> Router {
    let mut app = Router::new().route(HEALTH_PATH, any(health));
    for route in ROUTES {
        app = app.route(route.path, any(invoke));
    }
    app.fallback(unknown)
        .layer(
            ServiceBuilder::new().layer(middleware::from_fn_with_state(state.clone(), boundaries)),
        )
        .with_state(state)
}

async fn join_worker(handle: thread::JoinHandle<()>) -> io::Result<()> {
    tokio::task::spawn_blocking(move || handle.join())
        .await
        .map_err(|_| io::Error::other("worker join task failed"))?
        .map_err(|_| io::Error::other("local worker panicked"))
}

/// Run the fixed synthetic fixture on a kernel-selected IPv4 loopback port.
/// Caller must signal shutdown (or drop its sender) and await this future.
/// A ready address is published only after all checked routes pass boot.
/// This is not a configurable listener, public API contract or sandbox.
pub async fn serve_fixture(
    ready: oneshot::Sender<SocketAddr>,
    shutdown: oneshot::Receiver<()>,
) -> io::Result<()> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let addr = listener.local_addr()?;
    let listener = BoundedListener {
        inner: listener,
        slots: Arc::new(Semaphore::new(CONNECTIONS)),
        lifetime: CONNECTION_TIME,
    };
    let (send, receive) = mpsc::channel(1);
    let (boot, booted) = oneshot::channel();
    let handle = thread::Builder::new()
        .name("absoluta-local-1".into())
        .spawn(move || worker(receive, boot))?;
    if !matches!(booted.await, Ok(true)) {
        drop(send);
        join_worker(handle).await?;
        return Err(io::Error::other("local fixture boot failed"));
    }
    let state = Arc::new(AppState {
        host: addr.to_string(),
        jobs: send,
        flight: Arc::new(Semaphore::new(1)),
        accepting: Mutex::new(true),
    });
    if ready.send(addr).is_err() {
        state.close();
        drop(state);
        join_worker(handle).await?;
        return Err(io::Error::other("ready receiver dropped"));
    }
    let draining = state.clone();
    let result = axum::serve(listener, router(state.clone()))
        .with_graceful_shutdown(async move {
            let _ = shutdown.await;
            draining.close();
        })
        .await;
    state.close();
    drop(state);
    join_worker(handle).await?;
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncReadExt;
    use tokio::time::timeout;

    #[tokio::test]
    async fn connection_permit_is_held_until_io_drops() {
        let inner = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let addr = inner.local_addr().unwrap();
        let mut listener = BoundedListener {
            inner,
            slots: Arc::new(Semaphore::new(1)),
            lifetime: Duration::from_secs(5),
        };
        let _first_client = TcpStream::connect(addr).await.unwrap();
        let (first, _) = listener.accept().await;
        let _second_client = TcpStream::connect(addr).await.unwrap();
        assert!(
            timeout(Duration::from_millis(50), listener.accept())
                .await
                .is_err()
        );
        drop(first);
        let _second = timeout(Duration::from_secs(2), listener.accept())
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn incomplete_connection_has_absolute_expiry() {
        let inner = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let addr = inner.local_addr().unwrap();
        let mut listener = BoundedListener {
            inner,
            slots: Arc::new(Semaphore::new(1)),
            lifetime: Duration::from_millis(50),
        };
        let _client = TcpStream::connect(addr).await.unwrap();
        let (mut stream, _) = listener.accept().await;
        let mut byte = [0];
        assert_eq!(
            timeout(Duration::from_secs(2), stream.read(&mut byte))
                .await
                .unwrap()
                .unwrap_err()
                .kind(),
            io::ErrorKind::TimedOut
        );
    }

    fn isolated_state() -> (AppState, mpsc::Receiver<Job>) {
        let (send, receive) = mpsc::channel(1);
        (
            AppState {
                host: "127.0.0.1:1".into(),
                jobs: send,
                flight: Arc::new(Semaphore::new(1)),
                accepting: Mutex::new(true),
            },
            receive,
        )
    }

    fn queued_job(
        state: &AppState,
        token: CancellationToken,
    ) -> (Job, oneshot::Receiver<Result<Reply, DispatchError>>) {
        let (reply, receive) = oneshot::channel();
        let job = Job {
            path: "/multiply",
            body: Bytes::from_static(b"[6,7]"),
            token,
            deadline: Instant::now() + REQUEST_TIME,
            reply,
            permit: state.flight.clone().try_acquire_owned().unwrap(),
        };
        (job, receive)
    }

    #[test]
    fn abandoned_request_signals_control_but_job_retains_reservation() {
        let (state, mut receive) = isolated_state();
        let cancellation = CancelOnDrop(CancellationToken::new());
        let (job, result) = queued_job(&state, cancellation.0.clone());
        state.enqueue(job).unwrap();
        drop(result);
        drop(cancellation);
        assert_eq!(state.flight.available_permits(), 0);
        assert!(state.flight.clone().try_acquire_owned().is_err());
        let job = receive.try_recv().unwrap();
        assert!(job.token.is_cancelled());
        assert_eq!(job.body, Bytes::from_static(b"[6,7]"));
        assert_eq!(state.flight.available_permits(), 0);
        drop(job);
        assert_eq!(state.flight.available_permits(), 1);
    }

    #[test]
    fn shutdown_prevents_a_late_enqueue_and_returns_its_permit() {
        let (state, mut receive) = isolated_state();
        assert!(state.ready());
        let (job, _) = queued_job(&state, CancellationToken::new());
        // A handler can own a permit before shutdown. Closing admission
        // first must prevent it from entering the worker afterwards.
        state.close();
        assert!(!state.ready());
        assert!(matches!(
            state.enqueue(job),
            Err(AdmissionError::Unavailable)
        ));
        assert!(matches!(
            receive.try_recv(),
            Err(mpsc::error::TryRecvError::Empty)
        ));
        assert_eq!(state.flight.available_permits(), 1);
    }

    #[test]
    fn missing_worker_fails_readiness_and_releases_refused_job() {
        let (state, receive) = isolated_state();
        let (job, _) = queued_job(&state, CancellationToken::new());
        drop(receive);
        assert!(!state.ready());
        assert!(matches!(
            state.enqueue(job),
            Err(AdmissionError::Unavailable)
        ));
        assert_eq!(state.flight.available_permits(), 1);
    }

    #[tokio::test]
    async fn all_gateway_failures_have_fixed_redacted_http_contracts() {
        use DispatchError::*;
        let cases = [
            (NotReady, 503, "not-ready"),
            (NotFound, 404, "route"),
            (MethodNotAllowed, 405, "method"),
            (UnexpectedBody, 400, "input"),
            (UnsupportedMediaType, 415, "media"),
            (InvalidInput, 400, "input"),
            (RequestTooLarge, 413, "request-limit"),
            (ResponseTooLarge, 500, "internal"),
            (ExecutionFailed, 422, "execution"),
            (Control(ControlExit::Cancelled), 503, "not-ready"),
            (Control(ControlExit::DeadlineExceeded), 504, "deadline"),
            (Internal, 500, "internal"),
        ];
        for (failure, status, code) in cases {
            let response = reply_response(Err(failure));
            assert_eq!(response.status().as_u16(), status);
            assert_eq!(
                response.headers().get(header::CONTENT_TYPE).unwrap(),
                "application/json"
            );
            if status == 405 {
                assert_eq!(response.headers().get(header::ALLOW).unwrap(), "POST");
            }
            let bytes = to_bytes(response.into_body(), 128).await.unwrap();
            let expected = format!(r#"{{"error":"{code}"}}"#);
            assert_eq!(bytes.as_ref(), expected.as_bytes());
        }
    }

    #[tokio::test]
    async fn dedicated_worker_rejects_controlled_jobs_recovers_and_joins() {
        let (state, receive) = isolated_state();
        let (boot, booted) = oneshot::channel();
        let handle = thread::spawn(move || worker(receive, boot));
        assert!(
            timeout(Duration::from_secs(5), booted)
                .await
                .unwrap()
                .unwrap()
        );

        let token = CancellationToken::new();
        token.cancel();
        let (job, result) = queued_job(&state, token);
        state.enqueue(job).unwrap();
        assert_eq!(
            timeout(Duration::from_secs(5), result)
                .await
                .unwrap()
                .unwrap(),
            Err(DispatchError::Control(ControlExit::Cancelled))
        );
        assert_eq!(state.flight.available_permits(), 1);

        let (mut job, result) = queued_job(&state, CancellationToken::new());
        job.deadline = Instant::now();
        state.enqueue(job).unwrap();
        assert_eq!(
            timeout(Duration::from_secs(5), result)
                .await
                .unwrap()
                .unwrap(),
            Err(DispatchError::Control(ControlExit::DeadlineExceeded))
        );
        assert_eq!(state.flight.available_permits(), 1);

        let (job, result) = queued_job(&state, CancellationToken::new());
        state.enqueue(job).unwrap();
        assert_eq!(
            timeout(Duration::from_secs(5), result)
                .await
                .unwrap()
                .unwrap(),
            Ok(Reply::Value(b"42".to_vec()))
        );
        assert_eq!(state.flight.available_permits(), 1);
        state.close();
        drop(state);
        timeout(Duration::from_secs(5), join_worker(handle))
            .await
            .unwrap()
            .unwrap();
    }
}
