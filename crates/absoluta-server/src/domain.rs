//! Local pure domain gateway, separate from the scalar fixture.

use absoluta_core::backend_codec::domain::{DomainCodecError, decode_arguments, encode_return};
use absoluta_core::backend_codec::{CodecLimits, compound::CompoundCodecError};
use absoluta_core::backend_compound::{CompoundInvokeError, DataError, DataKind};
use absoluta_core::backend_contract::ScalarKind;
use absoluta_core::backend_control::{CancellationToken, InvocationControl};
use absoluta_core::backend_domain::{
    AtomKind, AtomValue, DomainContract, DomainError, DomainInvokeError, DomainKind, DomainReturn,
    DomainReturnKind, DomainValue, ModelKind,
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
pub enum FieldSpec<'a> {
    Data(DataKind),
    Model(ModelSpec<'a>),
    ModelList(ModelSpec<'a>),
    Optional(&'a FieldSpec<'a>),
}

#[derive(Debug, Clone, Copy)]
pub struct ModelSpec<'a> {
    pub name: &'a str,
    pub fields: &'a [(&'a str, FieldSpec<'a>)],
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

/// How a checked domain function is connected to the gateway.
///
/// `Transition` and `SnapshotList` are host wiring only: they do not add
/// language syntax or vocabulary. The first checked parameter is the
/// host-owned model-list snapshot and is never supplied by the client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DomainOperation {
    /// Every checked parameter is supplied positionally by the client.
    Stateless,
    /// Checked shape: `(list Model, command) -> result list Model text`.
    /// The client supplies only `command`; an `ok` list is published as the
    /// complete next snapshot and a `fail` leaves the snapshot untouched.
    Transition,
    /// Checked shape: `(list Model) -> list Model`. The client supplies no
    /// arguments and the returned list is not published.
    SnapshotList,
}

/// Independently authored, trusted Rust manifest. Clients cannot choose roots.
/// `parameters` and `result` describe the checked function, including the
/// host-owned snapshot parameter for stateful operations.
#[derive(Debug, Clone, Copy)]
pub struct DomainManifestRoute<'a> {
    pub path: &'a str,
    pub caller: &'a str,
    pub target: &'a str,
    pub root: &'a str,
    pub parameters: &'a [KindSpec<'a>],
    pub result: ReturnSpec<'a>,
    pub operation: DomainOperation,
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

fn matches_field(spec: FieldSpec<'_>, ty: Type, actual: ModelKind<'_>) -> bool {
    match spec {
        FieldSpec::Data(kind) => ty == data_type(kind),
        FieldSpec::Model(model) => match ty {
            Type::Model(id) => actual
                .registry()
                .and_then(|registry| registry.get(id))
                .is_some_and(|schema| {
                    matches_model(
                        model,
                        ModelKind::in_registry(schema, actual.registry().unwrap()),
                    )
                }),
            _ => false,
        },
        FieldSpec::ModelList(model) => match ty {
            Type::ModelList(id) => actual
                .registry()
                .and_then(|registry| registry.get(id))
                .is_some_and(|schema| {
                    matches_model(
                        model,
                        ModelKind::in_registry(schema, actual.registry().unwrap()),
                    )
                }),
            _ => false,
        },
        FieldSpec::Optional(payload) => ty.nominal_wrapper().is_some_and(|wrapper| match wrapper {
            absoluta_core::types::NominalWrapper::Optional(payload_kind) => {
                matches_field(*payload, payload_kind.ty(), actual)
            }
            _ => false,
        }),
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
            .all(|(field, (name, kind))| {
                field.name() == *name && matches_field(*kind, field.ty(), actual)
            })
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
    wire_contract: DomainContract<'a>,
}

// Host-only prepared stateful operation. There is deliberately no mutable gateway
// reference or in-memory state publication in this path.
#[cfg(feature = "local-postgres-probe")]
pub(crate) struct PreparedStateful<'g, 'a> {
    project: &'a ModuleProject,
    route: &'g Route<'a>,
    codec: CodecLimits,
    args: Vec<DomainValue<'a>>,
}

#[cfg(feature = "local-postgres-probe")]
pub(crate) struct EvaluatedTransition<'a> {
    pub(crate) body: Vec<u8>,
    pub(crate) candidate: Option<DomainValue<'a>>,
}

#[cfg(feature = "local-postgres-probe")]
impl<'a> PreparedStateful<'_, 'a> {
    fn execute(
        self,
        snapshot: DomainValue<'a>,
        runtime: RuntimeLimits,
        token: &CancellationToken,
        deadline: Instant,
    ) -> Result<(DomainReturn<'a>, Vec<u8>), DispatchError> {
        checkpoint(token, deadline)?;
        let control = InvocationControl::new(token.clone(), deadline);
        let mut args = self.args;
        args.insert(0, snapshot);
        let project = self.project;
        let report = project
            .invoke_domain_export(
                self.route.manifest.caller,
                self.route.manifest.target,
                self.route.manifest.root,
                args,
                runtime,
                &control,
            )
            .map_err(|_| DispatchError::Internal)?;
        let value = report.outcome.map_err(invoke_error)?;
        // Materialize and validate the entire response before DML is staged
        // (or before returning the read-only checked list).
        let body = encode_return(&self.route.contract, &value, self.codec, runtime, &control)
            .map_err(|error| codec_error(error, false))?;
        checkpoint(token, deadline)?;
        Ok((value, body))
    }

    pub(crate) fn evaluate(
        self,
        snapshot: DomainValue<'a>,
        runtime: RuntimeLimits,
        token: &CancellationToken,
        deadline: Instant,
    ) -> Result<EvaluatedTransition<'a>, DispatchError> {
        if self.route.manifest.operation != DomainOperation::Transition {
            return Err(DispatchError::Internal);
        }
        let (value, body) = self.execute(snapshot, runtime, token, deadline)?;
        let candidate = match value {
            DomainReturn::Value(DomainValue::Result {
                outcome: Ok(candidate),
                ..
            }) => Some(DomainValue::Atom(candidate)),
            DomainReturn::Value(DomainValue::Result {
                outcome: Err(_), ..
            }) => None,
            _ => return Err(DispatchError::Internal),
        };
        Ok(EvaluatedTransition { body, candidate })
    }

    pub(crate) fn evaluate_list(
        self,
        snapshot: DomainValue<'a>,
        runtime: RuntimeLimits,
        token: &CancellationToken,
        deadline: Instant,
    ) -> Result<(DomainValue<'a>, Vec<u8>), DispatchError> {
        if self.route.manifest.operation != DomainOperation::SnapshotList {
            return Err(DispatchError::Internal);
        }
        let (value, body) = self.execute(snapshot, runtime, token, deadline)?;
        match value {
            DomainReturn::Value(value @ DomainValue::Atom(AtomValue::ModelList { .. })) => {
                Ok((value, body))
            }
            _ => Err(DispatchError::Internal),
        }
    }
}

pub struct DomainGateway<'a> {
    project: &'a ModuleProject,
    routes: Vec<Route<'a>>,
    codec: CodecLimits,
    state: Lifecycle,
    // One snapshot per gateway instance. Dispatch takes `&mut self`, and the
    // HTTP fixture additionally owns the gateway in one synchronous worker
    // behind one flight permit, so read-transition-publish is serialized.
    snapshot: Option<AtomValue<'a>>,
}

fn state_element<'a>(
    operation: DomainOperation,
    contract: &DomainContract<'a>,
) -> Result<Option<ModelKind<'a>>, BootError> {
    let parameters = contract.parameters();
    match operation {
        DomainOperation::Stateless => Ok(None),
        DomainOperation::Transition => {
            let [DomainKind::Atom(AtomKind::ModelList(element)), _command] = parameters else {
                return Err(BootError::SignatureMismatch);
            };
            let DomainReturnKind::Value(DomainKind::Result {
                success: AtomKind::ModelList(success),
                failure: AtomKind::Data(DataKind::Scalar(ScalarKind::Text)),
            }) = contract.return_kind()
            else {
                return Err(BootError::SignatureMismatch);
            };
            if success != *element {
                return Err(BootError::SignatureMismatch);
            }
            Ok(Some(*element))
        }
        DomainOperation::SnapshotList => {
            let [DomainKind::Atom(AtomKind::ModelList(element))] = parameters else {
                return Err(BootError::SignatureMismatch);
            };
            let DomainReturnKind::Value(DomainKind::Atom(AtomKind::ModelList(returned))) =
                contract.return_kind()
            else {
                return Err(BootError::SignatureMismatch);
            };
            if returned != *element {
                return Err(BootError::SignatureMismatch);
            }
            Ok(Some(*element))
        }
    }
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
        let mut snapshot_element = None;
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
            let element = state_element(route.operation, &contract)?;
            if let Some(element) = element {
                match snapshot_element {
                    None => snapshot_element = Some(element),
                    Some(existing) if existing == element => {}
                    Some(_) => return Err(BootError::SignatureMismatch),
                }
            }
            let wire_parameters = match route.operation {
                DomainOperation::Stateless => contract.parameters().to_vec(),
                DomainOperation::Transition => vec![contract.parameters()[1]],
                DomainOperation::SnapshotList => Vec::new(),
            };
            if wire_parameters.len() > codec.max_arguments {
                return Err(BootError::ParameterLimit);
            }
            let wire_contract = DomainContract::new(wire_parameters, contract.return_kind());
            routes.push(Route {
                manifest: *route,
                contract,
                wire_contract,
            });
        }
        Ok(Self {
            project,
            routes,
            codec,
            state: Lifecycle::Ready,
            snapshot: snapshot_element.map(|element| AtomValue::ModelList {
                element,
                items: Vec::new(),
            }),
        })
    }

    #[cfg(feature = "local-postgres-probe")]
    pub(crate) fn snapshot_kind(&self) -> Option<ModelKind<'a>> {
        match &self.snapshot {
            Some(AtomValue::ModelList { element, .. }) => Some(*element),
            _ => None,
        }
    }

    /// Only the independently checked stateful manifest is eligible for the
    /// persistent host adapter; never dispatch a stateless route by fallback.
    #[cfg(feature = "local-postgres-probe")]
    pub(crate) fn persistent_operation(&self, path: &str) -> Option<DomainOperation> {
        if !valid_path(path) {
            return None;
        }
        self.routes
            .iter()
            .find(|route| {
                route.manifest.path == path
                    && route.manifest.operation != DomainOperation::Stateless
            })
            .map(|route| route.manifest.operation)
    }

    #[cfg(feature = "local-postgres-probe")]
    pub(crate) fn prepare_transition(
        &self,
        request: Request<'_>,
        runtime: RuntimeLimits,
        token: &CancellationToken,
        deadline: Instant,
    ) -> Result<PreparedStateful<'_, 'a>, DispatchError> {
        self.prepare_stateful(
            DomainOperation::Transition,
            request,
            runtime,
            token,
            deadline,
        )
    }

    /// Decode only the client command using the existing checked manifest.
    /// The locked storage snapshot is supplied later by the trusted host.
    #[cfg(feature = "local-postgres-probe")]
    pub(crate) fn prepare_stateful(
        &self,
        operation: DomainOperation,
        request: Request<'_>,
        runtime: RuntimeLimits,
        token: &CancellationToken,
        deadline: Instant,
    ) -> Result<PreparedStateful<'_, 'a>, DispatchError> {
        if self.state != Lifecycle::Ready {
            return Err(DispatchError::NotReady);
        }
        checkpoint(token, deadline)?;
        if operation == DomainOperation::Stateless || !valid_path(request.path) {
            return Err(DispatchError::NotFound);
        }
        let route = self
            .routes
            .iter()
            .find(|route| {
                route.manifest.path == request.path && route.manifest.operation == operation
            })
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
        let args = decode_arguments(
            &route.wire_contract,
            request.body,
            self.codec,
            runtime,
            &control,
        )
        .map_err(|error| codec_error(error, true))?;
        checkpoint(token, deadline)?;
        Ok(PreparedStateful {
            project: self.project,
            route,
            codec: self.codec,
            args,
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
        let route_index = self
            .routes
            .iter()
            .position(|route| route.manifest.path == request.path)
            .ok_or(DispatchError::NotFound)?;
        let route = &self.routes[route_index];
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
        let mut args = decode_arguments(
            &route.wire_contract,
            request.body,
            self.codec,
            runtime,
            &control,
        )
        .map_err(|error| codec_error(error, true))?;
        if route.manifest.operation != DomainOperation::Stateless {
            checkpoint(token, deadline)?;
            let snapshot = self
                .snapshot
                .as_ref()
                .ok_or(DispatchError::Internal)?
                .clone();
            checkpoint(token, deadline)?;
            args.insert(0, DomainValue::Atom(snapshot));
        }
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
        // Encode before publishing: a response-limit, validation or control
        // failure must not leave a new snapshot behind a failed request.
        let body = encode_return(&route.contract, &value, self.codec, runtime, &control)
            .map_err(|error| codec_error(error, false))?;
        checkpoint(token, deadline)?;
        if route.manifest.operation == DomainOperation::Transition
            && let DomainReturn::Value(DomainValue::Result {
                outcome: Ok(candidate),
                ..
            }) = value
        {
            // The complete candidate replaces the complete snapshot.
            // Domain `fail`, execution/control errors and encoding errors
            // never reach this assignment.
            self.snapshot = Some(candidate);
        }
        Ok(Reply::Value(body))
    }
}
