use crate::syntax::{BinaryOp, UnaryOp};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Type {
    Int,
    Text,
    Bool,
    Unit,
}

impl Type {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Int => "Int",
            Self::Text => "Text",
            Self::Bool => "Bool",
            Self::Unit => "Unit",
        }
    }

    pub fn is_printable(self) -> bool {
        matches!(self, Self::Int | Self::Text | Self::Bool)
    }

    pub fn unary_result(self, op: UnaryOp) -> Option<Self> {
        match (op, self) {
            (UnaryOp::Negate, Self::Int) => Some(Self::Int),

            _ => None,
        }
    }

    pub fn binary_result(self, op: BinaryOp, right: Self) -> Option<Self> {
        match (op, self, right) {
            (BinaryOp::Add, Self::Text, Self::Text) => Some(Self::Text),

            (
                BinaryOp::Add
                | BinaryOp::Subtract
                | BinaryOp::Multiply
                | BinaryOp::Divide
                | BinaryOp::Remainder,
                Self::Int,
                Self::Int,
            ) => Some(Self::Int),

            (
                BinaryOp::Less | BinaryOp::LessEqual | BinaryOp::Greater | BinaryOp::GreaterEqual,
                Self::Int,
                Self::Int,
            ) => Some(Self::Bool),

            (BinaryOp::Equal | BinaryOp::NotEqual, left, right)
                if left == right && left != Self::Unit =>
            {
                Some(Self::Bool)
            }

            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_type_names() {
        assert_eq!(Type::Int.as_str(), "Int");
        assert_eq!(Type::Text.as_str(), "Text");
        assert_eq!(Type::Bool.as_str(), "Bool");
        assert_eq!(Type::Unit.as_str(), "Unit");
    }

    #[test]
    fn integer_arithmetic_returns_integer() {
        for op in [
            BinaryOp::Add,
            BinaryOp::Subtract,
            BinaryOp::Multiply,
            BinaryOp::Divide,
            BinaryOp::Remainder,
        ] {
            assert_eq!(Type::Int.binary_result(op, Type::Int), Some(Type::Int));
        }
    }

    #[test]
    fn supports_text_concatenation() {
        assert_eq!(
            Type::Text.binary_result(BinaryOp::Add, Type::Text),
            Some(Type::Text)
        );

        assert_eq!(
            Type::Text.binary_result(BinaryOp::Multiply, Type::Text),
            None
        );
    }

    #[test]
    fn rejects_implicit_type_coercion() {
        assert_eq!(Type::Int.binary_result(BinaryOp::Add, Type::Text), None);

        assert_eq!(Type::Text.binary_result(BinaryOp::Add, Type::Int), None);

        assert_eq!(Type::Bool.binary_result(BinaryOp::Add, Type::Int), None);
    }

    #[test]
    fn integer_comparisons_return_boolean() {
        for op in [
            BinaryOp::Less,
            BinaryOp::LessEqual,
            BinaryOp::Greater,
            BinaryOp::GreaterEqual,
        ] {
            assert_eq!(Type::Int.binary_result(op, Type::Int), Some(Type::Bool));

            assert_eq!(Type::Bool.binary_result(op, Type::Bool), None);
        }
    }

    #[test]
    fn equality_requires_compatible_types() {
        for op in [BinaryOp::Equal, BinaryOp::NotEqual] {
            for ty in [Type::Int, Type::Text, Type::Bool] {
                assert_eq!(ty.binary_result(op, ty), Some(Type::Bool));
            }

            assert_eq!(Type::Int.binary_result(op, Type::Text), None);

            assert_eq!(Type::Unit.binary_result(op, Type::Unit), None);
        }
    }

    #[test]
    fn negation_requires_integer() {
        assert_eq!(Type::Int.unary_result(UnaryOp::Negate), Some(Type::Int));

        for ty in [Type::Text, Type::Bool, Type::Unit] {
            assert_eq!(ty.unary_result(UnaryOp::Negate), None);
        }
    }

    #[test]
    fn only_printable_values_can_be_displayed() {
        assert!(Type::Int.is_printable());
        assert!(Type::Text.is_printable());
        assert!(Type::Bool.is_printable());

        assert!(!Type::Unit.is_printable());
    }
}
