//! Local pure domain gateway, separate from the scalar fixture.

use absoluta_core::backend_codec::domain::{DomainCodecError, decode_arguments, encode_return};
use absoluta_core::backend_codec::{CodecLimits, compound::CompoundCodecError};
use absoluta_core::backend_compound::{CompoundInvokeError, DataError, DataKind};
use absoluta_core::backend_contract::ScalarKind;
use absoluta_core::backend_control::{CancellationToken, InvocationControl};
use absoluta_core::backend_domain::{
    AtomKind, DomainContract, DomainError, DomainInvokeError, DomainKind, DomainReturnKind,
    ModelKind,
};
use absoluta_core::backend_model::ModelValueError;
use absoluta_core::backend_project::ModuleProject;
use absoluta_core::{RuntimeLimits, ScalarType, Type};
use std::time::Instant;

use crate::{
    BootError, DispatchError, HEALTH_PATH, Lifecycle, MAX_ROUTES, Method, Reply, Request,
    checkpoint, execution_error, input_error, output_error, valid_path,
};

#[derive(Debug, Clone, Copy)]
pub struct ModelSpec<'a> {
    pub name: &'a str,
    pub fields: &'a [(&'a str, DataKind)],
}

#[derive(Debug, Clone, Copy)]
pub enum AtomSpec<'a> {
    Data(DataKind),
    Model(ModelSpec<'a>),
    ModelList(ModelSpec<'a>),
}

#[derive(Debug, Clone, Copy)]
pub enum KindSpec<'a> {
    Atom(AtomSpec<'a>),
    Optional(AtomSpec<'a>),
    Result {
        success: AtomSpec<'a>,
        failure: AtomSpec<'a>,
    },
}

#[derive(Debug, Clone, Copy)]
pub enum ReturnSpec<'a> {
    Unit,
    Value(KindSpec<'a>),
}

/// Independently authored, trusted Rust manifest. Clients cannot choose roots.
#[derive(Debug, Clone, Copy)]
pub struct DomainManifestRoute<'a> {
    pub path: &'a str,
    pub caller: &'a str,
    pub target: &'a str,
    pub root: &'a str,
    pub parameters: &'a [KindSpec<'a>],
    pub result: ReturnSpec<'a>,
}

fn data_type(kind: DataKind) -> Type {
    let scalar = |kind| match kind {
        ScalarKind::Int => ScalarType::Int,
        ScalarKind::Float => ScalarType::Float,
        ScalarKind::Text => ScalarType::Text,
        ScalarKind::Bool => ScalarType::Bool,
    };
    match kind {
        DataKind::Scalar(kind) => Type::from_scalar(scalar(kind)),
        DataKind::List(kind) => Type::List(scalar(kind)),
    }
}

fn matches_model(spec: ModelSpec<'_>, actual: ModelKind<'_>) -> bool {
    let schema = actual.schema();
    schema.name() == spec.name
        && schema.fields().len() == spec.fields.len()
        && schema
            .fields()
            .iter()
            .zip(spec.fields)
            .all(|(field, (name, kind))| field.name() == *name && field.ty() == data_type(*kind))
}

fn matches_atom(spec: AtomSpec<'_>, actual: AtomKind<'_>) -> bool {
    match (spec, actual) {
        (AtomSpec::Data(spec), AtomKind::Data(actual)) => spec == actual,
        (AtomSpec::Model(spec), AtomKind::Model(actual))
        | (AtomSpec::ModelList(spec), AtomKind::ModelList(actual)) => matches_model(spec, actual),
        _ => false,
    }
}

fn matches_kind(spec: KindSpec<'_>, actual: DomainKind<'_>) -> bool {
    match (spec, actual) {
        (KindSpec::Atom(spec), DomainKind::Atom(actual))
        | (KindSpec::Optional(spec), DomainKind::Optional(actual)) => matches_atom(spec, actual),
        (
            KindSpec::Result {
                success: s,
                failure: f,
            },
            DomainKind::Result { success, failure },
        ) => matches_atom(s, success) && matches_atom(f, failure),
        _ => false,
    }
}

fn matches_return(spec: ReturnSpec<'_>, actual: DomainReturnKind<'_>) -> bool {
    match (spec, actual) {
        (ReturnSpec::Unit, DomainReturnKind::Unit) => true,
        (ReturnSpec::Value(spec), DomainReturnKind::Value(actual)) => matches_kind(spec, actual),
        _ => false,
    }
}

struct Route<'a> {
    manifest: DomainManifestRoute<'a>,
    contract: DomainContract<'a>,
}

pub struct DomainGateway<'a> {
    project: &'a ModuleProject,
    routes: Vec<Route<'a>>,
    codec: CodecLimits,
    state: Lifecycle,
}

fn data_error(error: DataError, input: bool) -> DispatchError {
    match error {
        DataError::Control(exit) => DispatchError::Control(exit),
        DataError::Allocation => DispatchError::Internal,
        DataError::ListLimit { .. }
        | DataError::TotalListLimit { .. }
        | DataError::TextLimit { .. }
        | DataError::TotalTextLimit { .. }
            if !input =>
        {
            DispatchError::ResponseTooLarge
        }
        _ if input => DispatchError::InvalidInput,
        _ => DispatchError::Internal,
    }
}

fn domain_error(error: DomainError, input: bool) -> DispatchError {
    match error {
        DomainError::Data(error) => data_error(error, input),
        _ if input => DispatchError::InvalidInput,
        _ => DispatchError::Internal,
    }
}

fn codec_error(error: DomainCodecError, input: bool) -> DispatchError {
    match error {
        DomainCodecError::Scalar(error)
        | DomainCodecError::Compound(CompoundCodecError::Scalar(error)) => {
            if input {
                input_error(error)
            } else {
                output_error(error)
            }
        }
        DomainCodecError::Data(error)
        | DomainCodecError::Compound(CompoundCodecError::Data(error))
        | DomainCodecError::Model(ModelValueError::Data(error)) => data_error(error, input),
        DomainCodecError::Domain(error) => domain_error(error, input),
        _ if input => DispatchError::InvalidInput,
        _ => DispatchError::Internal,
    }
}

fn invoke_error(error: DomainInvokeError) -> DispatchError {
    match error {
        DomainInvokeError::Domain(error) => domain_error(error, false),
        DomainInvokeError::Compound(CompoundInvokeError::Data(error)) => data_error(error, false),
        DomainInvokeError::Compound(CompoundInvokeError::Admission(error)) => {
            execution_error(error)
        }
    }
}

impl<'a> DomainGateway<'a> {
    pub fn boot_manifest(
        project: &'a ModuleProject,
        manifest: &[DomainManifestRoute<'a>],
        codec: CodecLimits,
    ) -> Result<Self, BootError> {
        if manifest.is_empty() || manifest.len() > MAX_ROUTES {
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
        let mut routes = Vec::with_capacity(manifest.len());
        for (index, route) in manifest.iter().enumerate() {
            if route.path == HEALTH_PATH {
                return Err(BootError::ReservedPath);
            }
            if !valid_path(route.path) {
                return Err(BootError::InvalidPath);
            }
            if manifest[..index]
                .iter()
                .any(|previous| previous.path == route.path)
            {
                return Err(BootError::DuplicatePath);
            }
            if manifest[..index]
                .iter()
                .any(|previous| previous.target == route.target && previous.root == route.root)
            {
                return Err(BootError::Admission(
                    absoluta_core::backend_invoke::InvokeError::DuplicateEntrypoint,
                ));
            }
            let contract = project
                .export_domain_contract(route.caller, route.target, route.root)
                .map_err(|_| BootError::UnknownRoot)?;
            if contract.parameters().len() > codec.max_arguments {
                return Err(BootError::ParameterLimit);
            }
            if route.parameters.len() != contract.parameters().len()
                || !route
                    .parameters
                    .iter()
                    .zip(contract.parameters())
                    .all(|(&spec, &actual)| matches_kind(spec, actual))
                || !matches_return(route.result, contract.return_kind())
            {
                return Err(BootError::SignatureMismatch);
            }
            routes.push(Route {
                manifest: *route,
                contract,
            });
        }
        Ok(Self {
            project,
            routes,
            codec,
            state: Lifecycle::Ready,
        })
    }

    pub fn lifecycle(&self) -> Lifecycle {
        self.state
    }
    pub fn begin_drain(&mut self) {
        if self.state == Lifecycle::Ready {
            self.state = Lifecycle::Draining;
        }
    }
    pub fn stop(&mut self) {
        self.begin_drain();
        self.state = Lifecycle::Stopped;
    }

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
            .find(|route| route.manifest.path == request.path)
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
        let control = InvocationControl::new(token.clone(), deadline);
        let runtime = RuntimeLimits::default();
        let args = decode_arguments(&route.contract, request.body, self.codec, runtime, &control)
            .map_err(|error| codec_error(error, true))?;
        let report = self
            .project
            .invoke_domain_export(
                route.manifest.caller,
                route.manifest.target,
                route.manifest.root,
                args,
                runtime,
                &control,
            )
            .map_err(|_| DispatchError::Internal)?;
        let value = report.outcome.map_err(invoke_error)?;
        let body = encode_return(&route.contract, &value, self.codec, runtime, &control)
            .map_err(|error| codec_error(error, false))?;
        checkpoint(token, deadline)?;
        Ok(Reply::Value(body))
    }
}
