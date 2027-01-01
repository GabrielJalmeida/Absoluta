use crate::source::Span;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScalarType {
    Int,
    Float,
    Text,
    Bool,
}

impl ScalarType {
    pub(crate) fn from_keyword(name: &str) -> Option<Self> {
        match name {
            "int" => Some(Self::Int),
            "float" => Some(Self::Float),
            "text" => Some(Self::Text),
            "bool" => Some(Self::Bool),
            _ => None,
        }
    }
}

/// A surface annotation, not an expanded runtime type universe. Scalar
/// binding annotations retain the legacy scalar-or-list context in the
/// checker. An explicit List annotation always denotes a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeAnnotation {
    Scalar(ScalarType),
    List(ScalarType),
}

impl TypeAnnotation {
    pub(crate) fn element(self) -> ScalarType {
        match self {
            Self::Scalar(element) | Self::List(element) => element,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    And,
    Or,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Negate,
    Not,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Debug, PartialEq, Eq)]
pub enum TextPart<T> {
    Literal(String),
    Value(T),
}

/// A command option retains its source label until semantic resolution.
#[derive(Debug, PartialEq, Eq)]
pub struct NamedArgument<T> {
    pub name: String,
    pub name_span: Span,
    pub value: T,
}

/// A read-only model field projection. The target is an expression so
/// approved composition can be read as `pedido.cliente.nome`.
#[derive(Debug, PartialEq, Eq)]
pub struct ModelFieldAccess<T> {
    pub target: Box<T>,
    pub field: String,
    pub field_span: Span,
}

/// Finite field composition approved for domain models. There is no nested
/// wrapper, list-of-list, result field or recursive type in this surface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldAnnotation {
    Data(TypeAnnotation),
    Model { name: String, span: Span },
    ModelList { name: String, span: Span },
    OptionalScalar(ScalarType),
    OptionalModel { name: String, span: Span },
    OptionalModelList { name: String, span: Span },
}

#[derive(Debug, PartialEq, Eq)]
pub enum ExprKind {
    Integer(String),
    Float(String),
    Name(String),
    ModelField(Box<ModelFieldAccess<Expr>>),
    /// Indented model construction. The parser creates this only in the two
    /// approved statement positions: `return Produto:` and
    /// `produtos.add Produto:`.
    ModelConstruction(Box<ModelConstruction<Expr>>),
    Text(String),
    Interpolated(Vec<TextPart<Expr>>),
    Bool(bool),
    List(Vec<Expr>),
    Index {
        target: Box<Expr>,
        index: Box<Expr>,
    },

    Call {
        callee: String,
        args: Vec<Expr>,
        style: CallStyle,
    },

    /// Contextual table filtering form; predicate keeps the general expression AST.
    Filter {
        table: String,
        table_span: Span,
        predicate: Box<Expr>,
    },

    NamedCommand {
        callee: String,
        first: Box<Expr>,
        options: Vec<NamedArgument<Expr>>,
    },

    Unary {
        op: UnaryOp,
        operand: Box<Expr>,
    },

    Binary {
        op: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },

    Group(Box<Expr>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallStyle {
    Command,
    Regular,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Program {
    pub statements: Vec<Stmt>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
}

/// Function-only surface annotation. A nominal name is resolved in its
/// declaration's module, before checking any function bodies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignatureAnnotation {
    Data(TypeAnnotation),
    Model { name: String, span: Span },
    ModelList { name: String, span: Span },
    Wrapper(NominalWrapperAnnotation),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NominalWrapperAnnotation {
    pub optional: bool,
    pub list: bool,
    pub model: String,
    pub span: Span,
    /// Result failure type name: `text` or one exact error model.
    pub error: Option<(String, Span)>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum NominalWrapperInit<T> {
    None,
    PresentOrReturned(T),
    Success(T),
    Failure(T),
    Returned(T),
}

impl<T> NominalWrapperInit<T> {
    pub fn map<U>(self, map: impl FnOnce(T) -> U) -> NominalWrapperInit<U> {
        match self {
            Self::None => NominalWrapperInit::None,
            Self::PresentOrReturned(value) => NominalWrapperInit::PresentOrReturned(map(value)),
            Self::Success(value) => NominalWrapperInit::Success(map(value)),
            Self::Failure(value) => NominalWrapperInit::Failure(map(value)),
            Self::Returned(value) => NominalWrapperInit::Returned(map(value)),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct NominalWrapperBinding<T> {
    pub kind: NominalWrapperAnnotation,
    pub name: String,
    pub name_span: Span,
    pub init: NominalWrapperInit<T>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Parameter {
    pub name: String,
    pub name_span: Span,
    pub annotation: Option<SignatureAnnotation>,
}

/// Explicit local optional/result scalar payloads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WrapperType {
    Optional(ScalarType),
    Result {
        success: ScalarType,
        failure: ScalarType,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub struct WrapperBinding<T> {
    pub kind: WrapperType,
    pub name: String,
    pub name_span: Span,
    pub active: bool,
    pub payload: Option<T>,
}

/// A named, top-level data schema; declaring it does not create a value.
#[derive(Debug, PartialEq, Eq)]
pub struct ModelDecl {
    pub name: String,
    pub name_span: Span,
    pub fields: Vec<ModelFieldDecl>,
}

/// Construction of a named local model using an indented set of initializers.
#[derive(Debug, PartialEq, Eq)]
pub struct ModelBinding<T> {
    pub model: String,
    pub model_span: Span,
    pub name: String,
    pub name_span: Span,
    pub fields: Vec<NamedArgument<T>>,
}

/// An unnamed model value built with the same indented field block as a
/// named model binding.
#[derive(Debug, PartialEq, Eq)]
pub struct ModelConstruction<T> {
    pub model: String,
    pub model_span: Span,
    pub fields: Vec<NamedArgument<T>>,
}

/// A new immutable binding of a model already returned by a function.
/// This is not an alternative model constructor.
#[derive(Debug, PartialEq, Eq)]
pub struct ModelValueBinding<T> {
    pub list: bool,
    pub model: String,
    pub model_span: Span,
    pub name: String,
    pub name_span: Span,
    pub value: T,
}

/// Explicit immutable homogeneous list of nominal model values.
#[derive(Debug, PartialEq, Eq)]
pub struct ModelListBinding<T> {
    pub model: String,
    pub model_span: Span,
    pub name: String,
    pub name_span: Span,
    pub items: Vec<T>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ModelFieldDecl {
    pub name: String,
    pub name_span: Span,
    pub annotation: FieldAnnotation,
}

#[derive(Debug, PartialEq, Eq)]
pub struct FunctionDecl {
    pub name: String,
    pub name_span: Span,
    pub parameters: Vec<Parameter>,
    pub return_type: Option<SignatureAnnotation>,
    pub body: Vec<Stmt>,
}

/// One statically declared table column. Types reuse the existing scalar universe.
#[derive(Debug, PartialEq, Eq)]
pub struct ColumnDecl {
    pub kind: ScalarType,
    pub type_span: Span,
    pub name: String,
    pub name_span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentView {
    Preview,
    Columns,
    Sheets,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListActionKind {
    Add,
    Remove,
}

#[derive(Debug, PartialEq, Eq)]
pub enum StmtKind {
    Inspect {
        name: String,
        name_span: Span,
        path: Box<Expr>,
        separator: Option<Box<Expr>>,
        sheet: Option<Box<Expr>>,
    },
    ShowDocument {
        name: String,
        name_span: Span,
        view: DocumentView,
    },
    /// Table read binding. Its schema is syntax, not a runtime object or block.
    ReadTable {
        name: String,
        name_span: Span,
        from_span: Span,
        path: Box<Expr>,
        separator: Option<Box<Expr>>,
        columns: Vec<ColumnDecl>,
    },
    /// XLSX read binding with explicit sheet and typed columns.
    ReadTableXlsx {
        name: String,
        name_span: Span,
        from_span: Span,
        path: Box<Expr>,
        sheet: Box<Expr>,
        columns: Vec<ColumnDecl>,
    },
    /// File read binding. The path is evaluated before introducing the name.
    Read {
        name: String,
        name_span: Span,
        from_span: Span,
        path: Box<Expr>,
    },
    Ask {
        annotation: Option<ScalarType>,
        name: String,
        name_span: Span,
        prompt: Option<Box<Expr>>,
    },
    WrapperBinding(Box<WrapperBinding<Expr>>),
    NominalWrapperBinding(Box<NominalWrapperBinding<Expr>>),
    Use(String),
    Model(Box<ModelDecl>),
    ModelBinding(Box<ModelBinding<Expr>>),
    ModelValueBinding(Box<ModelValueBinding<Expr>>),
    ModelListBinding(Box<ModelListBinding<Expr>>),
    Function(Box<FunctionDecl>),
    PublicFunction(Box<FunctionDecl>),
    Return(Option<Box<Expr>>),
    ImplicitReturn(Box<Expr>),

    Binding {
        annotation: Option<TypeAnnotation>,
        name: String,
        name_span: Span,
        value: Expr,
    },

    IndexAssignment {
        name: String,
        name_span: Span,
        index: Box<Expr>,
        value: Expr,
    },

    ListAction {
        name: String,
        name_span: Span,
        action: ListActionKind,
        action_span: Span,
        argument: Expr,
    },

    Call(Expr),

    For {
        name: String,
        name_span: Span,
        iterable: Expr,
        body: Vec<Stmt>,
    },

    If {
        branches: Vec<(Expr, Vec<Stmt>)>,
        else_body: Option<Vec<Stmt>>,
    },
}
