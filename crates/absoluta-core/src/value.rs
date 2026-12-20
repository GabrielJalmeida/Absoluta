use crate::diag::{Diagnostic, DiagnosticCode};
use crate::source::Span;
use crate::syntax::{BinaryOp, UnaryOp};
use crate::types::Type;

#[derive(Debug, PartialEq, Eq)]
pub enum Value {
    Int(i64),
    Text(String),
    Bool(bool),
    Unit,
}

impl Value {
    pub fn ty(&self) -> Type {
        match self {
            Self::Int(_) => Type::Int,
            Self::Text(_) => Type::Text,
            Self::Bool(_) => Type::Bool,
            Self::Unit => Type::Unit,
        }
    }

    pub fn unary(self, op: UnaryOp, span: Span) -> Result<Self, Diagnostic> {
        match (op, self) {
            (UnaryOp::Negate, Self::Int(value)) => value
                .checked_neg()
                .map(Self::Int)
                .ok_or_else(|| overflow(span)),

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

            (BinaryOp::Equal, Self::Bool(left), Self::Bool(right)) => Ok(Self::Bool(left == right)),

            (BinaryOp::NotEqual, Self::Bool(left), Self::Bool(right)) => {
                Ok(Self::Bool(left != right))
            }

            _ => Err(invalid_operation(span)),
        }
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
        };

        result.map(Self::Int).ok_or_else(|| overflow(span))
    }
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
}
