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

#[derive(Debug, PartialEq, Eq)]
pub enum ExprKind {
    Integer(String),
    Float(String),
    Name(String),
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

#[derive(Debug, PartialEq, Eq)]
pub struct Parameter {
    pub name: String,
    pub name_span: Span,
    pub annotation: Option<ScalarType>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct FunctionDecl {
    pub name: String,
    pub name_span: Span,
    pub parameters: Vec<Parameter>,
    pub return_type: Option<ScalarType>,
    pub body: Vec<Stmt>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum StmtKind {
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
    Function(Box<FunctionDecl>),
    Return(Option<Box<Expr>>),
    ImplicitReturn(Box<Expr>),

    Binding {
        annotation: Option<ScalarType>,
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
