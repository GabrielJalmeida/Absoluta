mod diag;
mod lexer;
mod parser;
mod source;
mod syntax;
mod token;

pub mod checker;
pub mod intent;
pub mod interpreter;
pub mod lower;
pub mod resolve;
pub mod types;
pub mod value;

pub use checker::{
    CheckedExpr, CheckedExprKind, CheckedProgram, CheckedStmt, CheckedStmtKind, check_program,
};
pub use diag::{Diagnostic, DiagnosticCode, Severity};
pub use intent::Builtin;
pub use interpreter::{RuntimeHost, RuntimeLimits, run_program};
pub use lexer::lex;
pub use lower::{
    LoweredExpr, LoweredExprKind, LoweredProgram, LoweredStmt, LoweredStmtKind, lower_program,
};
pub use parser::{ParseReport, parse_expression, parse_program, parse_program_report};
pub use resolve::{
    AssignmentKind, ResolvedExpr, ResolvedExprKind, ResolvedProgram, ResolvedStmt,
    ResolvedStmtKind, SlotId, resolve_program,
};
pub use source::{FileId, MAX_SOURCE_BYTES, Position, SourceError, SourceFile, Span};
pub use syntax::{BinaryOp, CallStyle, Expr, ExprKind, Program, Stmt, StmtKind, UnaryOp};
pub use token::{Token, TokenKind};
pub use types::Type;
pub use value::Value;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
