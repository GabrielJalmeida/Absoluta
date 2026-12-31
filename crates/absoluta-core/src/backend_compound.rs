//! F6d.1 internal descriptor and checked invocation for existing homogeneous lists.
//!
//! This Rust-only preview does not change the scalar HTTP boundary, grant
//! effects, introduce syntax, or define a stable ABI or public wire format.

use crate::backend_contract::{ScalarKind, ScalarValue};
use crate::backend_control::{ControlExit, InvocationControl};
use crate::backend_invoke::InvokeError;
use crate::backend_usage::InvocationUsage;
use crate::effects::analyze_function_effects;
use crate::interpreter::{ScalarExecutionError, execute_compound_function};
use crate::{
    CheckedFunction, CheckedProgram, ListValue, RuntimeLimits, ScalarType, Span, Type, Value,
};

pub const DESCRIPTOR_VERSION: u8 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataKind {
    Scalar(ScalarKind),
    List(ScalarKind),
}

impl DataKind {
    pub(crate) fn from_type(ty: Type) -> Option<Self> {
        match ty {
            Type::List(element) => Some(Self::List(match element {
                ScalarType::Int => ScalarKind::Int,
                ScalarType::Float => ScalarKind::Float,
                ScalarType::Text => ScalarKind::Text,
                ScalarType::Bool => ScalarKind::Bool,
            })),
            other => ScalarKind::from_checked_type(other).map(Self::Scalar),
        }
    }
}

fn element_type(kind: ScalarKind) -> ScalarType {
    match kind {
        ScalarKind::Int => ScalarType::Int,
        ScalarKind::Float => ScalarType::Float,
        ScalarKind::Text => ScalarType::Text,
        ScalarKind::Bool => ScalarType::Bool,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataReturnKind {
    Value(DataKind),
    Unit,
}

/// Owned, possibly unvalidated input. Empty lists retain their element kind.
/// Every boundary checks the complete value before entering the evaluator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DataValue {
    Scalar(ScalarValue),
    List {
        element: ScalarKind,
        items: Vec<ScalarValue>,
    },
}

impl DataValue {
    pub fn kind(&self) -> DataKind {
        match self {
            Self::Scalar(value) => DataKind::Scalar(value.kind()),
            Self::List { element, .. } => DataKind::List(*element),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum DataReturn {
    Value(DataValue),
    Unit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataError {
    ForeignFunction,
    UnsupportedParameter {
        index: usize,
    },
    UnsupportedReturn,
    Arity {
        expected: usize,
        actual: usize,
    },
    Type {
        index: usize,
        expected: DataKind,
        actual: DataKind,
    },
    ElementType {
        index: usize,
        item: usize,
        expected: ScalarKind,
        actual: ScalarKind,
    },
    ReturnType {
        expected: DataReturnKind,
        actual: Option<DataReturnKind>,
    },
    ListLimit {
        index: usize,
        limit: usize,
    },
    TotalListLimit {
        index: usize,
        limit: usize,
    },
    TextLimit {
        index: usize,
        limit: usize,
    },
    TotalTextLimit {
        index: usize,
        limit: usize,
    },
    Allocation,
    InvalidRuntimeValue,
    Control(ControlExit),
}

pub(crate) fn checkpoint(control: &InvocationControl) -> Result<(), DataError> {
    control
        .reason()
        .map_or(Ok(()), |exit| Err(DataError::Control(exit)))
}

/// A logical boundary budget, not the evaluator's ledger or a heap limit.
/// Counts all lists and all UTF-8 text in one argument vector or result.
pub(crate) struct DataBudget {
    limits: RuntimeLimits,
    items: usize,
    text: usize,
}

impl DataBudget {
    pub(crate) fn new(limits: RuntimeLimits) -> Self {
        Self {
            items: limits.max_total_list_items,
            text: limits.max_total_text_bytes,
            limits,
        }
    }

    pub(crate) fn check_list_size(&self, index: usize, length: usize) -> Result<(), DataError> {
        if length > self.limits.max_list_items {
            return Err(DataError::ListLimit {
                index,
                limit: self.limits.max_list_items,
            });
        }
        Ok(())
    }

    pub(crate) fn list_items(&mut self, index: usize, count: usize) -> Result<(), DataError> {
        self.items = self
            .items
            .checked_sub(count)
            .ok_or(DataError::TotalListLimit {
                index,
                limit: self.limits.max_total_list_items,
            })?;
        Ok(())
    }

    pub(crate) fn scalar(&mut self, index: usize, value: &ScalarValue) -> Result<(), DataError> {
        let length = value.text_bytes();
        if length > self.limits.max_text_bytes {
            return Err(DataError::TextLimit {
                index,
                limit: self.limits.max_text_bytes,
            });
        }
        self.text = self
            .text
            .checked_sub(length)
            .ok_or(DataError::TotalTextLimit {
                index,
                limit: self.limits.max_total_text_bytes,
            })?;
        Ok(())
    }

    pub(crate) fn value(
        &mut self,
        index: usize,
        value: &DataValue,
        expected: DataKind,
        control: &InvocationControl,
    ) -> Result<(), DataError> {
        checkpoint(control)?;
        let actual = value.kind();
        if actual != expected {
            return Err(DataError::Type {
                index,
                expected,
                actual,
            });
        }
        match value {
            DataValue::Scalar(value) => self.scalar(index, value),
            DataValue::List { element, items } => {
                self.check_list_size(index, items.len())?;
                self.list_items(index, items.len())?;
                for (item, value) in items.iter().enumerate() {
                    checkpoint(control)?;
                    if value.kind() != *element {
                        return Err(DataError::ElementType {
                            index,
                            item,
                            expected: *element,
                            actual: value.kind(),
                        });
                    }
                    self.scalar(index, value)?;
                }
                Ok(())
            }
        }
    }
}

/// Detached checked signature. Not a callable handle or export proof.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompoundContract {
    parameters: Vec<DataKind>,
    result: DataReturnKind,
}

impl CompoundContract {
    pub fn from_checked(
        program: &CheckedProgram,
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
            parameters
                .push(DataKind::from_type(ty).ok_or(DataError::UnsupportedParameter { index })?);
        }
        let result = return_kind(member.return_type()).ok_or(DataError::UnsupportedReturn)?;
        Ok(Self { parameters, result })
    }

    pub fn parameters(&self) -> &[DataKind] {
        &self.parameters
    }

    pub fn return_kind(&self) -> DataReturnKind {
        self.result
    }

    pub fn validate_arguments(
        &self,
        arguments: &[DataValue],
        limits: RuntimeLimits,
        control: &InvocationControl,
    ) -> Result<(), DataError> {
        checkpoint(control)?;
        if arguments.len() != self.parameters.len() {
            return Err(DataError::Arity {
                expected: self.parameters.len(),
                actual: arguments.len(),
            });
        }
        let mut budget = DataBudget::new(limits);
        for (index, (argument, &expected)) in arguments.iter().zip(&self.parameters).enumerate() {
            budget.value(index, argument, expected, control)?;
        }
        checkpoint(control)
    }

    pub fn validate_return(
        &self,
        value: &DataReturn,
        limits: RuntimeLimits,
        control: &InvocationControl,
    ) -> Result<(), DataError> {
        checkpoint(control)?;
        let actual = match value {
            DataReturn::Unit => DataReturnKind::Unit,
            DataReturn::Value(value) => DataReturnKind::Value(value.kind()),
        };
        if actual != self.result {
            return Err(DataError::ReturnType {
                expected: self.result,
                actual: Some(actual),
            });
        }
        if let DataReturn::Value(value) = value {
            DataBudget::new(limits).value(0, value, value.kind(), control)?;
        }
        checkpoint(control)
    }
}

fn return_kind(ty: Type) -> Option<DataReturnKind> {
    if ty == Type::Unit {
        Some(DataReturnKind::Unit)
    } else {
        DataKind::from_type(ty).map(DataReturnKind::Value)
    }
}

pub(crate) fn runtime_argument(
    value: DataValue,
    span: Span,
    control: &InvocationControl,
) -> Result<Value, DataError> {
    match value {
        DataValue::Scalar(value) => Ok(value.into()),
        DataValue::List { element, items } => {
            let mut values = Vec::new();
            values
                .try_reserve_exact(items.len())
                .map_err(|_| DataError::Allocation)?;
            for item in items {
                checkpoint(control)?;
                values.push(item.into());
            }
            let list = ListValue::new(element_type(element), values, span)
                .map_err(|_| DataError::InvalidRuntimeValue)?;
            Ok(Value::List(list))
        }
    }
}

pub(crate) fn owned_return(
    value: Value,
    expected: DataReturnKind,
    limits: RuntimeLimits,
    control: &InvocationControl,
) -> Result<DataReturn, DataError> {
    checkpoint(control)?;
    let actual = return_kind(value.ty());
    if actual != Some(expected) {
        return Err(DataError::ReturnType { expected, actual });
    }
    match value {
        Value::Unit => Ok(DataReturn::Unit),
        Value::List(list) => {
            let DataReturnKind::Value(DataKind::List(element)) = expected else {
                return Err(DataError::InvalidRuntimeValue);
            };
            let mut budget = DataBudget::new(limits);
            budget.check_list_size(0, list.items().len())?;
            budget.list_items(0, list.items().len())?;
            let mut items = Vec::new();
            items
                .try_reserve_exact(list.items().len())
                .map_err(|_| DataError::Allocation)?;
            for item in list.into_items() {
                checkpoint(control)?;
                let scalar =
                    ScalarValue::try_from(item).map_err(|_| DataError::InvalidRuntimeValue)?;
                budget.scalar(0, &scalar)?;
                items.push(scalar);
            }
            Ok(DataReturn::Value(DataValue::List { element, items }))
        }
        other => Ok(DataReturn::Value(DataValue::Scalar(
            ScalarValue::try_from(other).map_err(|_| DataError::InvalidRuntimeValue)?,
        ))),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompoundInvokeError {
    Data(DataError),
    Admission(InvokeError),
}

impl From<DataError> for CompoundInvokeError {
    fn from(error: DataError) -> Self {
        Self::Data(error)
    }
}

impl From<InvokeError> for CompoundInvokeError {
    fn from(error: InvokeError) -> Self {
        Self::Admission(error)
    }
}

pub struct CompoundReport {
    pub outcome: Result<DataReturn, CompoundInvokeError>,
    pub usage: Option<InvocationUsage>,
}

/// Separate allowlist; never used by the scalar server or effectful fixture.
pub struct CompoundBundle<'program> {
    program: &'program CheckedProgram,
    contracts: Vec<Option<CompoundContract>>,
}

pub struct CompoundEntrypoint<'bundle> {
    bundle: &'bundle CompoundBundle<'bundle>,
    function: &'bundle CheckedFunction,
    contract: &'bundle CompoundContract,
}

impl CompoundEntrypoint<'_> {
    pub fn contract(&self) -> &CompoundContract {
        self.contract
    }
}

impl<'program> CompoundBundle<'program> {
    pub fn new(
        program: &'program CheckedProgram,
        allowed: &[&CheckedFunction],
    ) -> Result<Self, CompoundInvokeError> {
        program
            .require_non_table_execution()
            .map_err(|error| InvokeError::UnsupportedProgram(error.code))?;
        let mut contracts = vec![None; program.functions().len()];
        for function in allowed {
            let contract = CompoundContract::from_checked(program, function)?;
            let slot = &mut contracts[function.id().index()];
            if slot.is_some() {
                return Err(InvokeError::DuplicateEntrypoint.into());
            }
            let effects = analyze_function_effects(program, function)
                .map_err(|error| InvokeError::Analysis(error.code))?;
            if let Some(requirement) = effects.first() {
                return Err(InvokeError::PotentialEffect(requirement.effect).into());
            }
            *slot = Some(contract);
        }
        Ok(Self { program, contracts })
    }

    pub fn entrypoint(
        &self,
        function: &CheckedFunction,
    ) -> Result<CompoundEntrypoint<'_>, CompoundInvokeError> {
        let index = function.id().index();
        let member = self
            .program
            .functions()
            .get(index)
            .filter(|candidate| std::ptr::eq(*candidate, function))
            .ok_or(DataError::ForeignFunction)?;
        let contract = self.contracts[index]
            .as_ref()
            .ok_or(InvokeError::NotAllowlisted)?;
        Ok(CompoundEntrypoint {
            bundle: self,
            function: member,
            contract,
        })
    }

    /// A fresh no-effects evaluator. Control is borrowed to allow the trusted
    /// local caller to use the same deadline for decoding and encoding.
    pub fn invoke(
        &self,
        entrypoint: &CompoundEntrypoint<'_>,
        arguments: Vec<DataValue>,
        limits: RuntimeLimits,
        control: &InvocationControl,
    ) -> CompoundReport {
        let prepare = || -> Result<Vec<Value>, CompoundInvokeError> {
            if !std::ptr::eq(self, entrypoint.bundle) {
                return Err(InvokeError::ForeignEntrypoint.into());
            }
            entrypoint
                .contract
                .validate_arguments(&arguments, limits, control)?;
            let mut values = Vec::new();
            values
                .try_reserve_exact(arguments.len())
                .map_err(|_| DataError::Allocation)?;
            for argument in arguments {
                checkpoint(control)?;
                values.push(runtime_argument(
                    argument,
                    entrypoint.function.span(),
                    control,
                )?);
            }
            checkpoint(control)?;
            Ok(values)
        };
        let arguments = match prepare() {
            Ok(arguments) => arguments,
            Err(error) => {
                return CompoundReport {
                    outcome: Err(error),
                    usage: None,
                };
            }
        };
        let execution = execute_compound_function(
            self.program,
            entrypoint.function,
            arguments,
            limits,
            Some(&|| control.reason()),
        );
        let outcome = execution
            .outcome
            .map_err(|error| match error {
                ScalarExecutionError::Runtime(error) => {
                    CompoundInvokeError::Admission(InvokeError::Runtime(error.code))
                }
                ScalarExecutionError::Control(exit) => {
                    CompoundInvokeError::Data(DataError::Control(exit))
                }
            })
            .and_then(|value| {
                let result =
                    owned_return(value, entrypoint.contract.return_kind(), limits, control)?;
                entrypoint
                    .contract
                    .validate_return(&result, limits, control)?;
                Ok(result)
            });
        CompoundReport {
            outcome,
            usage: execution.usage,
        }
    }
}
