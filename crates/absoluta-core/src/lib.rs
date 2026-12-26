mod diag;
mod float;
mod infer;
mod input;
mod lexer;
mod parser;
mod source;
mod syntax;
mod token;

pub mod checker;
pub mod effects;
pub mod file_scope;
pub mod host;
pub mod intent;
pub mod interpreter;
pub mod lower;
pub mod resolve;
pub mod types;
pub mod value;

pub use checker::{
    CheckedExpr, CheckedExprKind, CheckedFunction, CheckedProgram, CheckedStmt, CheckedStmtKind,
    check_program,
};
pub use diag::{Diagnostic, DiagnosticCode, Severity};
pub use effects::{Condition, EffectTarget, Requirement, analyze_effects};
pub use float::FiniteFloat;
pub use host::CapabilitySet;
pub use input::InputError;
pub use intent::{
    ArgumentTypes, BUILTINS, Builtin, BuiltinSpec, Effect, ParameterSpec, ask_effects,
};
pub use interpreter::{RuntimeHost, RuntimeLimits, run_program, run_program_with_capabilities};
pub use lexer::lex;
pub use lower::{
    LoweredExpr, LoweredExprKind, LoweredFunction, LoweredProgram, LoweredStmt, LoweredStmtKind,
    lower_program,
};
pub use parser::{ParseReport, parse_expression, parse_program, parse_program_report};
pub use resolve::{
    AssignmentKind, FunctionId, ResolvedExpr, ResolvedExprKind, ResolvedFunction,
    ResolvedParameter, ResolvedProgram, ResolvedStmt, ResolvedStmtKind, SlotId, resolve_program,
};
pub use source::{FileId, MAX_SOURCE_BYTES, Position, SourceError, SourceFile, Span};
pub use syntax::{
    BinaryOp, CallStyle, Expr, ExprKind, FunctionDecl, Parameter, Program, ScalarType, Stmt,
    StmtKind, TextPart, UnaryOp,
};
pub use token::{Token, TokenKind};
pub use types::Type;
pub use value::{ListValue, Value};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
