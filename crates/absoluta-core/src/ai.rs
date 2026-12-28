//! Native AI contract and isolated fixture engine; no real provider or I/O.

use crate::diag::{Diagnostic, DiagnosticCode};
use crate::lower::{LoweredExpr, LoweredExprKind};
use crate::resolve::SlotId;
use crate::source::Span;
use crate::syntax::{NamedArgument, ScalarType};
use crate::table::{ColumnSpec, Schema, SchemaId, identifier};

pub mod profile;
pub mod protocol;
mod reply;
pub mod runtime;

/// Versioned metadata for the first native AI intent. It is deliberately
/// separate from pure and console builtins: its result depends on a schema.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClassifyIntent {
    pub name: &'static str,
    pub id: &'static str,
    pub effect: &'static str,
    pub required_options: &'static [&'static str],
    pub optional_option: &'static str,
    pub max_categories: usize,
    pub max_category_bytes: usize,
}

pub const CLASSIFY: ClassifyIntent = ClassifyIntent {
    name: "ai.classify",
    id: "classify@1",
    effect: "ai.invoke",
    required_options: &["column", "into", "as"],
    optional_option: "fallback",
    max_categories: 32,
    max_category_bytes: 64,
};

/// Policy-free, fully static options. No model controls any of them.
#[derive(Debug, PartialEq, Eq)]
pub struct ClassifyOptions {
    pub column: String,
    pub categories: Vec<String>,
    pub output: String,
    pub fallback: Option<String>,
}

/// Checked only: the complete classified-table contract for a call site.
/// No checked executable can be constructed with this expression in F5.1.
#[derive(Debug, PartialEq, Eq)]
pub struct CheckedClassify {
    pub table: SlotId,
    pub column: usize,
    pub output_schema: SchemaId,
    pub options: ClassifyOptions,
}

pub(crate) struct StaticOptions {
    pub options: ClassifyOptions,
    pub column_span: Span,
    pub output_span: Span,
}

fn error(code: DiagnosticCode, message: &str, span: Span) -> Diagnostic {
    Diagnostic::error(code, message, Some(span))
}

fn text_literal(value: LoweredExpr) -> Result<String, Diagnostic> {
    match value.kind {
        LoweredExprKind::Text(text) => Ok(text),
        _ => Err(error(
            DiagnosticCode::TypeMismatch,
            "ai.classify options require Text literals",
            value.span,
        )),
    }
}

fn category_valid(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= CLASSIFY.max_category_bytes
        && value.trim() == value
        && !value.chars().any(|c| {
            c.is_control()
                || matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
}

pub(crate) fn parse_options(
    options: Vec<NamedArgument<LoweredExpr>>,
    span: Span,
) -> Result<StaticOptions, Diagnostic> {
    if !(3..=4).contains(&options.len()) {
        return Err(error(
            DiagnosticCode::InvalidSignature,
            "ai.classify expects column:, into:, as:, and optional fallback:",
            span,
        ));
    }

    let mut column = None;
    let mut categories = None;
    let mut output = None;
    let mut fallback = None;
    for (index, argument) in options.into_iter().enumerate() {
        let expected = CLASSIFY
            .required_options
            .get(index)
            .copied()
            .unwrap_or(CLASSIFY.optional_option);
        if argument.name != expected {
            return Err(error(
                DiagnosticCode::InvalidSignature,
                "ai.classify options must be column:, into:, as:, then optional fallback:",
                argument.name_span,
            ));
        }
        let value_span = argument.value.span;
        match index {
            0 => column = Some((text_literal(argument.value)?, value_span)),
            1 => {
                let LoweredExprKind::List(items) = argument.value.kind else {
                    return Err(error(
                        DiagnosticCode::TypeMismatch,
                        "into: requires a literal list of Text categories",
                        value_span,
                    ));
                };
                if items.is_empty() || items.len() > CLASSIFY.max_categories {
                    return Err(error(
                        DiagnosticCode::TypeMismatch,
                        "into: category count is outside the allowed range",
                        value_span,
                    ));
                }
                let mut values = Vec::with_capacity(items.len());
                for item in items {
                    let item_span = item.span;
                    let value = text_literal(item)?;
                    if !category_valid(&value) {
                        return Err(error(
                            DiagnosticCode::TypeMismatch,
                            "invalid ai.classify category literal",
                            item_span,
                        ));
                    }
                    if values.contains(&value) {
                        return Err(error(
                            DiagnosticCode::NameConflict,
                            "duplicate ai.classify category",
                            item_span,
                        ));
                    }
                    values.push(value);
                }
                categories = Some(values);
            }
            2 => output = Some((text_literal(argument.value)?, value_span)),
            3 => fallback = Some((text_literal(argument.value)?, value_span)),
            _ => {
                return Err(error(
                    DiagnosticCode::InternalError,
                    "invalid AI option index",
                    span,
                ));
            }
        }
    }

    let (column, column_span) =
        column.ok_or_else(|| error(DiagnosticCode::InternalError, "missing AI column", span))?;
    let categories = categories
        .ok_or_else(|| error(DiagnosticCode::InternalError, "missing AI categories", span))?;
    let (output, output_span) =
        output.ok_or_else(|| error(DiagnosticCode::InternalError, "missing AI output", span))?;
    let fallback = match fallback {
        Some((value, fallback_span)) if !categories.contains(&value) => {
            return Err(error(
                DiagnosticCode::TypeMismatch,
                "fallback must be one of the declared categories",
                fallback_span,
            ));
        }
        Some((value, _)) => Some(value),
        None => None,
    };
    // Column names in the existing parser cannot be control keywords.
    if !output_valid(&output) {
        return Err(error(
            DiagnosticCode::TypeMismatch,
            "as: requires a valid column name",
            output_span,
        ));
    }

    Ok(StaticOptions {
        options: ClassifyOptions {
            column,
            categories,
            output,
            fallback,
        },
        column_span,
        output_span,
    })
}

fn output_valid(output: &str) -> bool {
    identifier(output)
        && !matches!(
            output,
            "true"
                | "false"
                | "if"
                | "else"
                | "for"
                | "in"
                | "and"
                | "or"
                | "not"
                | "fn"
                | "return"
                | "ask"
        )
}

fn options_valid(options: &ClassifyOptions) -> bool {
    (1..=CLASSIFY.max_categories).contains(&options.categories.len())
        && options
            .categories
            .iter()
            .enumerate()
            .all(|(i, c)| category_valid(c) && !options.categories[..i].contains(c))
        && output_valid(&options.output)
        && options
            .fallback
            .as_ref()
            .is_none_or(|v| options.categories.contains(v))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SchemaProblem {
    MissingColumn,
    ColumnType,
    OutputName,
    Collision,
    SchemaLimit,
}

fn derive_schema(
    input: &Schema,
    options: &ClassifyOptions,
) -> Result<(usize, Schema), SchemaProblem> {
    let column = input
        .columns()
        .iter()
        .position(|column| column.name == options.column)
        .ok_or(SchemaProblem::MissingColumn)?;
    if input.columns()[column].kind != ScalarType::Text {
        return Err(SchemaProblem::ColumnType);
    }
    let mut columns = input.columns().to_vec();
    for name in [
        options.output.clone(),
        format!("{}_status", options.output),
        format!("{}_reason", options.output),
    ] {
        if !identifier(&name) {
            return Err(SchemaProblem::OutputName);
        }
        if columns.iter().any(|column| column.name == name) {
            return Err(SchemaProblem::Collision);
        }
        columns.push(ColumnSpec {
            name,
            kind: ScalarType::Text,
        });
    }
    let schema = Schema::new(columns).map_err(|_| SchemaProblem::SchemaLimit)?;
    Ok((column, schema))
}

pub(crate) fn matches_checked_schema(
    input: &Schema,
    plan: &CheckedClassify,
    expected: &Schema,
) -> bool {
    derive_schema(input, &plan.options)
        .is_ok_and(|(column, schema)| column == plan.column && &schema == expected)
}

pub(crate) fn classified_schema(
    input: &Schema,
    options: &ClassifyOptions,
    column_span: Span,
    output_span: Span,
) -> Result<(usize, Schema), Diagnostic> {
    derive_schema(input, options).map_err(|problem| match problem {
        SchemaProblem::MissingColumn => error(
            DiagnosticCode::UndefinedName,
            "undefined ai.classify input column",
            column_span,
        ),
        SchemaProblem::ColumnType => error(
            DiagnosticCode::TypeMismatch,
            "ai.classify input column must be Text",
            column_span,
        ),
        SchemaProblem::OutputName => error(
            DiagnosticCode::TypeMismatch,
            "ai.classify generated column name exceeds the schema limits",
            output_span,
        ),
        SchemaProblem::Collision => error(
            DiagnosticCode::NameConflict,
            "ai.classify output column collides with the input schema",
            output_span,
        ),
        SchemaProblem::SchemaLimit => error(
            DiagnosticCode::TypeMismatch,
            "ai.classify result exceeds table schema limits",
            output_span,
        ),
    })
}
