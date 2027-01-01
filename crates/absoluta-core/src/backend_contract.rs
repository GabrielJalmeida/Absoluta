//! Experimental in-process scalar boundary for F6c.1.
//!
//! Metadata and owned value conversion only: no invocation, effect authority,
//! export eligibility, serialization or stable ABI. The future loader must
//! separately bind a permitted entrypoint to its verified program.

use crate::{CheckedFunction, CheckedProgram, FiniteFloat, RuntimeLimits, Type, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScalarKind {
    Int,
    Float,
    Text,
    Bool,
}

impl ScalarKind {
    pub(crate) fn from_checked_type(ty: Type) -> Option<Self> {
        match ty {
            Type::Int => Some(Self::Int),
            Type::Float => Some(Self::Float),
            Type::Text => Some(Self::Text),
            Type::Bool => Some(Self::Bool),
            Type::Unit
            | Type::List(_)
            | Type::Table(_)
            | Type::Document
            | Type::Model(_)
            | Type::ModelList(_)
            | Type::OptionalScalar(_)
            | Type::OptionalModel(_)
            | Type::OptionalModelList(_)
            | Type::ResultModel(_)
            | Type::ResultModelList(_)
            | Type::ResultModelError(_)
            | Type::ResultModelListError(_) => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReturnKind {
    Scalar(ScalarKind),
    Unit,
}

impl ReturnKind {
    fn from_checked_type(ty: Type) -> Option<Self> {
        match ty {
            Type::Unit => Some(Self::Unit),
            other => ScalarKind::from_checked_type(other).map(Self::Scalar),
        }
    }
}

/// Owned in-process input, deliberately without Unit or session-bound data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScalarValue {
    Int(i64),
    Float(FiniteFloat),
    Text(String),
    Bool(bool),
}

impl ScalarValue {
    pub fn kind(&self) -> ScalarKind {
        match self {
            Self::Int(_) => ScalarKind::Int,
            Self::Float(_) => ScalarKind::Float,
            Self::Text(_) => ScalarKind::Text,
            Self::Bool(_) => ScalarKind::Bool,
        }
    }

    pub(crate) fn text_bytes(&self) -> usize {
        match self {
            Self::Text(text) => text.len(),
            _ => 0,
        }
    }
}

impl From<ScalarValue> for Value {
    fn from(value: ScalarValue) -> Self {
        match value {
            ScalarValue::Int(value) => Self::Int(value),
            ScalarValue::Float(value) => Self::Float(value),
            ScalarValue::Text(value) => Self::Text(value),
            ScalarValue::Bool(value) => Self::Bool(value),
        }
    }
}

impl TryFrom<Value> for ScalarValue {
    type Error = ContractError;

    fn try_from(value: Value) -> Result<Self, Self::Error> {
        match value {
            Value::Int(value) => Ok(Self::Int(value)),
            Value::Float(value) => Ok(Self::Float(value)),
            Value::Text(value) => Ok(Self::Text(value)),
            Value::Bool(value) => Ok(Self::Bool(value)),
            Value::Unit
            | Value::List(_)
            | Value::Table(_)
            | Value::Document(_)
            | Value::Model(_)
            | Value::ModelList(_)
            | Value::Wrapper(_) => Err(ContractError::NonScalarValue),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ScalarReturn {
    Scalar(ScalarValue),
    Unit,
}

/// Errors carry type/index/limit metadata, never user values or source text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContractError {
    ForeignFunction,
    UnsupportedParameter {
        index: usize,
    },
    UnsupportedReturn,
    NonScalarValue,
    Arity {
        expected: usize,
        actual: usize,
    },
    ArgumentType {
        index: usize,
        expected: ScalarKind,
        actual: ScalarKind,
    },
    ArgumentTextLimit {
        index: usize,
        limit: usize,
    },
    TotalArgumentTextLimit {
        index: usize,
        limit: usize,
    },
    ReturnType {
        expected: ReturnKind,
        // None denotes an unsupported non-scalar, non-Unit runtime value.
        actual: Option<ReturnKind>,
    },
    ReturnTextLimit {
        limit: usize,
    },
}

/// A detached snapshot of an existing checked signature, not a callable handle.
///
/// The checker currently does not retain enough declaration metadata to prove
/// explicit annotations or export visibility. This descriptor does not claim
/// either, nor does it certify that a function is free of effects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScalarContract {
    parameters: Vec<ScalarKind>,
    result: ReturnKind,
}

impl ScalarContract {
    /// Reject a function from a preview or another program, even when its
    /// positional FunctionId and signature coincide. The reference must be
    /// an actual member of this CheckedProgram.
    pub fn from_checked(
        program: &CheckedProgram,
        function: &CheckedFunction,
    ) -> Result<Self, ContractError> {
        let member = program
            .functions()
            .get(function.id().index())
            .filter(|candidate| std::ptr::eq(*candidate, function))
            .ok_or(ContractError::ForeignFunction)?;

        let parameters = member
            .parameter_types()
            .iter()
            .copied()
            .enumerate()
            .map(|(index, ty)| {
                ScalarKind::from_checked_type(ty)
                    .ok_or(ContractError::UnsupportedParameter { index })
            })
            .collect::<Result<Vec<_>, _>>()?;
        let result = ReturnKind::from_checked_type(member.return_type())
            .ok_or(ContractError::UnsupportedReturn)?;
        Ok(Self { parameters, result })
    }

    pub fn parameters(&self) -> &[ScalarKind] {
        &self.parameters
    }

    pub fn return_kind(&self) -> ReturnKind {
        self.result
    }

    /// Validate the entire owned argument vector before converting it.
    /// Check UTF-8 byte lengths against existing logical text budgets.
    /// External decoders must bound inputs before materialization; this is
    /// not a physical heap limit, reservation or evaluator budget charge.
    pub fn prepare_arguments(
        &self,
        arguments: Vec<ScalarValue>,
        limits: &RuntimeLimits,
    ) -> Result<Vec<Value>, ContractError> {
        if arguments.len() != self.parameters.len() {
            return Err(ContractError::Arity {
                expected: self.parameters.len(),
                actual: arguments.len(),
            });
        }

        let mut remaining = limits.max_total_text_bytes;
        for (index, (argument, &expected)) in arguments.iter().zip(&self.parameters).enumerate() {
            let actual = argument.kind();
            if expected != actual {
                return Err(ContractError::ArgumentType {
                    index,
                    expected,
                    actual,
                });
            }
            let bytes = argument.text_bytes();
            if bytes > limits.max_text_bytes {
                return Err(ContractError::ArgumentTextLimit {
                    index,
                    limit: limits.max_text_bytes,
                });
            }
            if bytes > remaining {
                return Err(ContractError::TotalArgumentTextLimit {
                    index,
                    limit: limits.max_total_text_bytes,
                });
            }
            remaining -= bytes;
        }
        Ok(arguments.into_iter().map(Value::from).collect())
    }

    /// Check an owned runtime result against the signature. The evaluator
    /// must still charge its actual execution, input and output budgets;
    /// this method only validates the value at this in-process boundary.
    pub fn validate_return(
        &self,
        value: Value,
        limits: &RuntimeLimits,
    ) -> Result<ScalarReturn, ContractError> {
        let actual = ReturnKind::from_checked_type(value.ty());
        if actual != Some(self.result) {
            return Err(ContractError::ReturnType {
                expected: self.result,
                actual,
            });
        }
        match value {
            Value::Unit => Ok(ScalarReturn::Unit),
            other => {
                let scalar = ScalarValue::try_from(other)?;
                let limit = limits.max_text_bytes.min(limits.max_total_text_bytes);
                if scalar.text_bytes() > limit {
                    return Err(ContractError::ReturnTextLimit { limit });
                }
                Ok(ScalarReturn::Scalar(scalar))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FileId, ListValue, ScalarType, SchemaId, SourceFile};

    #[test]
    fn list_values_are_not_scalar_inputs_or_results() {
        let source =
            SourceFile::from_bytes(FileId::new(1), "fixture.abs".into(), vec![b'0']).unwrap();
        let span = source.span(0, 1).unwrap();
        let list =
            || Value::List(ListValue::new(ScalarType::Int, vec![Value::Int(0)], span).unwrap());
        assert_eq!(
            ScalarValue::try_from(list()),
            Err(ContractError::NonScalarValue)
        );
        let contract = ScalarContract {
            parameters: vec![],
            result: ReturnKind::Scalar(ScalarKind::Int),
        };
        assert_eq!(
            contract.validate_return(list(), &RuntimeLimits::default()),
            Err(ContractError::ReturnType {
                expected: ReturnKind::Scalar(ScalarKind::Int),
                actual: None,
            })
        );
    }

    #[test]
    fn mapping_covers_the_existing_type_universe() {
        for (ty, kind) in [
            (Type::Int, ScalarKind::Int),
            (Type::Float, ScalarKind::Float),
            (Type::Text, ScalarKind::Text),
            (Type::Bool, ScalarKind::Bool),
        ] {
            assert_eq!(ScalarKind::from_checked_type(ty), Some(kind));
            assert_eq!(
                ReturnKind::from_checked_type(ty),
                Some(ReturnKind::Scalar(kind))
            );
        }

        assert_eq!(ScalarKind::from_checked_type(Type::Unit), None);
        assert_eq!(
            ReturnKind::from_checked_type(Type::Unit),
            Some(ReturnKind::Unit)
        );
        for ty in [
            Type::List(ScalarType::Int),
            Type::List(ScalarType::Float),
            Type::List(ScalarType::Text),
            Type::List(ScalarType::Bool),
            Type::Table(SchemaId::from_index(0).unwrap()),
            Type::Document,
        ] {
            assert_eq!(ScalarKind::from_checked_type(ty), None);
            assert_eq!(ReturnKind::from_checked_type(ty), None);
        }
    }
}
