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
use absoluta_core::backend_project::ModuleProject;
use absoluta_core::{
    CheckedProgram, FileId, SourceFile, check_program, lower_program, parse_program,
    resolve_program,
};
use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::{Request as HttpRequest, State};
use axum::http::{HeaderMap, HeaderValue, Method as HttpMethod, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::routing::any;
use axum::serve::Listener;
use http_body_util::{BodyExt, LengthLimitError, Limited};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, mpsc, oneshot};
use tokio::time::{Sleep, sleep, timeout_at};
use tower::ServiceBuilder;

mod metrics;
pub use metrics::{HttpMetrics, HttpMetricsSnapshot};

#[cfg(feature = "local-postgres-probe")]
mod persistent;
#[cfg(feature = "local-postgres-probe")]
pub use persistent::serve_persistent_fixture;

use crate::contract::DOMAIN_ROUTES;
use crate::domain::DomainGateway;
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
const DOMAIN_FIXTURE: &str = include_str!("../fixtures/domain_http.abs");
#[derive(Clone, Copy)]
enum Fixture {
    Scalar,
    Domain,
    #[cfg(feature = "local-postgres-probe")]
    Persistent,
}

enum WorkerKind {
    Scalar,
    Domain,
    #[cfg(feature = "local-postgres-probe")]
    Persistent(persistent::PersistentFixture),
}

impl WorkerKind {
    fn fixture(&self) -> Fixture {
        match self {
            Self::Scalar => Fixture::Scalar,
            Self::Domain => Fixture::Domain,
            #[cfg(feature = "local-postgres-probe")]
            Self::Persistent(_) => Fixture::Persistent,
        }
    }
}

impl Fixture {
    fn paths(self) -> Vec<&'static str> {
        match self {
            Self::Scalar => ROUTES.iter().map(|route| route.path).collect(),
            Self::Domain => DOMAIN_ROUTES.iter().map(|route| route.path).collect(),
            #[cfg(feature = "local-postgres-probe")]
            Self::Persistent => crate::contract::candidate_routes()
                .into_iter()
                .map(|route| route.path)
                .collect(),
        }
    }

    fn find_path(self, path: Option<&str>) -> Option<&'static str> {
        match self {
            Self::Scalar => ROUTES
                .iter()
                .map(|route| route.path)
                .find(|&name| Some(name) == path),
            Self::Domain => DOMAIN_ROUTES
                .iter()
                .map(|route| route.path)
                .find(|&name| Some(name) == path),
            #[cfg(feature = "local-postgres-probe")]
            Self::Persistent => crate::contract::candidate_routes()
                .into_iter()
                .map(|route| route.path)
                .find(|&name| Some(name) == path),
        }
    }
}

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
        let this = self.get_mut();
        this.poll_expiry(cx)?;
        Pin::new(&mut this.stream).poll_shutdown(cx)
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
    method: Method,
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
    fixture: Fixture,
    host: String,
    flight: Arc<Semaphore>,
    metrics: Option<HttpMetrics>,
    // The only sender is owned by the admission gate. Closing it also
    // disconnects the worker, even if connection tasks retain AppState.
    // Short critical sections only: no I/O or await while locked.
    jobs: Mutex<Option<mpsc::Sender<Job>>>,
}

impl AppState {
    fn ready(&self) -> bool {
        self.jobs
            .lock()
            .is_ok_and(|sender| sender.as_ref().is_some_and(|jobs| !jobs.is_closed()))
    }

    fn close(&self) {
        let mut sender = self.jobs.lock().unwrap_or_else(|error| error.into_inner());
        drop(sender.take());
    }

    fn enqueue(&self, job: Job) -> Result<(), AdmissionError> {
        let sender = self.jobs.lock().map_err(|_| AdmissionError::Unavailable)?;
        let jobs = sender.as_ref().ok_or(AdmissionError::Unavailable)?;
        jobs.try_send(job).map_err(|error| match error {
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

fn serve_jobs(
    mut jobs: mpsc::Receiver<Job>,
    boot: oneshot::Sender<bool>,
    mut dispatch: impl FnMut(Request<'_>, &CancellationToken, Instant) -> Result<Reply, DispatchError>,
) {
    if boot.send(true).is_err() {
        return;
    }
    while let Some(job) = jobs.blocking_recv() {
        let Job {
            method,
            path,
            body,
            token,
            deadline,
            reply,
            permit,
        } = job;
        let outcome = dispatch(
            Request {
                method,
                path,
                content_type: (method == Method::Post).then_some("application/json"),
                body: &body,
            },
            &token,
            deadline,
        );
        // Retain the original permit until execution and the request body end.
        drop(body);
        drop(permit);
        let _ = reply.send(outcome);
    }
}

fn worker(jobs: mpsc::Receiver<Job>, boot: oneshot::Sender<bool>) {
    let Some(program) = checked_fixture() else {
        let _ = boot.send(false);
        return;
    };
    let Ok(mut gateway) = Gateway::boot_manifest(&program, &ROUTES, CodecLimits::default()) else {
        let _ = boot.send(false);
        return;
    };
    serve_jobs(jobs, boot, |request, token, deadline| {
        gateway.dispatch(request, token, deadline)
    });
    gateway.begin_drain();
    gateway.stop();
}

fn domain_worker(jobs: mpsc::Receiver<Job>, boot: oneshot::Sender<bool>) {
    let exports: Vec<_> = DOMAIN_ROUTES.iter().map(|route| route.root).collect();
    let Ok(project) = ModuleProject::load_with("estoque", &exports, |name, limit| {
        (name == "estoque.abs" && DOMAIN_FIXTURE.len() <= limit)
            .then(|| DOMAIN_FIXTURE.as_bytes().to_vec())
    }) else {
        let _ = boot.send(false);
        return;
    };
    let Ok(mut gateway) =
        DomainGateway::boot_manifest(&project, &DOMAIN_ROUTES, CodecLimits::default())
    else {
        let _ = boot.send(false);
        return;
    };
    serve_jobs(jobs, boot, |request, token, deadline| {
        gateway.dispatch(request, token, deadline)
    });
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

/// Fixed experimental response vocabulary. No caller data may become an
/// error code, status or Allow header. This is not a stable public schema.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WireError {
    LocalOnly,
    Input,
    Route,
    MethodGet,
    MethodPost,
    Media,
    RequestLimit,
    Execution,
    Internal,
    Busy,
    NotReady,
    Deadline,
}

impl WireError {
    fn response(self) -> Response {
        let (status, code, allow) = match self {
            Self::LocalOnly => (StatusCode::BAD_REQUEST, "local-only", None),
            Self::Input => (StatusCode::BAD_REQUEST, "input", None),
            Self::Route => (StatusCode::NOT_FOUND, "route", None),
            Self::MethodGet => (StatusCode::METHOD_NOT_ALLOWED, "method", Some("GET")),
            Self::MethodPost => (StatusCode::METHOD_NOT_ALLOWED, "method", Some("POST")),
            Self::Media => (StatusCode::UNSUPPORTED_MEDIA_TYPE, "media", None),
            Self::RequestLimit => (StatusCode::PAYLOAD_TOO_LARGE, "request-limit", None),
            Self::Execution => (StatusCode::UNPROCESSABLE_ENTITY, "execution", None),
            Self::Internal => (StatusCode::INTERNAL_SERVER_ERROR, "internal", None),
            Self::Busy => (StatusCode::SERVICE_UNAVAILABLE, "busy", None),
            Self::NotReady => (StatusCode::SERVICE_UNAVAILABLE, "not-ready", None),
            Self::Deadline => (StatusCode::GATEWAY_TIMEOUT, "deadline", None),
        };
        let mut response = json(status, Body::from(format!(r#"{{"error":"{code}"}}"#)));
        if let Some(allow) = allow {
            response
                .headers_mut()
                .insert(header::ALLOW, HeaderValue::from_static(allow));
        }
        response
    }
}

fn reply_response(result: Result<Reply, DispatchError>) -> Response {
    let failure = match result {
        Ok(Reply::Value(bytes)) => return json(StatusCode::OK, Body::from(bytes)),
        Ok(Reply::Healthy) => return json(StatusCode::OK, Body::from(r#"{"status":"ok"}"#)),
        Err(DispatchError::NotReady | DispatchError::Control(ControlExit::Cancelled)) => {
            WireError::NotReady
        }
        Err(DispatchError::Control(ControlExit::DeadlineExceeded)) => WireError::Deadline,
        Err(DispatchError::NotFound) => WireError::Route,
        Err(DispatchError::MethodNotAllowed) => WireError::MethodPost,
        Err(DispatchError::UnsupportedMediaType) => WireError::Media,
        Err(DispatchError::UnexpectedBody | DispatchError::InvalidInput) => WireError::Input,
        Err(DispatchError::RequestTooLarge) => WireError::RequestLimit,
        Err(DispatchError::ExecutionFailed) => WireError::Execution,
        Err(DispatchError::ResponseTooLarge | DispatchError::Internal) => WireError::Internal,
    };
    failure.response()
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
    let observation = state.metrics.as_ref().map(HttpMetrics::begin);
    let valid_host = one_header(request.headers(), header::HOST)
        .is_some_and(|host| host.as_bytes() == state.host.as_bytes());
    let mut response = if !valid_host
        || request.uri().scheme().is_some()
        || request.uri().authority().is_some()
        || request.headers().contains_key(header::ORIGIN)
        || request.headers().contains_key(header::UPGRADE)
    {
        WireError::LocalOnly.response()
    } else {
        next.run(request).await
    };
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    // These apply only to responses that reach the application boundary;
    // Hyper may reject malformed HTTP before it invokes our middleware.
    response.headers_mut().insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    response
        .headers_mut()
        .insert("referrer-policy", HeaderValue::from_static("no-referrer"));
    response
        .headers_mut()
        .insert(header::CONNECTION, HeaderValue::from_static("close"));
    if let Some(observation) = observation {
        observation.complete(response.status().as_u16());
    }
    response
}

/// Validate the framing metadata still visible after Hyper's HTTP parser.
/// Hyper may reject or normalize fields before this boundary; never claim
/// to see raw wire headers here. The fixture accepts fixed length or a
/// single chunked coding, not advertised trailer fields or other codings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RequestFraming {
    Fixed(u64),
    Chunked,
}

impl RequestFraming {
    fn from_headers(headers: &HeaderMap) -> Result<Self, WireError> {
        let has_length = headers.contains_key(header::CONTENT_LENGTH);
        let has_transfer = headers.contains_key(header::TRANSFER_ENCODING);
        if (has_length && has_transfer) || headers.contains_key(header::TRAILER) {
            return Err(WireError::Input);
        }
        if has_length {
            let length = one_header(headers, header::CONTENT_LENGTH).ok_or(WireError::Input)?;
            let bytes = length.as_bytes();
            if bytes.is_empty() || !bytes.iter().all(u8::is_ascii_digit) {
                return Err(WireError::Input);
            }
            let length = length
                .to_str()
                .ok()
                .and_then(|value| value.parse::<u64>().ok())
                .ok_or(WireError::Input)?;
            return Ok(Self::Fixed(length));
        }
        if has_transfer {
            let coding = one_header(headers, header::TRANSFER_ENCODING).ok_or(WireError::Input)?;
            return if coding.as_bytes().eq_ignore_ascii_case(b"chunked") {
                Ok(Self::Chunked)
            } else {
                Err(WireError::Input)
            };
        }
        // HTTP request bodies without framing have zero bytes.
        Ok(Self::Fixed(0))
    }

    fn accepts(self, bytes: usize) -> bool {
        match self {
            Self::Fixed(length) => length == bytes as u64,
            Self::Chunked => true,
        }
    }
}

async fn read_body(
    body: Body,
    framing: RequestFraming,
    limit: usize,
    deadline: Instant,
) -> Result<Bytes, WireError> {
    // Keep the existing byte cap and original deadline. Unlike to_bytes,
    // inspecting Collected lets the adapter refuse delivered trailers.
    match timeout_at(deadline.into(), Limited::new(body, limit).collect()).await {
        Err(_) => Err(WireError::Deadline),
        Ok(Ok(collected)) => {
            if collected.trailers().is_some() {
                return Err(WireError::Input);
            }
            let bytes = collected.to_bytes();
            if Instant::now() >= deadline {
                Err(WireError::Deadline)
            } else if !framing.accepts(bytes.len()) {
                Err(WireError::Input)
            } else {
                Ok(bytes)
            }
        }
        Ok(Err(error)) if error.is::<LengthLimitError>() => Err(WireError::RequestLimit),
        Ok(Err(_)) => Err(WireError::Input),
    }
}

async fn health(State(state): State<Arc<AppState>>, request: HttpRequest) -> Response {
    let deadline = Instant::now() + REQUEST_TIME;
    if request.uri().path_and_query().map(|value| value.as_str()) != Some(HEALTH_PATH) {
        return WireError::Route.response();
    }
    if request.method() != HttpMethod::GET {
        return WireError::MethodGet.response();
    }
    // The health check requires a known empty body; chunked requests are
    // unnecessary here and cannot make readiness wait for a terminator.
    if RequestFraming::from_headers(request.headers()) != Ok(RequestFraming::Fixed(0)) {
        return WireError::Input.response();
    }
    match read_body(request.into_body(), RequestFraming::Fixed(0), 1, deadline).await {
        #[cfg(feature = "local-postgres-probe")]
        Ok(body) if matches!(state.fixture, Fixture::Persistent) => {
            if !state.ready() {
                return WireError::NotReady.response();
            }
            let Ok(permit) = state.flight.clone().try_acquire_owned() else {
                return WireError::Busy.response();
            };
            submit(&state, Method::Get, HEALTH_PATH, body, deadline, permit).await
        }
        Ok(_) if state.ready() => reply_response(Ok(Reply::Healthy)),
        Ok(_) => WireError::NotReady.response(),
        Err(WireError::RequestLimit) => WireError::Input.response(),
        Err(failure) => failure.response(),
    }
}

async fn invoke(State(state): State<Arc<AppState>>, request: HttpRequest) -> Response {
    // Start the request's original monotonic deadline before reading any body.
    let deadline = Instant::now() + REQUEST_TIME;
    let path = request.uri().path_and_query().map(|value| value.as_str());
    let Some(path) = state.fixture.find_path(path) else {
        return WireError::Route.response();
    };
    if request.method() != HttpMethod::POST {
        return WireError::MethodPost.response();
    }
    if !state.ready() {
        return WireError::NotReady.response();
    }
    let framing = match RequestFraming::from_headers(request.headers()) {
        Ok(framing) => framing,
        Err(failure) => return failure.response(),
    };
    if matches!(framing, RequestFraming::Fixed(length) if length > REQUEST_BYTES as u64) {
        return WireError::RequestLimit.response();
    }
    if !one_header(request.headers(), header::CONTENT_TYPE)
        .is_some_and(|value| value.as_bytes() == b"application/json")
        || request.headers().contains_key(header::CONTENT_ENCODING)
    {
        return WireError::Media.response();
    }
    // No waiting queue of materialized bodies. A spare connection may return
    // Busy even while the admitted caller is still sending its body.
    let Ok(permit) = state.flight.clone().try_acquire_owned() else {
        return WireError::Busy.response();
    };
    let body = match read_body(request.into_body(), framing, REQUEST_BYTES, deadline).await {
        Ok(body) => body,
        Err(failure) => return failure.response(),
    };
    submit(&state, Method::Post, path, body, deadline, permit).await
}

async fn submit(
    state: &AppState,
    method: Method,
    path: &'static str,
    body: Bytes,
    deadline: Instant,
    permit: OwnedSemaphorePermit,
) -> Response {
    let cancellation = CancelOnDrop(CancellationToken::new());
    let (reply, result) = oneshot::channel();
    let job = Job {
        method,
        path,
        body,
        token: cancellation.0.clone(),
        deadline,
        reply,
        permit,
    };
    if let Err(error) = state.enqueue(job) {
        return match error {
            AdmissionError::Busy => WireError::Busy.response(),
            AdmissionError::Unavailable => WireError::NotReady.response(),
        };
    }
    match timeout_at(deadline.into(), result).await {
        Ok(Ok(outcome)) if Instant::now() < deadline => reply_response(outcome),
        Ok(Err(_)) => WireError::NotReady.response(),
        Ok(Ok(_)) | Err(_) => WireError::Deadline.response(),
    }
}

async fn unknown() -> Response {
    WireError::Route.response()
}

fn router(state: Arc<AppState>) -> Router {
    let mut app = Router::new().route(HEALTH_PATH, any(health));
    for path in state.fixture.paths() {
        app = app.route(path, any(invoke));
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

// Observe both reservation pools after acceptance has stopped and the
// worker has joined. A shared absolute cleanup deadline prevents a silent
// success if either pool retains a reservation. This is logical accounting,
// not a heap, process-tree, runtime-teardown or wall-clock guarantee.
async fn verify_drained(
    slots: Arc<Semaphore>,
    flight: Arc<Semaphore>,
    deadline: Instant,
) -> io::Result<()> {
    let _sockets = timeout_at(
        deadline.into(),
        slots.acquire_many_owned(CONNECTIONS as u32),
    )
    .await
    .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "local socket cleanup unconfirmed"))?
    .map_err(|_| io::Error::other("local socket accounting closed"))?;
    let _invocation = timeout_at(deadline.into(), flight.acquire_owned())
        .await
        .map_err(|_| {
            io::Error::new(
                io::ErrorKind::TimedOut,
                "local invocation cleanup unconfirmed",
            )
        })?
        .map_err(|_| io::Error::other("local invocation accounting closed"))?;
    if Instant::now() >= deadline {
        return Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "local cleanup observation deadline exceeded",
        ));
    }
    Ok(())
}

/// Run the fixed synthetic fixture on a kernel-selected IPv4 loopback port.
/// Signal shutdown (or drop its sender) and await this future to observe
/// cleanup and worker join. Dropping this future also signals its private
/// supervisor to drain, provided the Tokio runtime remains running.
/// Aborting the caller does not itself await or report cleanup.
/// A ready address is published only after all checked routes pass boot.
/// This is not a configurable listener, public API contract or sandbox.
pub async fn serve_fixture(
    ready: oneshot::Sender<SocketAddr>,
    shutdown: oneshot::Receiver<()>,
) -> io::Result<()> {
    serve_kind(ready, shutdown, WorkerKind::Scalar).await
}

/// Run the separate fixed, synthetic domain contract, with the same local-only
/// supervisor, absolute deadlines, socket/flight permits and drain semantics.
pub async fn serve_domain_fixture(
    ready: oneshot::Sender<SocketAddr>,
    shutdown: oneshot::Receiver<()>,
) -> io::Result<()> {
    serve_kind(ready, shutdown, WorkerKind::Domain).await
}

/// Start the same domain fixture with a new, read-only operator metrics handle.
/// Only the returned future owns the fixture. There is no metrics route,
/// shared global registry, or change to admission, deadlines or wire shape.
pub fn serve_domain_fixture_observed(
    ready: oneshot::Sender<SocketAddr>,
    shutdown: oneshot::Receiver<()>,
) -> (HttpMetrics, impl Future<Output = io::Result<()>>) {
    let metrics = HttpMetrics::new();
    let server = serve_kind_observed(ready, shutdown, WorkerKind::Domain, Some(metrics.clone()));
    (metrics, server)
}

async fn serve_kind(
    ready: oneshot::Sender<SocketAddr>,
    shutdown: oneshot::Receiver<()>,
    kind: WorkerKind,
) -> io::Result<()> {
    serve_kind_observed(ready, shutdown, kind, None).await
}

async fn serve_kind_observed(
    ready: oneshot::Sender<SocketAddr>,
    shutdown: oneshot::Receiver<()>,
    kind: WorkerKind,
    metrics: Option<HttpMetrics>,
) -> io::Result<()> {
    let (owner, abandoned) = oneshot::channel();
    let supervisor = tokio::spawn(serve_supervised(ready, shutdown, abandoned, kind, metrics));
    // Dropping a Tokio JoinHandle detaches the supervisor, not its worker.
    // The owner sender remains live until the caller completes or is dropped.
    let result = supervisor.await;
    drop(owner);
    result.map_err(|_| io::Error::other("local supervisor task failed"))?
}

async fn shutdown_requested(
    shutdown: &mut oneshot::Receiver<()>,
    abandoned: &mut oneshot::Receiver<()>,
) {
    tokio::select! {
        biased;
        _ = abandoned => {},
        _ = shutdown => {},
    }
}

async fn serve_supervised(
    ready: oneshot::Sender<SocketAddr>,
    mut shutdown: oneshot::Receiver<()>,
    mut abandoned: oneshot::Receiver<()>,
    kind: WorkerKind,
    metrics: Option<HttpMetrics>,
) -> io::Result<()> {
    let fixture = kind.fixture();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let addr = listener.local_addr()?;
    let slots = Arc::new(Semaphore::new(CONNECTIONS));
    let listener = BoundedListener {
        inner: listener,
        slots: slots.clone(),
        lifetime: CONNECTION_TIME,
    };
    let (send, receive) = mpsc::channel(1);
    let (boot, booted) = oneshot::channel();
    let handle = thread::Builder::new()
        .name("absoluta-local-1".into())
        .spawn(move || match kind {
            WorkerKind::Scalar => worker(receive, boot),
            WorkerKind::Domain => domain_worker(receive, boot),
            #[cfg(feature = "local-postgres-probe")]
            WorkerKind::Persistent(config) => persistent::worker(receive, boot, config),
        })?;
    // Prefer a previously observed stop over readiness. If stopping during
    // boot, disconnect the channel and still join the dedicated worker.
    let boot_result = tokio::select! {
        biased;
        _ = shutdown_requested(&mut shutdown, &mut abandoned) => None,
        result = booted => Some(matches!(result, Ok(true))),
    };
    if boot_result != Some(true) {
        drop(listener);
        drop(send);
        join_worker(handle).await?;
        return if boot_result.is_none() {
            Ok(())
        } else {
            Err(io::Error::other("local fixture boot failed"))
        };
    }
    let state = Arc::new(AppState {
        fixture,
        host: addr.to_string(),
        flight: Arc::new(Semaphore::new(1)),
        metrics,
        jobs: Mutex::new(Some(send)),
    });
    if ready.send(addr).is_err() {
        state.close();
        drop(listener);
        join_worker(handle).await?;
        return Err(io::Error::other("ready receiver dropped"));
    }
    let draining = state.clone();
    let result = axum::serve(listener, router(state.clone()))
        .with_graceful_shutdown(async move {
            shutdown_requested(&mut shutdown, &mut abandoned).await;
            draining.close();
        })
        .await;
    state.close();
    let flight = state.flight.clone();
    drop(state);
    join_worker(handle).await?;
    verify_drained(slots, flight, Instant::now() + CONNECTION_TIME).await?;
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::to_bytes;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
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

    #[tokio::test]
    async fn all_eight_socket_slots_are_reserved_until_io_drops() {
        let inner = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let addr = inner.local_addr().unwrap();
        let slots = Arc::new(Semaphore::new(CONNECTIONS));
        let mut listener = BoundedListener {
            inner,
            slots: slots.clone(),
            lifetime: CONNECTION_TIME,
        };
        let mut clients = Vec::new();
        let mut accepted = Vec::new();
        for _ in 0..CONNECTIONS {
            clients.push(TcpStream::connect(addr).await.unwrap());
            accepted.push(listener.accept().await.0);
        }
        assert_eq!(slots.available_permits(), 0);
        clients.push(TcpStream::connect(addr).await.unwrap());
        assert!(
            timeout(Duration::from_millis(50), listener.accept())
                .await
                .is_err()
        );
        assert_eq!(slots.available_permits(), 0);
        drop(accepted.pop().unwrap());
        accepted.push(
            timeout(Duration::from_secs(2), listener.accept())
                .await
                .unwrap()
                .0,
        );
        assert_eq!(slots.available_permits(), 0);
        drop(accepted);
        assert_eq!(slots.available_permits(), CONNECTIONS);
    }

    #[tokio::test]
    async fn expired_connection_refuses_every_io_path() {
        let inner = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let addr = inner.local_addr().unwrap();
        let slots = Arc::new(Semaphore::new(1));
        let mut listener = BoundedListener {
            inner,
            slots: slots.clone(),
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
        assert_eq!(
            stream.write(b"x").await.unwrap_err().kind(),
            io::ErrorKind::TimedOut
        );
        assert_eq!(
            stream.flush().await.unwrap_err().kind(),
            io::ErrorKind::TimedOut
        );
        assert_eq!(
            stream.shutdown().await.unwrap_err().kind(),
            io::ErrorKind::TimedOut
        );
        assert_eq!(slots.available_permits(), 0);
        drop(stream);
        assert_eq!(slots.available_permits(), 1);
    }

    fn isolated_state() -> (AppState, mpsc::Receiver<Job>) {
        let (send, receive) = mpsc::channel(1);
        (
            AppState {
                fixture: Fixture::Scalar,
                host: "127.0.0.1:1".into(),
                flight: Arc::new(Semaphore::new(1)),
                metrics: None,
                jobs: Mutex::new(Some(send)),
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
            method: Method::Post,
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
            Err(mpsc::error::TryRecvError::Disconnected)
        ));
        assert_eq!(state.flight.available_permits(), 1);
    }

    #[test]
    fn closed_admission_disconnects_worker_even_with_live_state_clones() {
        let (state, mut receive) = isolated_state();
        let state = Arc::new(state);
        let retained = state.clone();
        let (job, _) = queued_job(&state, CancellationToken::new());
        state.enqueue(job).unwrap();
        state.close();
        state.close();
        assert!(!retained.ready());
        let job = receive.try_recv().unwrap();
        assert_eq!(retained.flight.available_permits(), 0);
        drop(job);
        assert_eq!(retained.flight.available_permits(), 1);
        assert!(matches!(
            receive.try_recv(),
            Err(mpsc::error::TryRecvError::Disconnected)
        ));
        let (job, _) = queued_job(&retained, CancellationToken::new());
        assert!(matches!(
            retained.enqueue(job),
            Err(AdmissionError::Unavailable)
        ));
        assert_eq!(retained.flight.available_permits(), 1);
    }

    #[tokio::test]
    async fn owner_lost_during_boot_never_publishes_readiness() {
        let (ready, address) = oneshot::channel();
        let (_shutdown, stop) = oneshot::channel();
        let (owner, abandoned) = oneshot::channel();
        drop(owner);
        timeout(
            Duration::from_secs(10),
            serve_supervised(ready, stop, abandoned, WorkerKind::Scalar, None),
        )
        .await
        .unwrap()
        .unwrap();
        assert!(address.await.is_err());
    }

    #[tokio::test]
    async fn abandoned_supervisor_drains_and_joins_with_a_live_socket() {
        let (ready, address) = oneshot::channel();
        let (_shutdown, stop) = oneshot::channel();
        let (owner, abandoned) = oneshot::channel();
        let supervisor = tokio::spawn(serve_supervised(
            ready,
            stop,
            abandoned,
            WorkerKind::Scalar,
            None,
        ));
        let addr = timeout(Duration::from_secs(5), address)
            .await
            .unwrap()
            .unwrap();
        let mut client = TcpStream::connect(addr).await.unwrap();
        let raw = format!(
            "POST /multiply HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\nContent-Length: 5\r\nExpect: 100-continue\r\nConnection: close\r\n\r\n"
        );
        client.write_all(raw.as_bytes()).await.unwrap();
        let mut interim = [0; 25];
        timeout(Duration::from_secs(5), client.read_exact(&mut interim))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(&interim, b"HTTP/1.1 100 Continue\r\n\r\n");
        // An admitted but incomplete body cannot keep the worker alive.
        client.write_all(b"[").await.unwrap();
        drop(owner);
        timeout(Duration::from_secs(10), supervisor)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert!(TcpStream::connect(addr).await.is_err());
    }

    #[tokio::test]
    async fn missing_ready_receiver_stops_the_booted_fixture() {
        let (ready, address) = oneshot::channel();
        let (_shutdown, stop) = oneshot::channel();
        drop(address);
        let error = timeout(Duration::from_secs(10), serve_fixture(ready, stop))
            .await
            .unwrap()
            .unwrap_err();
        assert_eq!(error.to_string(), "ready receiver dropped");
    }

    #[tokio::test]
    async fn drain_accounting_requires_both_reservation_pools_to_be_free() {
        let slots = Arc::new(Semaphore::new(CONNECTIONS));
        let flight = Arc::new(Semaphore::new(1));
        let held = slots.clone().acquire_owned().await.unwrap();
        let error = verify_drained(
            slots.clone(),
            flight.clone(),
            Instant::now() + Duration::from_millis(50),
        )
        .await
        .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
        assert_eq!(error.to_string(), "local socket cleanup unconfirmed");
        drop(held);
        let held = flight.clone().acquire_owned().await.unwrap();
        let error = verify_drained(
            slots.clone(),
            flight.clone(),
            Instant::now() + Duration::from_millis(50),
        )
        .await
        .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
        assert_eq!(error.to_string(), "local invocation cleanup unconfirmed");
        assert_eq!(slots.available_permits(), CONNECTIONS);
        drop(held);
        verify_drained(
            slots.clone(),
            flight.clone(),
            Instant::now() + CONNECTION_TIME,
        )
        .await
        .unwrap();
        assert_eq!(slots.available_permits(), CONNECTIONS);
        assert_eq!(flight.available_permits(), 1);
    }

    #[tokio::test]
    async fn closed_accounting_pool_is_not_successful_cleanup() {
        let slots = Arc::new(Semaphore::new(CONNECTIONS));
        let flight = Arc::new(Semaphore::new(1));
        flight.close();
        let error = verify_drained(slots.clone(), flight, Instant::now() + CONNECTION_TIME)
            .await
            .unwrap_err();
        assert_eq!(error.to_string(), "local invocation accounting closed");
        assert_eq!(slots.available_permits(), CONNECTIONS);
        slots.close();
        let error = verify_drained(
            slots,
            Arc::new(Semaphore::new(1)),
            Instant::now() + CONNECTION_TIME,
        )
        .await
        .unwrap_err();
        assert_eq!(error.to_string(), "local socket accounting closed");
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

    #[test]
    fn framing_checks_visible_header_values_without_guessing() {
        let mut headers = HeaderMap::new();
        assert_eq!(
            RequestFraming::from_headers(&headers),
            Ok(RequestFraming::Fixed(0))
        );
        for (value, expected) in [("0", 0), ("0005", 5), ("65536", 65536)] {
            headers.insert(header::CONTENT_LENGTH, HeaderValue::from_static(value));
            assert_eq!(
                RequestFraming::from_headers(&headers),
                Ok(RequestFraming::Fixed(expected))
            );
        }
        for value in ["", "+5", "-1", "5, 5", "5x", "18446744073709551616"] {
            headers.insert(header::CONTENT_LENGTH, HeaderValue::from_static(value));
            assert_eq!(
                RequestFraming::from_headers(&headers),
                Err(WireError::Input)
            );
        }
        headers.insert(header::CONTENT_LENGTH, HeaderValue::from_static("5"));
        headers.append(header::CONTENT_LENGTH, HeaderValue::from_static("5"));
        assert_eq!(
            RequestFraming::from_headers(&headers),
            Err(WireError::Input)
        );

        headers.clear();
        for value in ["chunked", "CHUNKED"] {
            headers.insert(header::TRANSFER_ENCODING, HeaderValue::from_static(value));
            assert_eq!(
                RequestFraming::from_headers(&headers),
                Ok(RequestFraming::Chunked)
            );
        }
        for value in ["gzip", "gzip, chunked", "chunked, chunked", ""] {
            headers.insert(header::TRANSFER_ENCODING, HeaderValue::from_static(value));
            assert_eq!(
                RequestFraming::from_headers(&headers),
                Err(WireError::Input)
            );
        }
        headers.insert(
            header::TRANSFER_ENCODING,
            HeaderValue::from_static("chunked"),
        );
        headers.append(
            header::TRANSFER_ENCODING,
            HeaderValue::from_static("chunked"),
        );
        assert_eq!(
            RequestFraming::from_headers(&headers),
            Err(WireError::Input)
        );
        headers.remove(header::TRANSFER_ENCODING);
        headers.insert(
            header::TRANSFER_ENCODING,
            HeaderValue::from_static("chunked"),
        );
        headers.insert(header::CONTENT_LENGTH, HeaderValue::from_static("5"));
        assert_eq!(
            RequestFraming::from_headers(&headers),
            Err(WireError::Input)
        );
        headers.remove(header::CONTENT_LENGTH);
        headers.insert(header::TRAILER, HeaderValue::from_static("x-fixture"));
        assert_eq!(
            RequestFraming::from_headers(&headers),
            Err(WireError::Input)
        );
    }

    #[tokio::test]
    async fn body_collection_checks_length_limit_deadline_and_delivered_trailers() {
        let deadline = Instant::now() + Duration::from_secs(5);
        assert_eq!(
            read_body(Body::from("abc"), RequestFraming::Fixed(3), 3, deadline).await,
            Ok(Bytes::from_static(b"abc"))
        );
        assert_eq!(
            read_body(Body::from("abc"), RequestFraming::Fixed(2), 3, deadline).await,
            Err(WireError::Input)
        );
        assert_eq!(
            read_body(Body::from("abc"), RequestFraming::Fixed(4), 3, deadline).await,
            Err(WireError::Input)
        );
        assert_eq!(
            read_body(Body::from("abcd"), RequestFraming::Chunked, 3, deadline).await,
            Err(WireError::RequestLimit)
        );
        assert_eq!(
            read_body(
                Body::from("abc"),
                RequestFraming::Fixed(3),
                3,
                Instant::now()
            )
            .await,
            Err(WireError::Deadline)
        );

        let mut trailers = HeaderMap::new();
        trailers.insert("x-fixture", HeaderValue::from_static("synthetic"));
        let body = http_body_util::Full::new(Bytes::from_static(b"abc"))
            .with_trailers(async { Some(Ok(trailers)) });
        assert_eq!(
            read_body(Body::new(body), RequestFraming::Chunked, 3, deadline).await,
            Err(WireError::Input)
        );
    }

    #[tokio::test]
    async fn all_wire_errors_have_exact_contract_and_only_methods_have_allow() {
        let cases = [
            (WireError::LocalOnly, 400, "local-only", None),
            (WireError::Input, 400, "input", None),
            (WireError::Route, 404, "route", None),
            (WireError::MethodGet, 405, "method", Some("GET")),
            (WireError::MethodPost, 405, "method", Some("POST")),
            (WireError::Media, 415, "media", None),
            (WireError::RequestLimit, 413, "request-limit", None),
            (WireError::Execution, 422, "execution", None),
            (WireError::Internal, 500, "internal", None),
            (WireError::Busy, 503, "busy", None),
            (WireError::NotReady, 503, "not-ready", None),
            (WireError::Deadline, 504, "deadline", None),
        ];
        for (failure, status, code, allow) in cases {
            let response = failure.response();
            assert_eq!(response.status().as_u16(), status);
            assert_eq!(
                response.headers().get(header::CONTENT_TYPE).unwrap(),
                "application/json"
            );
            assert_eq!(
                response
                    .headers()
                    .get(header::ALLOW)
                    .map(|value| value.to_str().unwrap()),
                allow
            );
            let bytes = to_bytes(response.into_body(), 128).await.unwrap();
            assert_eq!(
                bytes.as_ref(),
                format!(r#"{{"error":"{code}"}}"#).as_bytes()
            );
        }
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
