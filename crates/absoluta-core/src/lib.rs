mod diag;
mod file_sim;
mod float;
mod infer;
mod input;
mod lexer;
mod parser;
mod source;
mod syntax;
mod token;

pub mod ai;
pub mod backend_codec;
pub mod backend_compound;
pub mod backend_contract;
pub mod backend_control;
pub mod backend_domain;
pub mod backend_fake_output;
pub mod backend_invoke;
pub mod backend_model;
pub mod backend_project;
pub mod backend_usage;
pub mod checker;
pub mod dry_run;
pub mod effects;
pub mod file_budget;
pub mod file_journal;
#[cfg(feature = "experimental-files")]
pub mod file_port;
pub mod file_project;
pub mod file_reconcile;
pub mod file_run;
pub mod file_scope;
pub mod host;
pub mod intent;
pub mod interpreter;
pub mod lower;
pub mod model_schema;
pub mod resolve;
pub mod table;
pub mod table_runtime;
pub mod types;
pub mod value;

pub use checker::{
    CheckedAnalysis, CheckedExpr, CheckedExprKind, CheckedFunction, CheckedModelBinding,
    CheckedModelField, CheckedModelListBinding, CheckedModelValueBinding, CheckedProgram,
    CheckedStmt, CheckedStmtKind, CheckedTableEquality, analyze_program, check_program,
    check_program_for_ai_simulation, check_program_for_simulation, check_table_columns,
    check_table_equality,
};
#[cfg(feature = "experimental-files")]
pub use checker::{check_program_for_ai_execution, check_program_for_file_execution};
pub use diag::{Diagnostic, DiagnosticCode, Severity};
pub use dry_run::{
    AiDryRunConfig, AiReplayReport, DryRunReport, DryRunStatus, FileDryRunConfig, FileDryRunReport,
    FileFixture, FileFixtureEntry, dry_run_program, dry_run_program_with_ai,
    dry_run_program_with_files,
};
pub use effects::{Condition, EffectTarget, Requirement, analyze_effects};
pub use float::FiniteFloat;
pub use host::CapabilitySet;
pub use input::InputError;
pub use intent::{
    ArgumentTypes, BUILTINS, Builtin, BuiltinResult, BuiltinSpec, Effect, ParameterSpec,
    ask_effects,
};
pub use interpreter::{RuntimeHost, RuntimeLimits, run_program, run_program_with_capabilities};
pub use lexer::lex;
pub use lower::{
    LoweredExpr, LoweredExprKind, LoweredFunction, LoweredProgram, LoweredStmt, LoweredStmtKind,
    lower_program,
};
pub use parser::{ParseReport, parse_expression, parse_program, parse_program_report};
pub use resolve::{
    AssignmentKind, FunctionId, ResolvedClassify, ResolvedExpr, ResolvedExprKind, ResolvedFunction,
    ResolvedModelBinding, ResolvedModelField, ResolvedModelListBinding, ResolvedModelValueBinding,
    ResolvedParameter, ResolvedProgram, ResolvedStmt, ResolvedStmtKind, ResolvedTableEquality,
    ResolvedTableFilter, SlotId, resolve_program,
};
pub use source::{FileId, MAX_SOURCE_BYTES, Position, SourceError, SourceFile, Span};
pub use syntax::{
    BinaryOp, CallStyle, ColumnDecl, DocumentView, Expr, ExprKind, FunctionDecl, ModelBinding,
    ModelDecl, ModelFieldAccess, ModelFieldDecl, ModelListBinding, ModelValueBinding,
    NamedArgument, NominalWrapperAnnotation, NominalWrapperBinding, NominalWrapperInit, Parameter,
    Program, ScalarType, SignatureAnnotation, Stmt, StmtKind, TextPart, TypeAnnotation, UnaryOp,
    WrapperBinding, WrapperType,
};
pub use table::SchemaId;
pub use token::{Token, TokenKind};
pub use types::Type;
pub use value::{ListValue, Value};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
