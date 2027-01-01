use crate::model_schema::ModelId;
use crate::syntax::{BinaryOp, ScalarType, TypeAnnotation, UnaryOp};
use crate::table::SchemaId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NominalPayload {
    Scalar(ScalarType),
    Model(ModelId),
    List(ModelId),
}
impl NominalPayload {
    pub fn ty(self) -> Type {
        match self {
            Self::Scalar(scalar) => Type::from_scalar(scalar),
            Self::Model(id) => Type::Model(id),
            Self::List(id) => Type::ModelList(id),
        }
    }
}

/// Only the approved non-recursive compound wrappers. A nominal result
/// failure is either the legacy `text` payload or one exact error model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NominalWrapper {
    Optional(NominalPayload),
    Result {
        success: NominalPayload,
        failure: NominalPayload,
    },
}

fn pack_model_pair(success: ModelId, error: ModelId) -> u16 {
    // MAX_MODELS is 256, so each identity fits in one byte and Type stays
    // within its compact four-byte budget.
    ((error.index() as u16) << 8) | (success.index() as u16)
}

fn unpack_model_pair(packed: u16) -> (ModelId, ModelId) {
    (
        ModelId::from_index(usize::from(packed & 0xff)),
        ModelId::from_index(usize::from(packed >> 8)),
    )
}

impl NominalWrapper {
    pub fn ty(self) -> Type {
        match self {
            Self::Optional(NominalPayload::Scalar(scalar)) => Type::OptionalScalar(scalar),
            Self::Optional(NominalPayload::Model(id)) => Type::OptionalModel(id),
            Self::Optional(NominalPayload::List(id)) => Type::OptionalModelList(id),
            Self::Result {
                success: NominalPayload::Model(id),
                failure: NominalPayload::Scalar(ScalarType::Text),
            } => Type::ResultModel(id),
            Self::Result {
                success: NominalPayload::List(id),
                failure: NominalPayload::Scalar(ScalarType::Text),
            } => Type::ResultModelList(id),
            Self::Result {
                success: NominalPayload::Model(success),
                failure: NominalPayload::Model(error),
            } => Type::ResultModelError(pack_model_pair(success, error)),
            Self::Result {
                success: NominalPayload::List(success),
                failure: NominalPayload::Model(error),
            } => Type::ResultModelListError(pack_model_pair(success, error)),
            // Scalar-success nominal results are not an approved surface;
            // local scalar results use WrapperType instead.
            Self::Result { .. } => Type::Unit,
        }
    }

    pub fn success(self) -> NominalPayload {
        match self {
            Self::Optional(payload) => payload,
            Self::Result { success, .. } => success,
        }
    }

    pub fn failure(self) -> Option<NominalPayload> {
        match self {
            Self::Optional(_) => None,
            Self::Result { failure, .. } => Some(failure),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Type {
    Int,
    Float,
    Text,
    Bool,
    Unit,
    List(ScalarType),
    Table(SchemaId),
    Document,
    Model(ModelId),
    ModelList(ModelId),
    OptionalScalar(ScalarType),
    OptionalModel(ModelId),
    OptionalModelList(ModelId),
    ResultModel(ModelId),
    ResultModelList(ModelId),
    /// Packed success/error model identities; see `pack_model_pair`.
    ResultModelError(u16),
    ResultModelListError(u16),
}

impl Type {
    /// The finite S2 function-signature universe. Table schemas are program-local
    /// and are not candidates for function parameter or return inference.
    pub const ALL: [Self; 9] = [
        Self::Int,
        Self::Float,
        Self::Text,
        Self::Bool,
        Self::Unit,
        Self::List(ScalarType::Int),
        Self::List(ScalarType::Float),
        Self::List(ScalarType::Text),
        Self::List(ScalarType::Bool),
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Int => "Int",
            Self::Float => "Float",
            Self::Text => "Text",
            Self::Bool => "Bool",
            Self::Unit => "Unit",
            Self::List(ScalarType::Int) => "List<Int>",
            Self::List(ScalarType::Float) => "List<Float>",
            Self::List(ScalarType::Text) => "List<Text>",
            Self::List(ScalarType::Bool) => "List<Bool>",
            Self::Table(_) => "Table",
            Self::Document => "Document",
            Self::Model(_) => "Model",
            Self::ModelList(_) => "List<Model>",
            Self::OptionalScalar(_) | Self::OptionalModel(_) | Self::OptionalModelList(_) => {
                "Optional"
            }
            Self::ResultModel(_)
            | Self::ResultModelList(_)
            | Self::ResultModelError(_)
            | Self::ResultModelListError(_) => "Result",
        }
    }

    /// Keep the checked type tag compact: no nested discriminants in Type.
    pub fn nominal_wrapper(self) -> Option<NominalWrapper> {
        match self {
            Self::OptionalScalar(scalar) => {
                Some(NominalWrapper::Optional(NominalPayload::Scalar(scalar)))
            }
            Self::OptionalModel(id) => Some(NominalWrapper::Optional(NominalPayload::Model(id))),
            Self::OptionalModelList(id) => Some(NominalWrapper::Optional(NominalPayload::List(id))),
            Self::ResultModel(id) => Some(NominalWrapper::Result {
                success: NominalPayload::Model(id),
                failure: NominalPayload::Scalar(ScalarType::Text),
            }),
            Self::ResultModelList(id) => Some(NominalWrapper::Result {
                success: NominalPayload::List(id),
                failure: NominalPayload::Scalar(ScalarType::Text),
            }),
            Self::ResultModelError(packed) => {
                let (success, error) = unpack_model_pair(packed);
                Some(NominalWrapper::Result {
                    success: NominalPayload::Model(success),
                    failure: NominalPayload::Model(error),
                })
            }
            Self::ResultModelListError(packed) => {
                let (success, error) = unpack_model_pair(packed);
                Some(NominalWrapper::Result {
                    success: NominalPayload::List(success),
                    failure: NominalPayload::Model(error),
                })
            }
            _ => None,
        }
    }

    pub(crate) fn from_annotation(annotation: TypeAnnotation) -> Self {
        match annotation {
            TypeAnnotation::Scalar(scalar) => Self::from_scalar(scalar),
            TypeAnnotation::List(element) => Self::List(element),
        }
    }

    pub(crate) fn accepts_binding_annotation(self, annotation: TypeAnnotation) -> bool {
        match annotation {
            TypeAnnotation::Scalar(element) => {
                self.as_scalar() == Some(element) || self.list_element() == Some(element)
            }
            TypeAnnotation::List(element) => self == Self::List(element),
        }
    }

    pub fn from_scalar(scalar: ScalarType) -> Self {
        match scalar {
            ScalarType::Int => Self::Int,
            ScalarType::Float => Self::Float,
            ScalarType::Text => Self::Text,
            ScalarType::Bool => Self::Bool,
        }
    }

    pub fn as_scalar(self) -> Option<ScalarType> {
        match self {
            Self::Int => Some(ScalarType::Int),
            Self::Float => Some(ScalarType::Float),
            Self::Text => Some(ScalarType::Text),
            Self::Bool => Some(ScalarType::Bool),
            _ => None,
        }
    }

    pub fn list_element(self) -> Option<ScalarType> {
        match self {
            Self::List(element) => Some(element),
            _ => None,
        }
    }

    /// Exact element type for scalar and nominal lists.
    pub fn element_type(self) -> Option<Self> {
        match self {
            Self::List(element) => Some(Self::from_scalar(element)),
            Self::ModelList(model) => Some(Self::Model(model)),
            _ => None,
        }
    }

    pub fn is_printable(self) -> bool {
        matches!(
            self,
            Self::Int
                | Self::Float
                | Self::Text
                | Self::Bool
                | Self::List(_)
                | Self::Table(_)
                | Self::Document
        )
    }

    pub fn table_schema(self) -> Option<SchemaId> {
        match self {
            Self::Table(id) => Some(id),
            _ => None,
        }
    }

    pub fn unary_result(self, op: UnaryOp) -> Option<Self> {
        match (op, self) {
            (UnaryOp::Negate, Self::Int) => Some(Self::Int),
            (UnaryOp::Negate, Self::Float) => Some(Self::Float),
            (UnaryOp::Not, Self::Bool) => Some(Self::Bool),

            _ => None,
        }
    }

    pub fn binary_result(self, op: BinaryOp, right: Self) -> Option<Self> {
        match (op, self, right) {
            (BinaryOp::Add, Self::Text, Self::Text) => Some(Self::Text),

            (BinaryOp::And | BinaryOp::Or, Self::Bool, Self::Bool) => Some(Self::Bool),

            (
                BinaryOp::Add
                | BinaryOp::Subtract
                | BinaryOp::Multiply
                | BinaryOp::Divide
                | BinaryOp::Remainder,
                left @ (Self::Int | Self::Float),
                right,
            ) if left == right => Some(left),

            (
                BinaryOp::Less | BinaryOp::LessEqual | BinaryOp::Greater | BinaryOp::GreaterEqual,
                left @ (Self::Int | Self::Float),
                right,
            ) if left == right => Some(Self::Bool),

            (BinaryOp::Equal | BinaryOp::NotEqual, left, right)
                if left == right
                    && !matches!(
                        left,
                        Self::Unit
                            | Self::Table(_)
                            | Self::Document
                            | Self::Model(_)
                            | Self::ModelList(_)
                            | Self::OptionalModel(_)
                            | Self::OptionalModelList(_)
                            | Self::ResultModel(_)
                            | Self::ResultModelList(_)
                            | Self::ResultModelError(_)
                            | Self::ResultModelListError(_)
                    ) =>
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
            for ty in [Type::Int, Type::Float, Type::Text, Type::Bool] {
                assert_eq!(ty.binary_result(op, ty), Some(Type::Bool));
            }

            assert_eq!(Type::Int.binary_result(op, Type::Text), None);

            assert_eq!(Type::Unit.binary_result(op, Type::Unit), None);
        }
    }

    #[test]
    fn negation_requires_numeric_type() {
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

    #[test]
    fn logical_operators_require_boolean_operands() {
        let types = [Type::Int, Type::Float, Type::Text, Type::Bool, Type::Unit];
        for left in types {
            assert_eq!(
                left.unary_result(UnaryOp::Not),
                (left == Type::Bool).then_some(Type::Bool)
            );

            for right in types {
                for op in [BinaryOp::And, BinaryOp::Or] {
                    assert_eq!(
                        left.binary_result(op, right),
                        (left == Type::Bool && right == Type::Bool).then_some(Type::Bool)
                    );
                }
            }
        }
    }

    #[test]
    fn list_types_are_distinct_and_printable() {
        let ints = Type::List(ScalarType::Int);
        let texts = Type::List(ScalarType::Text);
        assert_eq!(ints.as_str(), "List<Int>");
        assert_eq!(texts.as_str(), "List<Text>");
        assert_eq!(ints.binary_result(BinaryOp::Equal, ints), Some(Type::Bool));
        assert_eq!(ints.binary_result(BinaryOp::Equal, texts), None);
        assert_eq!(ints.binary_result(BinaryOp::Add, ints), None);
        assert!(ints.is_printable());
        assert!(texts.is_printable());
        assert!(Type::List(ScalarType::Bool).is_printable());
    }

    #[test]
    fn defines_float_and_float_list_types_without_coercion() {
        assert_eq!(Type::Float.as_str(), "Float");
        assert_eq!(Type::Float.as_scalar(), Some(ScalarType::Float));
        assert!(Type::Float.is_printable());
        let list = Type::List(ScalarType::Float);
        assert_eq!(list.as_str(), "List<Float>");
        assert_eq!(list.list_element(), Some(ScalarType::Float));
        assert!(list.is_printable());
        assert_eq!(Type::Float.unary_result(UnaryOp::Negate), Some(Type::Float));
        assert_eq!(Type::Float.unary_result(UnaryOp::Not), None);
        for operator in [
            BinaryOp::Add,
            BinaryOp::Subtract,
            BinaryOp::Multiply,
            BinaryOp::Divide,
            BinaryOp::Remainder,
        ] {
            assert_eq!(
                Type::Float.binary_result(operator, Type::Float),
                Some(Type::Float)
            );
            assert_eq!(Type::Float.binary_result(operator, Type::Int), None);
            assert_eq!(Type::Int.binary_result(operator, Type::Float), None);
        }
        for operator in [
            BinaryOp::Less,
            BinaryOp::LessEqual,
            BinaryOp::Greater,
            BinaryOp::GreaterEqual,
            BinaryOp::Equal,
            BinaryOp::NotEqual,
        ] {
            assert_eq!(
                Type::Float.binary_result(operator, Type::Float),
                Some(Type::Bool)
            );
            assert_eq!(Type::Float.binary_result(operator, Type::Int), None);
        }
        assert_eq!(list.binary_result(BinaryOp::Equal, list), Some(Type::Bool));
        assert_eq!(
            list.binary_result(BinaryOp::Equal, Type::List(ScalarType::Int)),
            None
        );
    }
}
