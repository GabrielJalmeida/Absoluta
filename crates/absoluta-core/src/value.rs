use crate::diag::{Diagnostic, DiagnosticCode};
use crate::float::FiniteFloat;
use crate::model_schema::{ModelId, ModelSchema};
use crate::source::Span;
use crate::syntax::{BinaryOp, ScalarType, UnaryOp};
use crate::table::SchemaId;
use crate::table_runtime::{DocumentValue, TableValue};
use crate::types::{NominalWrapper, Type};

#[derive(Debug, PartialEq, Eq)]
pub struct ListValue {
    element_type: ScalarType,
    items: Vec<Value>,
}

impl ListValue {
    pub(crate) fn new(
        element_type: ScalarType,
        items: Vec<Value>,
        span: Span,
    ) -> Result<Self, Diagnostic> {
        if items
            .iter()
            .any(|item| item.ty() != Type::from_scalar(element_type))
        {
            return Err(invalid_operation(span));
        }

        Ok(Self {
            element_type,
            items,
        })
    }

    pub fn element_type(&self) -> ScalarType {
        self.element_type
    }

    pub fn items(&self) -> &[Value] {
        &self.items
    }

    pub(crate) fn checked_position(&self, index: i64, span: Span) -> Result<usize, Diagnostic> {
        usize::try_from(index)
            .ok()
            .filter(|position| *position < self.items.len())
            .ok_or_else(|| {
                Diagnostic::error(
                    DiagnosticCode::IndexOutOfBounds,
                    format!(
                        "list index {index} out of bounds for length {}",
                        self.items.len()
                    ),
                    Some(span),
                )
            })
    }

    pub(crate) fn replace(
        &mut self,
        position: usize,
        value: Value,
        span: Span,
    ) -> Result<(), Diagnostic> {
        if value.ty() != Type::from_scalar(self.element_type) {
            return Err(invalid_operation(span));
        }
        let item = self
            .items
            .get_mut(position)
            .ok_or_else(|| invalid_operation(span))?;
        *item = value;
        Ok(())
    }

    pub(crate) fn push(&mut self, value: Value, span: Span) -> Result<(), Diagnostic> {
        if value.ty() != Type::from_scalar(self.element_type) {
            return Err(invalid_operation(span));
        }
        self.items
            .try_reserve_exact(1)
            .map_err(|_| invalid_operation(span))?;
        self.items.push(value);
        Ok(())
    }

    pub(crate) fn remove(&mut self, position: usize, span: Span) -> Result<Value, Diagnostic> {
        if position >= self.items.len() {
            return Err(invalid_operation(span));
        }
        Ok(self.items.remove(position))
    }

    pub(crate) fn into_items(self) -> Vec<Value> {
        self.items
    }
}

/// A checked schema identity and its session-bound immutable backing.
/// Boxed in Value so scalar expressions retain their small representation.
#[derive(Debug, PartialEq, Eq)]
pub struct RuntimeTable {
    pub(crate) schema: SchemaId,
    pub(crate) value: TableValue,
}

/// An immutable, program-local nominal value. Construction is restricted to
/// the checked evaluator; model IDs must never cross a program boundary.
#[derive(PartialEq, Eq)]
pub struct RuntimeModel {
    schema: ModelId,
    fields: Vec<Value>,
}

impl std::fmt::Debug for RuntimeModel {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RuntimeModel")
            .field("schema", &self.schema)
            .field("field_count", &self.fields.len())
            .finish_non_exhaustive()
    }
}

impl RuntimeModel {
    pub(crate) fn new(
        schema: &ModelSchema,
        fields: Vec<Value>,
        span: Span,
    ) -> Result<Self, Diagnostic> {
        if fields.len() != schema.fields().len()
            || fields
                .iter()
                .zip(schema.fields())
                .any(|(value, field)| value.ty() != field.ty())
        {
            return Err(invalid_operation(span));
        }
        Ok(Self {
            schema: schema.id(),
            fields,
        })
    }

    pub(crate) fn into_fields(self) -> Vec<Value> {
        self.fields
    }

    /// Copy the already checked, immutable fields without changing the
    /// nominal ID. The evaluator callback charges every copied field.
    pub(crate) fn copy_with(
        &self,
        mut copy: impl FnMut(&Value) -> Result<Value, Diagnostic>,
        span: Span,
    ) -> Result<Self, Diagnostic> {
        let mut fields = Vec::new();
        fields.try_reserve_exact(self.fields.len()).map_err(|_| {
            Diagnostic::error(
                DiagnosticCode::RuntimeLimit,
                "model field copy allocation failed",
                Some(span),
            )
        })?;
        for field in &self.fields {
            let value = copy(field)?;
            if value.ty() != field.ty() {
                return Err(invalid_operation(span));
            }
            fields.push(value);
        }
        Ok(Self {
            schema: self.schema,
            fields,
        })
    }

    pub(crate) fn field(&self, schema: ModelId, position: usize) -> Option<&Value> {
        if self.schema != schema {
            return None;
        }
        self.fields.get(position)
    }
}

/// An immutable, homogeneous list tied to one program-local model schema.
#[derive(PartialEq, Eq)]
pub struct RuntimeModelList {
    schema: ModelId,
    items: Vec<Value>,
}

impl std::fmt::Debug for RuntimeModelList {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RuntimeModelList")
            .field("schema", &self.schema)
            .field("item_count", &self.items.len())
            .finish_non_exhaustive()
    }
}

impl RuntimeModelList {
    pub(crate) fn new(schema: ModelId, items: Vec<Value>, span: Span) -> Result<Self, Diagnostic> {
        if items.iter().any(|item| item.ty() != Type::Model(schema)) {
            return Err(invalid_operation(span));
        }
        Ok(Self { schema, items })
    }

    pub(crate) fn schema(&self) -> ModelId {
        self.schema
    }

    pub(crate) fn items(&self) -> &[Value] {
        &self.items
    }

    pub(crate) fn into_items(self) -> Vec<Value> {
        self.items
    }

    pub(crate) fn checked_position(&self, index: i64, span: Span) -> Result<usize, Diagnostic> {
        usize::try_from(index)
            .ok()
            .filter(|position| *position < self.items.len())
            .ok_or_else(|| {
                Diagnostic::error(
                    DiagnosticCode::IndexOutOfBounds,
                    format!(
                        "list index {index} out of bounds for length {}",
                        self.items.len()
                    ),
                    Some(span),
                )
            })
    }

    pub(crate) fn set_item(
        &mut self,
        position: usize,
        value: Value,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        if value.ty() != Type::Model(self.schema) {
            return Err(invalid_operation(span));
        }
        let item = self
            .items
            .get_mut(position)
            .ok_or_else(|| invalid_operation(span))?;
        Ok(std::mem::replace(item, value))
    }

    pub(crate) fn push(&mut self, value: Value, span: Span) -> Result<(), Diagnostic> {
        if value.ty() != Type::Model(self.schema) {
            return Err(invalid_operation(span));
        }
        self.items
            .try_reserve_exact(1)
            .map_err(|_| invalid_operation(span))?;
        self.items.push(value);
        Ok(())
    }

    pub(crate) fn remove(&mut self, position: usize, span: Span) -> Result<Value, Diagnostic> {
        if position >= self.items.len() {
            return Err(invalid_operation(span));
        }
        Ok(self.items.remove(position))
    }
}

/// An immutable wrapper of a checked, nonrecursive nominal payload.
#[derive(PartialEq, Eq)]
pub struct RuntimeWrapper {
    kind: NominalWrapper,
    active: bool,
    payload: Option<Value>,
}

impl std::fmt::Debug for RuntimeWrapper {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RuntimeWrapper")
            .field("kind", &self.kind)
            .field("active", &self.active)
            .finish_non_exhaustive()
    }
}

impl RuntimeWrapper {
    pub(crate) fn new(
        kind: NominalWrapper,
        active: bool,
        payload: Option<Value>,
        span: Span,
    ) -> Result<Self, Diagnostic> {
        let expected = if active {
            Some(kind.success().ty())
        } else if matches!(kind, NominalWrapper::Result(_)) {
            Some(Type::Text)
        } else {
            None
        };
        if payload.as_ref().map(Value::ty) != expected {
            return Err(invalid_operation(span));
        }
        Ok(Self {
            kind,
            active,
            payload,
        })
    }
    pub(crate) fn kind(&self) -> NominalWrapper {
        self.kind
    }
    pub(crate) fn active(&self) -> bool {
        self.active
    }
    pub(crate) fn payload(&self) -> Option<&Value> {
        self.payload.as_ref()
    }
    pub(crate) fn into_payload(self) -> Option<Value> {
        self.payload
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Value {
    Int(i64),
    Float(FiniteFloat),
    Text(String),
    Bool(bool),
    List(ListValue),
    Table(Box<RuntimeTable>),
    Document(DocumentValue),
    Model(Box<RuntimeModel>),
    ModelList(Box<RuntimeModelList>),
    Wrapper(Box<RuntimeWrapper>),
    Unit,
}

impl Value {
    pub fn ty(&self) -> Type {
        match self {
            Self::Int(_) => Type::Int,
            Self::Float(_) => Type::Float,
            Self::Text(_) => Type::Text,
            Self::Bool(_) => Type::Bool,
            Self::Unit => Type::Unit,
            Self::List(list) => Type::List(list.element_type()),
            Self::Table(table) => Type::Table(table.schema),
            Self::Document(_) => Type::Document,
            Self::Model(model) => Type::Model(model.schema),
            Self::ModelList(list) => Type::ModelList(list.schema),
            Self::Wrapper(wrapper) => wrapper.kind().ty(),
        }
    }

    pub fn unary(self, op: UnaryOp, span: Span) -> Result<Self, Diagnostic> {
        match (op, self) {
            (UnaryOp::Negate, Self::Int(value)) => value
                .checked_neg()
                .map(Self::Int)
                .ok_or_else(|| overflow(span)),

            (UnaryOp::Negate, Self::Float(value)) => checked_float(-value.get(), span),

            (UnaryOp::Not, Self::Bool(value)) => Ok(Self::Bool(!value)),

            _ => Err(invalid_operation(span)),
        }
    }

    pub fn binary(
        self,
        op: BinaryOp,
        right: Self,
        span: Span,
        max_text_bytes: usize,
    ) -> Result<Self, Diagnostic> {
        match (op, self, right) {
            (op, Self::Int(left), Self::Int(right)) => Self::integer_binary(op, left, right, span),
            (op, Self::Float(left), Self::Float(right)) => {
                Self::float_binary(op, left.get(), right.get(), span)
            }

            (BinaryOp::Add, Self::Text(mut left), Self::Text(right)) => {
                let length = left.len().checked_add(right.len());

                if length.is_none_or(|len| len > max_text_bytes) {
                    return Err(text_limit(span));
                }

                left.try_reserve_exact(right.len())
                    .map_err(|_| text_limit(span))?;

                left.push_str(&right);

                Ok(Self::Text(left))
            }

            (BinaryOp::Equal, Self::Text(left), Self::Text(right)) => Ok(Self::Bool(left == right)),

            (BinaryOp::NotEqual, Self::Text(left), Self::Text(right)) => {
                Ok(Self::Bool(left != right))
            }

            (BinaryOp::Equal, Self::List(left), Self::List(right))
                if left.element_type == right.element_type =>
            {
                Ok(Self::Bool(left == right))
            }

            (BinaryOp::NotEqual, Self::List(left), Self::List(right))
                if left.element_type == right.element_type =>
            {
                Ok(Self::Bool(left != right))
            }

            // These operations receive already evaluated values. Lazy
            // evaluation is handled by the interpreter, not by Value.
            (BinaryOp::And, Self::Bool(left), Self::Bool(right)) => Ok(Self::Bool(left && right)),

            (BinaryOp::Or, Self::Bool(left), Self::Bool(right)) => Ok(Self::Bool(left || right)),

            (BinaryOp::Equal, Self::Bool(left), Self::Bool(right)) => Ok(Self::Bool(left == right)),

            (BinaryOp::NotEqual, Self::Bool(left), Self::Bool(right)) => {
                Ok(Self::Bool(left != right))
            }

            _ => Err(invalid_operation(span)),
        }
    }

    fn float_binary(op: BinaryOp, left: f64, right: f64, span: Span) -> Result<Self, Diagnostic> {
        if matches!(op, BinaryOp::Divide | BinaryOp::Remainder) && right == 0.0 {
            return Err(Diagnostic::error(
                DiagnosticCode::DivisionByZero,
                "division or remainder by zero",
                Some(span),
            ));
        }
        let result = match op {
            BinaryOp::Add => left + right,
            BinaryOp::Subtract => left - right,
            BinaryOp::Multiply => left * right,
            BinaryOp::Divide => left / right,
            BinaryOp::Remainder => left % right,
            BinaryOp::Equal => return Ok(Self::Bool(left == right)),
            BinaryOp::NotEqual => return Ok(Self::Bool(left != right)),
            BinaryOp::Less => return Ok(Self::Bool(left < right)),
            BinaryOp::LessEqual => return Ok(Self::Bool(left <= right)),
            BinaryOp::Greater => return Ok(Self::Bool(left > right)),
            BinaryOp::GreaterEqual => return Ok(Self::Bool(left >= right)),
            BinaryOp::And | BinaryOp::Or => return Err(invalid_operation(span)),
        };
        checked_float(result, span)
    }

    fn integer_binary(op: BinaryOp, left: i64, right: i64, span: Span) -> Result<Self, Diagnostic> {
        if matches!(op, BinaryOp::Divide | BinaryOp::Remainder) && right == 0 {
            return Err(Diagnostic::error(
                DiagnosticCode::DivisionByZero,
                "division or remainder by zero",
                Some(span),
            ));
        }

        let result = match op {
            BinaryOp::Add => left.checked_add(right),

            BinaryOp::Subtract => left.checked_sub(right),

            BinaryOp::Multiply => left.checked_mul(right),

            BinaryOp::Divide => left.checked_div(right),

            BinaryOp::Remainder => left.checked_rem(right),

            BinaryOp::Equal => {
                return Ok(Self::Bool(left == right));
            }

            BinaryOp::NotEqual => {
                return Ok(Self::Bool(left != right));
            }

            BinaryOp::Less => {
                return Ok(Self::Bool(left < right));
            }

            BinaryOp::LessEqual => {
                return Ok(Self::Bool(left <= right));
            }

            BinaryOp::Greater => {
                return Ok(Self::Bool(left > right));
            }

            BinaryOp::GreaterEqual => {
                return Ok(Self::Bool(left >= right));
            }

            BinaryOp::And | BinaryOp::Or => {
                return Err(invalid_operation(span));
            }
        };

        result.map(Self::Int).ok_or_else(|| overflow(span))
    }
}

fn checked_float(value: f64, span: Span) -> Result<Value, Diagnostic> {
    FiniteFloat::new(value).map(Value::Float).ok_or_else(|| {
        Diagnostic::error(
            DiagnosticCode::ArithmeticOverflow,
            "floating-point arithmetic produced a non-finite result",
            Some(span),
        )
    })
}

fn overflow(span: Span) -> Diagnostic {
    Diagnostic::error(
        DiagnosticCode::ArithmeticOverflow,
        "integer arithmetic overflow",
        Some(span),
    )
}

fn text_limit(span: Span) -> Diagnostic {
    Diagnostic::error(
        DiagnosticCode::RuntimeLimit,
        "runtime text size limit exceeded",
        Some(span),
    )
}

fn invalid_operation(span: Span) -> Diagnostic {
    Diagnostic::error(
        DiagnosticCode::InternalError,
        "invalid operation on runtime values",
        Some(span),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::{FileId, SourceFile};

    fn span() -> Span {
        let source =
            SourceFile::from_bytes(FileId::new(1), "test.abs".to_string(), b"x".to_vec()).unwrap();

        source.span(0, 1).unwrap()
    }

    fn binary(left: Value, op: BinaryOp, right: Value) -> Result<Value, Diagnostic> {
        left.binary(op, right, span(), 1024)
    }

    #[test]
    fn preserves_value_types() {
        assert_eq!(Value::Int(42).ty(), Type::Int);

        assert_eq!(Value::Text("Gabriel".to_string()).ty(), Type::Text);

        assert_eq!(Value::Bool(true).ty(), Type::Bool);

        assert_eq!(Value::Unit.ty(), Type::Unit);
    }

    #[test]
    fn evaluates_integer_arithmetic() {
        for (left, op, right, expected) in [
            (10, BinaryOp::Add, 5, 15),
            (10, BinaryOp::Subtract, 5, 5),
            (10, BinaryOp::Multiply, 5, 50),
            (10, BinaryOp::Divide, 5, 2),
            (10, BinaryOp::Remainder, 3, 1),
            (-7, BinaryOp::Divide, 3, -2),
            (-7, BinaryOp::Remainder, 3, -1),
        ] {
            let result = binary(Value::Int(left), op, Value::Int(right)).unwrap();

            assert_eq!(result, Value::Int(expected));
        }
    }

    #[test]
    fn evaluates_integer_comparisons() {
        for (op, expected) in [
            (BinaryOp::Equal, false),
            (BinaryOp::NotEqual, true),
            (BinaryOp::Less, true),
            (BinaryOp::LessEqual, true),
            (BinaryOp::Greater, false),
            (BinaryOp::GreaterEqual, false),
        ] {
            let result = binary(Value::Int(10), op, Value::Int(20)).unwrap();

            assert_eq!(result, Value::Bool(expected));
        }
    }

    #[test]
    fn evaluates_text_and_boolean_equality() {
        assert_eq!(
            binary(
                Value::Text("Absoluta".to_string()),
                BinaryOp::Equal,
                Value::Text("Absoluta".to_string()),
            )
            .unwrap(),
            Value::Bool(true)
        );

        assert_eq!(
            binary(
                Value::Text("a".to_string()),
                BinaryOp::NotEqual,
                Value::Text("b".to_string()),
            )
            .unwrap(),
            Value::Bool(true)
        );

        assert_eq!(
            binary(Value::Bool(true), BinaryOp::Equal, Value::Bool(false),).unwrap(),
            Value::Bool(false)
        );

        assert_eq!(
            binary(Value::Bool(true), BinaryOp::NotEqual, Value::Bool(false),).unwrap(),
            Value::Bool(true)
        );
    }

    #[test]
    fn concatenates_text() {
        let result = binary(
            Value::Text("Hello, ".to_string()),
            BinaryOp::Add,
            Value::Text("World!".to_string()),
        )
        .unwrap();

        assert_eq!(result, Value::Text("Hello, World!".to_string()));
    }

    #[test]
    fn limits_text_size_in_bytes() {
        let result = Value::Text("é".to_string())
            .binary(BinaryOp::Add, Value::Text("a".to_string()), span(), 3)
            .unwrap();

        assert_eq!(result, Value::Text("éa".to_string()));

        let error = Value::Text("é".to_string())
            .binary(BinaryOp::Add, Value::Text("a".to_string()), span(), 2)
            .unwrap_err();

        assert_eq!(error.code, DiagnosticCode::RuntimeLimit);
    }

    #[test]
    fn evaluates_negation() {
        let result = Value::Int(10).unary(UnaryOp::Negate, span()).unwrap();

        assert_eq!(result, Value::Int(-10));
    }

    #[test]
    fn rejects_arithmetic_overflow() {
        for (left, op, right) in [
            (i64::MAX, BinaryOp::Add, 1),
            (i64::MIN, BinaryOp::Subtract, 1),
            (i64::MAX, BinaryOp::Multiply, 2),
            (i64::MIN, BinaryOp::Divide, -1),
            (i64::MIN, BinaryOp::Remainder, -1),
        ] {
            let error = binary(Value::Int(left), op, Value::Int(right)).unwrap_err();

            assert_eq!(error.code, DiagnosticCode::ArithmeticOverflow);
        }

        let error = Value::Int(i64::MIN)
            .unary(UnaryOp::Negate, span())
            .unwrap_err();

        assert_eq!(error.code, DiagnosticCode::ArithmeticOverflow);
    }

    #[test]
    fn rejects_division_by_zero() {
        for op in [BinaryOp::Divide, BinaryOp::Remainder] {
            let error = binary(Value::Int(10), op, Value::Int(0)).unwrap_err();

            assert_eq!(error.code, DiagnosticCode::DivisionByZero);
        }
    }

    #[test]
    fn rejects_inconsistent_runtime_types() {
        let error = binary(Value::Int(10), BinaryOp::Add, Value::Bool(true)).unwrap_err();

        assert_eq!(error.code, DiagnosticCode::InternalError);
    }

    #[test]
    fn evaluates_logical_truth_tables() {
        for left in [false, true] {
            assert_eq!(
                Value::Bool(left).unary(UnaryOp::Not, span()).unwrap(),
                Value::Bool(!left)
            );
            for right in [false, true] {
                for (op, expected) in [
                    (BinaryOp::And, left && right),
                    (BinaryOp::Or, left || right),
                ] {
                    assert_eq!(
                        binary(Value::Bool(left), op, Value::Bool(right)).unwrap(),
                        Value::Bool(expected)
                    );
                }
            }
        }
    }

    #[test]
    fn rejects_non_boolean_runtime_logical_operations() {
        for op in [BinaryOp::And, BinaryOp::Or] {
            assert_eq!(
                binary(Value::Int(1), op, Value::Int(0)).unwrap_err().code,
                DiagnosticCode::InternalError
            );
            assert_eq!(
                binary(Value::Bool(true), op, Value::Int(1))
                    .unwrap_err()
                    .code,
                DiagnosticCode::InternalError
            );
        }
        assert_eq!(
            Value::Int(1).unary(UnaryOp::Not, span()).unwrap_err().code,
            DiagnosticCode::InternalError
        );
    }

    #[test]
    fn validates_runtime_list_elements() {
        assert!(ListValue::new(ScalarType::Int, vec![Value::Int(1)], span()).is_ok());
        assert!(ListValue::new(ScalarType::Int, vec![Value::Bool(true)], span()).is_err());
        let empty = ListValue::new(ScalarType::Text, Vec::new(), span()).unwrap();
        assert_eq!(Value::List(empty).ty(), Type::List(ScalarType::Text));
    }

    #[test]
    fn validates_list_positions_without_signed_index_wraparound() {
        let list = ListValue::new(ScalarType::Int, vec![Value::Int(7)], span()).unwrap();
        assert_eq!(list.checked_position(0, span()).unwrap(), 0);
        for index in [-1, i64::MIN, 1, i64::MAX] {
            let error = list.checked_position(index, span()).unwrap_err();
            assert_eq!(error.code, DiagnosticCode::IndexOutOfBounds);
        }
    }

    #[test]
    fn replacing_an_element_preserves_list_type_length_and_order() {
        let mut list =
            ListValue::new(ScalarType::Int, vec![Value::Int(7), Value::Int(8)], span()).unwrap();
        assert!(list.replace(0, Value::Bool(true), span()).is_err());
        assert!(list.replace(2, Value::Int(9), span()).is_err());
        assert_eq!(list.items(), &[Value::Int(7), Value::Int(8)]);
        list.replace(1, Value::Int(9), span()).unwrap();
        assert_eq!(list.element_type(), ScalarType::Int);
        assert_eq!(list.items(), &[Value::Int(7), Value::Int(9)]);
    }

    #[test]
    fn evaluates_checked_float_arithmetic_and_comparisons() {
        let float = |value| Value::Float(FiniteFloat::new(value).unwrap());
        for (a, op, b, expected) in [
            (1.5, BinaryOp::Add, 2.0, 3.5),
            (2.5, BinaryOp::Subtract, 1.0, 1.5),
            (1.5, BinaryOp::Multiply, 2.0, 3.0),
            (10.0, BinaryOp::Divide, 4.0, 2.5),
            (-5.5, BinaryOp::Remainder, 2.0, -1.5),
        ] {
            assert_eq!(binary(float(a), op, float(b)).unwrap(), float(expected));
        }
        for (op, expected) in [
            (BinaryOp::Equal, false),
            (BinaryOp::NotEqual, true),
            (BinaryOp::Less, true),
            (BinaryOp::LessEqual, true),
            (BinaryOp::Greater, false),
            (BinaryOp::GreaterEqual, false),
        ] {
            assert_eq!(
                binary(float(1.5), op, float(2.5)).unwrap(),
                Value::Bool(expected)
            );
        }
        assert_eq!(
            float(1.5).unary(UnaryOp::Negate, span()).unwrap(),
            float(-1.5)
        );
        assert_eq!(
            binary(float(-0.0), BinaryOp::Equal, float(0.0)).unwrap(),
            Value::Bool(true)
        );
        assert_eq!(
            float(-0.0).unary(UnaryOp::Negate, span()).unwrap(),
            float(0.0)
        );
    }

    #[test]
    fn rejects_float_overflow_and_signed_zero_division_and_remainder() {
        let float = |value| Value::Float(FiniteFloat::new(value).unwrap());
        for op in [BinaryOp::Divide, BinaryOp::Remainder] {
            for zero in [0.0, -0.0] {
                assert_eq!(
                    binary(float(1.0), op, float(zero)).unwrap_err().code,
                    DiagnosticCode::DivisionByZero
                );
            }
        }
        for (a, op, b) in [
            (f64::MAX, BinaryOp::Add, f64::MAX),
            (f64::MIN, BinaryOp::Subtract, f64::MAX),
            (f64::MAX, BinaryOp::Multiply, 2.0),
            (1.0, BinaryOp::Divide, f64::from_bits(1)),
        ] {
            assert_eq!(
                binary(float(a), op, float(b)).unwrap_err().code,
                DiagnosticCode::ArithmeticOverflow
            );
        }
        assert_eq!(
            binary(float(1.0), BinaryOp::Add, Value::Int(1))
                .unwrap_err()
                .code,
            DiagnosticCode::InternalError
        );
        assert_eq!(
            binary(float(f64::from_bits(1)), BinaryOp::Divide, float(2.0)).unwrap(),
            float(0.0)
        );
    }

    #[test]
    fn validates_float_list_element_types_and_equality() {
        let float = |x| Value::Float(FiniteFloat::new(x).unwrap());
        let mut list =
            ListValue::new(ScalarType::Float, vec![float(-0.0), float(2.5)], span()).unwrap();
        let same = ListValue::new(ScalarType::Float, vec![float(0.0), float(2.5)], span()).unwrap();
        assert_eq!(list, same);
        assert!(list.replace(0, Value::Int(1), span()).is_err());
        list.replace(0, float(1.25), span()).unwrap();
        assert_eq!(list.items(), &[float(1.25), float(2.5)]);
    }
}
