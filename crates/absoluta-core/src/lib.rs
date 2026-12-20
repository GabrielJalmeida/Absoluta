mod diag;
mod lexer;
mod source;
mod token;

pub use lexer::lex;
pub use token::{Token, TokenKind};

pub use diag::{Diagnostic, DiagnosticCode, Severity};

pub use source::{FileId, MAX_SOURCE_BYTES, Position, SourceError, SourceFile, Span};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
