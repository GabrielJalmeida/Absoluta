//! F6c.5a: experimental transport-neutral gateway for trusted local fixtures.
//!
//! The transport-neutral synchronous gateway admits one request at a time by
//! exclusive borrow. No host grants, authentication or public protocol.
//! The opt-in HTTP fixture lives in a separate module and bounds incoming bodies.

pub mod contract;
pub mod domain;

#[cfg(feature = "local-postgres-probe")]
pub mod postgres_probe;

#[cfg(feature = "local-http")]
pub mod http;

#[cfg(feature = "local-http")]
pub mod local_security;

use std::time::Instant;

use absoluta_core::backend_codec::{CodecError, CodecLimits, decode_arguments, encode_return};
use absoluta_core::backend_contract::{ReturnKind, ScalarKind};
use absoluta_core::backend_control::{CancellationToken, ControlExit, InvocationControl};
use absoluta_core::backend_invoke::{InvokeError, PureBundle};
use absoluta_core::{CheckedFunction, CheckedProgram, RuntimeLimits};

const MAX_ROUTES: usize = 16;
const MAX_PATH_BYTES: usize = 64;
const HEALTH_PATH: &str = "/health";

/// Trusted operator metadata, not a client-supplied name or a manifest syntax.
#[derive(Clone, Copy)]
pub struct RouteSpec<'program> {
    pub path: &'program str,
    pub root: &'program CheckedFunction,
}

/// Candidate operator-owned contract, expressed in Rust only. The client
/// never chooses a function name, signature, or resource budget.
/// This is not a file format, export convention, or public wire schema.
#[derive(Clone, Copy)]
pub struct ManifestRoute<'manifest> {
    pub path: &'manifest str,
    pub root_name: &'manifest str,
    pub parameters: &'manifest [ScalarKind],
    pub result: ReturnKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BootError {
    RouteCount,
    InvalidPath,
    ReservedPath,
    DuplicatePath,
    InvalidLimits,
    Admission(InvokeError),
    ParameterLimit,
    UnknownRoot,
    SignatureMismatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lifecycle {
    Ready,
    Draining,
    Stopped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Other,
}

/// Already-materialized request from a trusted local transport fixture.
/// No source, entrypoint name, grants, budget or credentials in this contract.
pub struct Request<'request> {
    pub method: Method,
    pub path: &'request str,
    pub content_type: Option<&'request str>,
    pub body: &'request [u8],
}

/// Result of the gateway, not yet an HTTP status or wire schema.
#[derive(Debug, PartialEq, Eq)]
pub enum Reply {
    Healthy,
    Value(Vec<u8>),
}

/// Deliberately redacted; no submitted data, path, code or diagnostic strings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DispatchError {
    NotReady,
    NotFound,
    MethodNotAllowed,
    UnexpectedBody,
    UnsupportedMediaType,
    InvalidInput,
    RequestTooLarge,
    ResponseTooLarge,
    ExecutionFailed,
    Control(ControlExit),
    Internal,
}

pub struct Gateway<'program> {
    bundle: PureBundle<'program>,
    routes: Vec<RouteSpec<'program>>,
    codec: CodecLimits,
    state: Lifecycle,
}

fn valid_path(path: &str) -> bool {
    path.len() <= MAX_PATH_BYTES
        && path.strip_prefix('/').is_some_and(|rest| {
            rest.split('/').all(|segment| {
                !segment.is_empty()
                    && segment
                        .bytes()
                        .all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'-'))
            })
        })
}

fn checkpoint(token: &CancellationToken, deadline: Instant) -> Result<(), DispatchError> {
    if token.is_cancelled() {
        Err(DispatchError::Control(ControlExit::Cancelled))
    } else if Instant::now() >= deadline {
        Err(DispatchError::Control(ControlExit::DeadlineExceeded))
    } else {
        Ok(())
    }
}

fn input_error(error: CodecError) -> DispatchError {
    match error {
        CodecError::Control(exit) => DispatchError::Control(exit),
        CodecError::RequestLimit { .. } => DispatchError::RequestTooLarge,
        CodecError::Allocation | CodecError::ParameterLimit { .. } => DispatchError::Internal,
        _ => DispatchError::InvalidInput,
    }
}

fn execution_error(error: InvokeError) -> DispatchError {
    match error {
        InvokeError::Control(exit) => DispatchError::Control(exit),
        InvokeError::Runtime(_) => DispatchError::ExecutionFailed,
        _ => DispatchError::Internal,
    }
}

fn output_error(error: CodecError) -> DispatchError {
    match error {
        CodecError::Control(exit) => DispatchError::Control(exit),
        CodecError::ResponseLimit { .. } | CodecError::ReturnTextLimit { .. } => {
            DispatchError::ResponseTooLarge
        }
        _ => DispatchError::Internal,
    }
}

impl<'program> Gateway<'program> {
    /// Resolve the complete trusted manifest by exact checked names and
    /// compare every expected signature before returning a ready gateway.
    /// The declaration order is irrelevant. The existing admission path
    /// still enforces ownership, purity, unique roots, paths and limits.
    pub fn boot_manifest(
        program: &'program CheckedProgram,
        manifest: &[ManifestRoute<'program>],
        codec: CodecLimits,
    ) -> Result<Self, BootError> {
        if manifest.is_empty() || manifest.len() > MAX_ROUTES {
            return Err(BootError::RouteCount);
        }
        let routes = manifest
            .iter()
            .map(|expected| {
                let root = program
                    .functions()
                    .iter()
                    .find(|root| root.name() == expected.root_name)
                    .ok_or(BootError::UnknownRoot)?;
                Ok(RouteSpec {
                    path: expected.path,
                    root,
                })
            })
            .collect::<Result<Vec<_>, BootError>>()?;
        let gateway = Self::boot(program, &routes, codec)?;
        for (route, expected) in routes.iter().zip(manifest) {
            let entry = gateway
                .bundle
                .entrypoint(route.root)
                .map_err(BootError::Admission)?;
            if entry.contract().parameters() != expected.parameters
                || entry.contract().return_kind() != expected.result
            {
                return Err(BootError::SignatureMismatch);
            }
        }
        Ok(gateway)
    }

    /// All routes and checked scalar contracts must pass admission before the
    /// gateway can become Ready. Each route points to exactly one unique root.
    pub fn boot(
        program: &'program CheckedProgram,
        routes: &[RouteSpec<'program>],
        codec: CodecLimits,
    ) -> Result<Self, BootError> {
        if routes.is_empty() || routes.len() > MAX_ROUTES {
            return Err(BootError::RouteCount);
        }
        let ceiling = CodecLimits::default();
        if codec.max_request_bytes == 0
            || codec.max_response_bytes == 0
            || codec.max_request_bytes > ceiling.max_request_bytes
            || codec.max_response_bytes > ceiling.max_response_bytes
            || codec.max_arguments > ceiling.max_arguments
        {
            return Err(BootError::InvalidLimits);
        }
        for (index, route) in routes.iter().enumerate() {
            if route.path == HEALTH_PATH {
                return Err(BootError::ReservedPath);
            }
            if !valid_path(route.path) {
                return Err(BootError::InvalidPath);
            }
            if routes[..index].iter().any(|prior| prior.path == route.path) {
                return Err(BootError::DuplicatePath);
            }
        }
        let roots: Vec<_> = routes.iter().map(|route| route.root).collect();
        let bundle = PureBundle::new(program, &roots).map_err(BootError::Admission)?;
        for root in roots {
            let entry = bundle.entrypoint(root).map_err(BootError::Admission)?;
            if entry.contract().parameters().len() > codec.max_arguments {
                return Err(BootError::ParameterLimit);
            }
        }
        Ok(Self {
            bundle,
            routes: routes.to_vec(),
            codec,
            state: Lifecycle::Ready,
        })
    }

    pub fn lifecycle(&self) -> Lifecycle {
        self.state
    }

    /// Exclusive borrow means no invocation is active at this transition.
    /// This is not a concurrent graceful-drain implementation.
    pub fn begin_drain(&mut self) {
        if self.state == Lifecycle::Ready {
            self.state = Lifecycle::Draining;
        }
    }

    pub fn stop(&mut self) {
        self.begin_drain();
        self.state = Lifecycle::Stopped;
    }

    /// Synchronous pure invocation, using the same absolute deadline at all
    /// boundaries. Runtime limits are operator-fixed, not controlled by input.
    pub fn dispatch(
        &mut self,
        request: Request<'_>,
        token: &CancellationToken,
        deadline: Instant,
    ) -> Result<Reply, DispatchError> {
        if self.state != Lifecycle::Ready {
            return Err(DispatchError::NotReady);
        }
        checkpoint(token, deadline)?;
        if request.path == HEALTH_PATH {
            if request.method != Method::Get {
                return Err(DispatchError::MethodNotAllowed);
            }
            if !request.body.is_empty() {
                return Err(DispatchError::UnexpectedBody);
            }
            checkpoint(token, deadline)?;
            return Ok(Reply::Healthy);
        }
        if !valid_path(request.path) {
            return Err(DispatchError::NotFound);
        }
        let route = self
            .routes
            .iter()
            .find(|route| route.path == request.path)
            .ok_or(DispatchError::NotFound)?;
        if request.method != Method::Post {
            return Err(DispatchError::MethodNotAllowed);
        }
        if request.body.len() > self.codec.max_request_bytes {
            return Err(DispatchError::RequestTooLarge);
        }
        if request.content_type != Some("application/json") {
            return Err(DispatchError::UnsupportedMediaType);
        }
        let entry = self
            .bundle
            .entrypoint(route.root)
            .map_err(|_| DispatchError::Internal)?;
        let runtime = RuntimeLimits::default();
        let control = InvocationControl::new(token.clone(), deadline);
        let arguments = decode_arguments(
            entry.contract(),
            request.body,
            self.codec,
            runtime,
            &control,
        )
        .map_err(input_error)?;
        let value = self
            .bundle
            .invoke_controlled(
                &entry,
                arguments,
                runtime,
                InvocationControl::new(token.clone(), deadline),
            )
            .map_err(execution_error)?;
        let body = encode_return(entry.contract(), &value, self.codec, runtime, &control)
            .map_err(output_error)?;
        checkpoint(token, deadline)?;
        Ok(Reply::Value(body))
    }
}
