//! Experimental, in-process domain contracts over owned values.
//! No language grammar, public wire format or automatic error propagation.

use std::fmt;

use crate::backend_compound::{
    CompoundInvokeError, DataBudget, DataError, DataKind, DataReturn, DataReturnKind, DataValue,
    checkpoint, owned_return, runtime_argument,
};
use crate::backend_contract::ScalarKind;
use crate::backend_control::InvocationControl;
use crate::backend_invoke::InvokeError;
use crate::backend_model::{FieldValue, ModelValue};
use crate::backend_usage::InvocationUsage;
use crate::effects::analyze_function_effects;
use crate::interpreter::{ScalarExecutionError, execute_domain_function};
use crate::model_schema::{ModelRegistry, ModelSchema};
use crate::types::{NominalPayload, NominalWrapper};
use crate::value::{RuntimeModel, RuntimeModelList, RuntimeWrapper};
use crate::{CheckedFunction, CheckedProgram, RuntimeLimits, Span, Type, Value};

/// Nominal identity is the actual checked schema, not its program-local index
/// or a structurally equal field list.
#[derive(Clone, Copy)]
pub struct ModelKind<'a> {
    schema: &'a ModelSchema,
    registry: Option<&'a ModelRegistry>,
}

impl<'a> ModelKind<'a> {
    pub fn new(schema: &'a ModelSchema) -> Self {
        Self {
            schema,
            registry: None,
        }
    }

    pub fn in_registry(schema: &'a ModelSchema, registry: &'a ModelRegistry) -> Self {
        Self {
            schema,
            registry: Some(registry),
        }
    }

    pub fn schema(self) -> &'a ModelSchema {
        self.schema
    }

    pub fn registry(self) -> Option<&'a ModelRegistry> {
        self.registry
    }
}

impl fmt::Debug for ModelKind<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("ModelKind").field(&self.schema.id()).finish()
    }
}

impl PartialEq for ModelKind<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.schema, other.schema)
    }
}

impl Eq for ModelKind<'_> {}

/// Deliberately finite composition: scalar/list, model and homogeneous
/// model list. Recursive types and nested optional/result are not implied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtomKind<'a> {
    Data(DataKind),
    Model(ModelKind<'a>),
    ModelList(ModelKind<'a>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DomainKind<'a> {
    Atom(AtomKind<'a>),
    Optional(AtomKind<'a>),
    Result {
        success: AtomKind<'a>,
        failure: AtomKind<'a>,
    },
}

#[derive(Debug, Clone)]
pub enum AtomValue<'a> {
    Data(DataValue),
    Model(ModelValue<'a>),
    ModelList {
        element: ModelKind<'a>,
        items: Vec<ModelValue<'a>>,
    },
}

impl AtomValue<'_> {
    pub fn kind(&self) -> AtomKind<'_> {
        match self {
            Self::Data(data) => AtomKind::Data(data.kind()),
            Self::Model(model) => AtomKind::Model(match model.registry() {
                Some(registry) => ModelKind::in_registry(model.schema(), registry),
                None => ModelKind::new(model.schema()),
            }),
            Self::ModelList { element, .. } => AtomKind::ModelList(*element),
        }
    }
}

#[derive(Debug, Clone)]
pub enum DomainValue<'a> {
    Atom(AtomValue<'a>),
    Optional {
        element: AtomKind<'a>,
        value: Option<AtomValue<'a>>,
    },
    Result {
        success: AtomKind<'a>,
        failure: AtomKind<'a>,
        outcome: Result<AtomValue<'a>, AtomValue<'a>>,
    },
}

impl DomainValue<'_> {
    pub fn kind(&self) -> DomainKind<'_> {
        match self {
            Self::Atom(value) => DomainKind::Atom(value.kind()),
            Self::Optional { element, .. } => DomainKind::Optional(*element),
            Self::Result {
                success, failure, ..
            } => DomainKind::Result {
                success: *success,
                failure: *failure,
            },
        }
    }
}

/// No contents, names or user text in errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DomainError {
    Arity { expected: usize, actual: usize },
    Type { index: usize },
    PayloadType { index: usize },
    ModelElement { index: usize, item: usize },
    ReturnKind,
    Data(DataError),
}

impl From<DataError> for DomainError {
    fn from(error: DataError) -> Self {
        Self::Data(error)
    }
}

fn validate_atom(
    index: usize,
    value: &AtomValue<'_>,
    expected: AtomKind<'_>,
    budget: &mut DataBudget,
    control: &InvocationControl,
) -> Result<(), DomainError> {
    checkpoint(control)?;
    if value.kind() != expected {
        return Err(DomainError::PayloadType { index });
    }
    match value {
        AtomValue::Data(data) => budget.value(index, data, data.kind(), control)?,
        AtomValue::Model(model) => model.validate_in(index, budget, control)?,
        AtomValue::ModelList { element, items } => {
            budget.check_list_size(index, items.len())?;
            budget.list_items(index, items.len())?;
            for (item, model) in items.iter().enumerate() {
                checkpoint(control)?;
                if !model.belongs_to(element.schema()) {
                    return Err(DomainError::ModelElement { index, item });
                }
                model.validate_in(index, budget, control)?;
            }
        }
    }
    Ok(())
}

fn validate(
    index: usize,
    value: &DomainValue<'_>,
    expected: DomainKind<'_>,
    budget: &mut DataBudget,
    control: &InvocationControl,
) -> Result<(), DomainError> {
    checkpoint(control)?;
    if value.kind() != expected {
        return Err(DomainError::Type { index });
    }
    match value {
        DomainValue::Atom(value) => validate_atom(index, value, value.kind(), budget, control),
        DomainValue::Optional { element, value } => match value {
            Some(value) => validate_atom(index, value, *element, budget, control),
            None => Ok(()),
        },
        DomainValue::Result {
            success,
            failure,
            outcome,
        } => match outcome {
            Ok(value) => validate_atom(index, value, *success, budget, control),
            Err(value) => validate_atom(index, value, *failure, budget, control),
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DomainReturnKind<'a> {
    Unit,
    Value(DomainKind<'a>),
}

#[derive(Debug, Clone)]
pub enum DomainReturn<'a> {
    Unit,
    Value(DomainValue<'a>),
}

fn atom_from_checked(program: &CheckedProgram, ty: Type) -> Option<AtomKind<'_>> {
    match ty {
        Type::ModelList(id) => program
            .models()
            .get(id)
            .map(|schema| AtomKind::ModelList(ModelKind::in_registry(schema, program.models()))),
        Type::Model(id) => program
            .models()
            .get(id)
            .map(|schema| AtomKind::Model(ModelKind::in_registry(schema, program.models()))),
        other => DataKind::from_type(other).map(AtomKind::Data),
    }
}

fn domain_from_checked(program: &CheckedProgram, ty: Type) -> Option<DomainKind<'_>> {
    match ty.nominal_wrapper() {
        Some(NominalWrapper::Optional(kind)) => {
            Some(DomainKind::Optional(atom_from_checked(program, kind.ty())?))
        }
        Some(NominalWrapper::Result { success, failure }) => Some(DomainKind::Result {
            success: atom_from_checked(program, success.ty())?,
            failure: atom_from_checked(program, failure.ty())?,
        }),
        None => atom_from_checked(program, ty).map(DomainKind::Atom),
    }
}

/// A domain signature, either proposed by the trusted host or derived from
/// a checked function. Neither form grants entrypoint authority. Parameters
/// and return are revalidated against a fresh aggregate logical budget.
pub struct DomainContract<'a> {
    parameters: Vec<DomainKind<'a>>,
    result: DomainReturnKind<'a>,
}

impl<'a> DomainContract<'a> {
    pub fn new(parameters: Vec<DomainKind<'a>>, result: DomainReturnKind<'a>) -> Self {
        Self { parameters, result }
    }

    /// Derive the exact supported domain signature from a member of this
    /// checked program, including its nominal schema identities. This is
    /// metadata, not permission to invoke a host entrypoint.
    pub fn from_checked(
        program: &'a CheckedProgram,
        function: &CheckedFunction,
    ) -> Result<Self, DataError> {
        let member = program
            .functions()
            .get(function.id().index())
            .filter(|candidate| std::ptr::eq(*candidate, function))
            .ok_or(DataError::ForeignFunction)?;
        let mut parameters = Vec::new();
        parameters
            .try_reserve_exact(member.parameter_types().len())
            .map_err(|_| DataError::Allocation)?;
        for (index, ty) in member.parameter_types().iter().copied().enumerate() {
            let kind = domain_from_checked(program, ty)
                .ok_or(DataError::UnsupportedParameter { index })?;
            parameters.push(kind);
        }
        let result = if member.return_type() == Type::Unit {
            DomainReturnKind::Unit
        } else {
            DomainReturnKind::Value(
                domain_from_checked(program, member.return_type())
                    .ok_or(DataError::UnsupportedReturn)?,
            )
        };
        Ok(Self { parameters, result })
    }

    pub fn parameters(&self) -> &[DomainKind<'a>] {
        &self.parameters
    }

    pub fn return_kind(&self) -> DomainReturnKind<'a> {
        self.result
    }

    pub fn validate_arguments(
        &self,
        arguments: &[DomainValue<'_>],
        limits: RuntimeLimits,
        control: &InvocationControl,
    ) -> Result<(), DomainError> {
        checkpoint(control)?;
        if arguments.len() != self.parameters.len() {
            return Err(DomainError::Arity {
                expected: self.parameters.len(),
                actual: arguments.len(),
            });
        }
        let mut budget = DataBudget::new(limits);
        for (index, (value, &expected)) in arguments.iter().zip(&self.parameters).enumerate() {
            validate(index, value, expected, &mut budget, control)?;
        }
        checkpoint(control)?;
        Ok(())
    }

    pub fn validate_return(
        &self,
        value: &DomainReturn<'_>,
        limits: RuntimeLimits,
        control: &InvocationControl,
    ) -> Result<(), DomainError> {
        checkpoint(control)?;
        match (self.result, value) {
            (DomainReturnKind::Unit, DomainReturn::Unit) => {}
            (DomainReturnKind::Value(expected), DomainReturn::Value(value)) => {
                validate(0, value, expected, &mut DataBudget::new(limits), control)?;
            }
            _ => return Err(DomainError::ReturnKind),
        }
        checkpoint(control)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DomainInvokeError {
    Domain(DomainError),
    Compound(CompoundInvokeError),
}

pub struct DomainReport<'a> {
    pub outcome: Result<DomainReturn<'a>, DomainInvokeError>,
    pub usage: Option<InvocationUsage>,
}

/// A project can admit nominal exports only after the same no-table and
/// transitive no-effects checks as the scalar/list bundle. Metadata alone
/// never grants entrypoint permission.
pub(crate) fn validate_exports(
    program: &CheckedProgram,
    allowed: &[&CheckedFunction],
) -> Result<(), CompoundInvokeError> {
    program
        .require_non_table_execution()
        .map_err(|error| InvokeError::UnsupportedProgram(error.code))?;
    for (index, function) in allowed.iter().enumerate() {
        DomainContract::from_checked(program, function)?;
        if allowed[..index]
            .iter()
            .any(|previous| std::ptr::eq(*previous, *function))
        {
            return Err(InvokeError::DuplicateEntrypoint.into());
        }
        let effects = analyze_function_effects(program, function)
            .map_err(|error| InvokeError::Analysis(error.code))?;
        if let Some(requirement) = effects.first() {
            return Err(InvokeError::PotentialEffect(requirement.effect).into());
        }
    }
    Ok(())
}

fn to_runtime_field(
    value: FieldValue<'_>,
    ty: Type,
    span: Span,
    control: &InvocationControl,
) -> Result<Value, DataError> {
    checkpoint(control)?;
    match value {
        FieldValue::Data(data) => runtime_argument(data, span, control),
        FieldValue::Model(model) => to_runtime_model(*model, span, control),
        FieldValue::ModelList { element, items } => {
            let mut values = Vec::new();
            values
                .try_reserve_exact(items.len())
                .map_err(|_| DataError::Allocation)?;
            for item in items {
                checkpoint(control)?;
                values.push(to_runtime_model(item, span, control)?);
            }
            let list = RuntimeModelList::new(element.id(), values, span)
                .map_err(|_| DataError::InvalidRuntimeValue)?;
            Ok(Value::ModelList(Box::new(list)))
        }
        FieldValue::Optional(payload) => {
            let Some(NominalWrapper::Optional(payload_kind)) = ty.nominal_wrapper() else {
                return Err(DataError::InvalidRuntimeValue);
            };
            let active = payload.is_some();
            let payload = payload
                .map(|value| to_runtime_field(*value, payload_kind.ty(), span, control))
                .transpose()?;
            Ok(Value::Wrapper(Box::new(
                RuntimeWrapper::new(
                    NominalWrapper::Optional(payload_kind),
                    active,
                    payload,
                    span,
                )
                .map_err(|_| DataError::InvalidRuntimeValue)?,
            )))
        }
    }
}

fn to_runtime_model(
    model: ModelValue<'_>,
    span: Span,
    control: &InvocationControl,
) -> Result<Value, DataError> {
    let schema = model.schema();
    let field_types: Vec<Type> = schema.fields().iter().map(|field| field.ty()).collect();
    let fields = model.into_ordered();
    if fields.len() != field_types.len() {
        return Err(DataError::InvalidRuntimeValue);
    }
    let mut values = Vec::new();
    values
        .try_reserve_exact(fields.len())
        .map_err(|_| DataError::Allocation)?;
    for (field, ty) in fields.into_iter().zip(field_types) {
        checkpoint(control)?;
        values.push(to_runtime_field(field, ty, span, control)?);
    }
    let model =
        RuntimeModel::new(schema, values, span).map_err(|_| DataError::InvalidRuntimeValue)?;
    Ok(Value::Model(Box::new(model)))
}

fn to_runtime_atom(
    value: AtomValue<'_>,
    span: Span,
    control: &InvocationControl,
) -> Result<Value, DataError> {
    checkpoint(control)?;
    match value {
        AtomValue::Data(value) => runtime_argument(value, span, control),
        AtomValue::Model(model) => to_runtime_model(model, span, control),
        AtomValue::ModelList { element, items } => {
            let mut values = Vec::new();
            values
                .try_reserve_exact(items.len())
                .map_err(|_| DataError::Allocation)?;
            for item in items {
                checkpoint(control)?;
                values.push(to_runtime_model(item, span, control)?);
            }
            let list = RuntimeModelList::new(element.schema().id(), values, span)
                .map_err(|_| DataError::InvalidRuntimeValue)?;
            Ok(Value::ModelList(Box::new(list)))
        }
    }
}

fn nominal_payload(kind: AtomKind<'_>) -> Result<NominalPayload, DataError> {
    match kind {
        AtomKind::Model(kind) => Ok(NominalPayload::Model(kind.schema().id())),
        AtomKind::ModelList(kind) => Ok(NominalPayload::List(kind.schema().id())),
        AtomKind::Data(DataKind::Scalar(kind)) => Ok(NominalPayload::Scalar(match kind {
            ScalarKind::Int => crate::ScalarType::Int,
            ScalarKind::Float => crate::ScalarType::Float,
            ScalarKind::Text => crate::ScalarType::Text,
            ScalarKind::Bool => crate::ScalarType::Bool,
        })),
        AtomKind::Data(DataKind::List(_)) => Err(DataError::InvalidRuntimeValue),
    }
}

fn to_runtime(
    value: DomainValue<'_>,
    span: Span,
    control: &InvocationControl,
) -> Result<Value, DataError> {
    let (kind, active, payload) = match value {
        DomainValue::Atom(atom) => return to_runtime_atom(atom, span, control),
        DomainValue::Optional { element, value } => {
            let active = value.is_some();
            (
                NominalWrapper::Optional(nominal_payload(element)?),
                active,
                value
                    .map(|atom| to_runtime_atom(atom, span, control))
                    .transpose()?,
            )
        }
        DomainValue::Result {
            success,
            failure,
            outcome,
        } => {
            let (active, payload) = match outcome {
                Ok(value) => (true, value),
                Err(value) => (false, value),
            };
            (
                NominalWrapper::Result {
                    success: nominal_payload(success)?,
                    failure: nominal_payload(failure)?,
                },
                active,
                Some(to_runtime_atom(payload, span, control)?),
            )
        }
    };
    Ok(Value::Wrapper(Box::new(
        RuntimeWrapper::new(kind, active, payload, span)
            .map_err(|_| DataError::InvalidRuntimeValue)?,
    )))
}

fn from_runtime_data(
    value: Value,
    kind: DataKind,
    limits: RuntimeLimits,
    control: &InvocationControl,
) -> Result<DataValue, DataError> {
    match owned_return(value, DataReturnKind::Value(kind), limits, control)? {
        DataReturn::Value(value) => Ok(value),
        DataReturn::Unit => Err(DataError::InvalidRuntimeValue),
    }
}

fn from_runtime_field<'a>(
    value: Value,
    ty: Type,
    registry: Option<&'a ModelRegistry>,
    limits: RuntimeLimits,
    control: &InvocationControl,
) -> Result<FieldValue<'a>, DataError> {
    checkpoint(control)?;
    if let Some(kind) = DataKind::from_type(ty) {
        return Ok(FieldValue::Data(from_runtime_data(
            value, kind, limits, control,
        )?));
    }
    match ty {
        Type::Model(id) => {
            let registry = registry.ok_or(DataError::InvalidRuntimeValue)?;
            let schema = registry.get(id).ok_or(DataError::InvalidRuntimeValue)?;
            Ok(FieldValue::Model(Box::new(from_runtime_model(
                value,
                ModelKind::in_registry(schema, registry),
                limits,
                control,
            )?)))
        }
        Type::ModelList(id) => {
            let registry = registry.ok_or(DataError::InvalidRuntimeValue)?;
            let schema = registry.get(id).ok_or(DataError::InvalidRuntimeValue)?;
            let Value::ModelList(list) = value else {
                return Err(DataError::InvalidRuntimeValue);
            };
            if list.schema() != id {
                return Err(DataError::InvalidRuntimeValue);
            }
            DataBudget::new(limits).check_list_size(0, list.items().len())?;
            let mut items = Vec::new();
            items
                .try_reserve_exact(list.items().len())
                .map_err(|_| DataError::Allocation)?;
            for item in list.into_items() {
                checkpoint(control)?;
                items.push(from_runtime_model(
                    item,
                    ModelKind::in_registry(schema, registry),
                    limits,
                    control,
                )?);
            }
            Ok(FieldValue::ModelList {
                element: schema,
                items,
            })
        }
        _ => {
            let Some(NominalWrapper::Optional(payload_kind)) = ty.nominal_wrapper() else {
                return Err(DataError::InvalidRuntimeValue);
            };
            let Value::Wrapper(wrapper) = value else {
                return Err(DataError::InvalidRuntimeValue);
            };
            if wrapper.kind() != NominalWrapper::Optional(payload_kind) {
                return Err(DataError::InvalidRuntimeValue);
            }
            let active = wrapper.active();
            let payload = wrapper.into_payload();
            if active != payload.is_some() {
                return Err(DataError::InvalidRuntimeValue);
            }
            let payload = payload
                .map(|value| {
                    from_runtime_field(value, payload_kind.ty(), registry, limits, control)
                })
                .transpose()?
                .map(Box::new);
            Ok(FieldValue::Optional(payload))
        }
    }
}

fn from_runtime_model<'a>(
    value: Value,
    kind: ModelKind<'a>,
    limits: RuntimeLimits,
    control: &InvocationControl,
) -> Result<ModelValue<'a>, DataError> {
    checkpoint(control)?;
    let schema = kind.schema();
    if value.ty() != Type::Model(schema.id()) {
        return Err(DataError::InvalidRuntimeValue);
    }
    let Value::Model(model) = value else {
        return Err(DataError::InvalidRuntimeValue);
    };
    let fields = model.into_fields();
    if fields.len() != schema.fields().len() {
        return Err(DataError::InvalidRuntimeValue);
    }
    let mut values = Vec::new();
    values
        .try_reserve_exact(fields.len())
        .map_err(|_| DataError::Allocation)?;
    for (field, expected) in fields.into_iter().zip(schema.fields()) {
        checkpoint(control)?;
        values.push(from_runtime_field(
            field,
            expected.ty(),
            kind.registry(),
            limits,
            control,
        )?);
    }
    Ok(ModelValue::from_ordered_in(schema, kind.registry(), values))
}

fn from_runtime_atom<'a>(
    value: Value,
    kind: AtomKind<'a>,
    limits: RuntimeLimits,
    control: &InvocationControl,
) -> Result<AtomValue<'a>, DomainError> {
    checkpoint(control)?;
    match kind {
        AtomKind::Data(kind) => Ok(AtomValue::Data(from_runtime_data(
            value, kind, limits, control,
        )?)),
        AtomKind::Model(kind) => Ok(AtomValue::Model(from_runtime_model(
            value, kind, limits, control,
        )?)),
        AtomKind::ModelList(element) => {
            let Value::ModelList(list) = value else {
                return Err(DomainError::ReturnKind);
            };
            if list.schema() != element.schema().id() {
                return Err(DomainError::ReturnKind);
            }
            DataBudget::new(limits).check_list_size(0, list.items().len())?;
            let mut items = Vec::new();
            items
                .try_reserve_exact(list.items().len())
                .map_err(|_| DataError::Allocation)?;
            for item in list.into_items() {
                checkpoint(control)?;
                items.push(from_runtime_model(item, element, limits, control)?);
            }
            Ok(AtomValue::ModelList { element, items })
        }
    }
}

fn from_runtime<'a>(
    value: Value,
    expected: DomainReturnKind<'a>,
    limits: RuntimeLimits,
    control: &InvocationControl,
) -> Result<DomainReturn<'a>, DomainError> {
    checkpoint(control)?;
    let result = match expected {
        DomainReturnKind::Unit if value.ty() == Type::Unit => return Ok(DomainReturn::Unit),
        DomainReturnKind::Value(DomainKind::Atom(kind)) => {
            DomainValue::Atom(from_runtime_atom(value, kind, limits, control)?)
        }
        DomainReturnKind::Value(DomainKind::Optional(element)) => {
            let Value::Wrapper(wrapper) = value else {
                return Err(DomainError::ReturnKind);
            };
            if wrapper.kind() != NominalWrapper::Optional(nominal_payload(element)?) {
                return Err(DomainError::ReturnKind);
            }
            let active = wrapper.active();
            let payload = wrapper.into_payload();
            if active != payload.is_some() {
                return Err(DomainError::ReturnKind);
            }
            DomainValue::Optional {
                element,
                value: payload
                    .map(|value| from_runtime_atom(value, element, limits, control))
                    .transpose()?,
            }
        }
        DomainReturnKind::Value(DomainKind::Result { success, failure }) => {
            let Value::Wrapper(wrapper) = value else {
                return Err(DomainError::ReturnKind);
            };
            if wrapper.kind()
                != (NominalWrapper::Result {
                    success: nominal_payload(success)?,
                    failure: nominal_payload(failure)?,
                })
            {
                return Err(DomainError::ReturnKind);
            }
            let active = wrapper.active();
            let payload = wrapper.into_payload().ok_or(DomainError::ReturnKind)?;
            let outcome = if active {
                Ok(from_runtime_atom(payload, success, limits, control)?)
            } else {
                Err(from_runtime_atom(payload, failure, limits, control)?)
            };
            DomainValue::Result {
                success,
                failure,
                outcome,
            }
        }
        _ => return Err(DomainError::ReturnKind),
    };
    Ok(DomainReturn::Value(result))
}

/// Only called by the authorized local project after export admission.
pub(crate) fn invoke_checked<'a>(
    program: &'a CheckedProgram,
    function: &CheckedFunction,
    contract: &DomainContract<'a>,
    arguments: Vec<DomainValue<'_>>,
    limits: RuntimeLimits,
    control: &InvocationControl,
) -> DomainReport<'a> {
    let prepare = || -> Result<Vec<Value>, DomainError> {
        contract.validate_arguments(&arguments, limits, control)?;
        let mut values = Vec::new();
        values
            .try_reserve_exact(arguments.len())
            .map_err(|_| DataError::Allocation)?;
        for argument in arguments {
            checkpoint(control)?;
            values.push(to_runtime(argument, function.span(), control)?);
        }
        checkpoint(control)?;
        Ok(values)
    };
    let values = match prepare() {
        Ok(values) => values,
        Err(error) => {
            return DomainReport {
                outcome: Err(DomainInvokeError::Domain(error)),
                usage: None,
            };
        }
    };
    let execution = execute_domain_function(
        program,
        function,
        values,
        limits,
        Some(&|| control.reason()),
    );
    let outcome = execution
        .outcome
        .map_err(|error| {
            DomainInvokeError::Compound(match error {
                ScalarExecutionError::Runtime(error) => InvokeError::Runtime(error.code).into(),
                ScalarExecutionError::Control(exit) => DataError::Control(exit).into(),
            })
        })
        .and_then(|value| {
            let result = from_runtime(value, contract.return_kind(), limits, control)
                .map_err(DomainInvokeError::Domain)?;
            contract
                .validate_return(&result, limits, control)
                .map_err(DomainInvokeError::Domain)?;
            Ok(result)
        });
    DomainReport {
        outcome,
        usage: execution.usage,
    }
}
