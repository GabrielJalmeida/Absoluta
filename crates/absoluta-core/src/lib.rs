mod diag;
mod lexer;
pub mod lower;
mod parser;
mod source;
mod syntax;
mod token;

pub use lower::{
    LoweredExpr, LoweredExprKind, LoweredProgram, LoweredStmt, LoweredStmtKind, lower_program,
};

pub use parser::{ParseReport, parse_expression, parse_program, parse_program_report};

pub use syntax::{BinaryOp, CallStyle, Expr, ExprKind, Program, Stmt, StmtKind, UnaryOp};

pub use lexer::lex;
pub use token::{Token, TokenKind};

pub use diag::{Diagnostic, DiagnosticCode, Severity};

pub use source::{FileId, MAX_SOURCE_BYTES, Position, SourceError, SourceFile, Span};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
