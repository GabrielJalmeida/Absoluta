//! Bridge the validated pure XLSX codec into the one canonical Table.
//! No filesystem path, grant, interpreter or alternate table type is exposed.

use super::{Column, MAX_CELLS, MAX_ROWS, RowOrigin, Schema, Table};
use crate::{FiniteFloat, ScalarType};
use absoluta_xlsx::{Column as CodecColumn, Scalar, ScalarType as CodecType};
use std::fmt;

pub use absoluta_xlsx::{
    DecodeError as XlsxDecodeError, DecodeErrorKind as XlsxDecodeErrorKind,
    GuardError as XlsxGuardError,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XlsxError {
    Decode(XlsxDecodeError),
    /// Defensive check: a successful codec result must match the declared schema.
    CodecDisagreement,
}

impl XlsxError {
    pub(crate) fn is_limit(self) -> bool {
        use XlsxDecodeErrorKind as D;
        use XlsxGuardError as G;
        match self {
            Self::Decode(error) => matches!(
                error.kind,
                D::RowLimit
                    | D::ColumnLimit
                    | D::CellLimit
                    | D::FieldLimit
                    | D::TextBudget
                    | D::Guard(
                        G::InputLimit
                            | G::PartLimit
                            | G::ExpandedLimit
                            | G::PartCount
                            | G::SheetCount
                            | G::XmlDepth
                            | G::XmlEvents
                            | G::XmlAttributes
                    )
            ),
            Self::CodecDisagreement => false,
        }
    }
}

impl From<XlsxDecodeError> for XlsxError {
    fn from(error: XlsxDecodeError) -> Self {
        Self::Decode(error)
    }
}

impl fmt::Display for XlsxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Decode(error) => fmt::Display::fmt(error, f),
            Self::CodecDisagreement => f.write_str("CodecDisagreement"),
        }
    }
}

impl std::error::Error for XlsxError {}

/// Trusted only as a reservation ceiling: the actual decoder still verifies
/// every compressed part against the declared expansion and the fixed caps.
pub(crate) fn declared_expansion(bytes: &[u8]) -> Result<usize, XlsxError> {
    absoluta_xlsx::declared_expansion(bytes).map_err(|kind| {
        XlsxError::Decode(XlsxDecodeError {
            kind: XlsxDecodeErrorKind::Guard(kind),
            row: None,
            column: None,
        })
    })
}

fn codec_type(kind: ScalarType) -> CodecType {
    match kind {
        ScalarType::Text => CodecType::Text,
        ScalarType::Int => CodecType::Int,
        ScalarType::Float => CodecType::Float,
        ScalarType::Bool => CodecType::Bool,
    }
}

fn push_owned(column: &mut Column, value: Scalar) -> Result<(), XlsxError> {
    match (column, value) {
        (Column::Text(cells), Scalar::Text(value)) => cells.push(value),
        (Column::Int(cells), Scalar::Int(value)) => cells.push(value),
        (Column::Float(cells), Scalar::Float(value)) => {
            cells.push(FiniteFloat::new(value).ok_or(XlsxError::CodecDisagreement)?);
        }
        (Column::Bool(cells), Scalar::Bool(value)) => cells.push(value),
        _ => return Err(XlsxError::CodecDisagreement),
    }
    Ok(())
}

/// An explicit worksheet and prevalidated schema are required. Ownership of
/// decoded text moves to canonical column storage instead of serializing or
/// rereading the workbook. All sheets are validated by the original codec.
pub fn read_xlsx(input: &[u8], sheet: &str, schema: Schema) -> Result<Table, XlsxError> {
    let columns: Vec<CodecColumn> = schema
        .columns()
        .iter()
        .map(|column| CodecColumn {
            name: column.name.clone(),
            kind: codec_type(column.kind),
        })
        .collect();
    let decoded = absoluta_xlsx::read_table(input, sheet, &columns)?;
    let count = decoded.len();
    let width = columns.len();
    if decoded.columns() != columns.as_slice() || count > MAX_ROWS || count > MAX_CELLS / width {
        return Err(XlsxError::CodecDisagreement);
    }
    let mut table = Table::empty(schema, count);
    for (row, values) in decoded.into_rows() {
        if values.len() != width || row != table.len() + 2 {
            return Err(XlsxError::CodecDisagreement);
        }
        for (column, value) in table.columns.iter_mut().zip(values) {
            push_owned(column, value)?;
        }
        table.origins.push(RowOrigin::Worksheet { row });
    }
    if table.len() != count {
        return Err(XlsxError::CodecDisagreement);
    }
    Ok(table)
}

fn preview_kind(kind: absoluta_xlsx::PreviewKind) -> super::PreviewKind {
    match kind {
        absoluta_xlsx::PreviewKind::Text => super::PreviewKind::Text,
        absoluta_xlsx::PreviewKind::Number => super::PreviewKind::Number,
        absoluta_xlsx::PreviewKind::Bool => super::PreviewKind::Bool,
    }
}

/// Reuse the bounded decoder, never an alternate ZIP/XML parsing route.
pub fn inspect_xlsx(
    input: &[u8],
    sheet: Option<&str>,
) -> Result<super::WorkbookPreview, XlsxError> {
    let preview = absoluta_xlsx::inspect_workbook(input, sheet)?;
    let table = preview.table.map(|table| super::TablePreview {
        columns: table
            .columns
            .into_iter()
            .map(|column| super::PreviewColumn {
                name: column.name,
                observed: column.observed.into_iter().map(preview_kind).collect(),
            })
            .collect(),
        rows: table
            .rows
            .into_iter()
            .map(|row| {
                row.into_iter()
                    .map(|cell| super::PreviewCell {
                        kind: preview_kind(cell.kind),
                        text: cell.text,
                        truncated: cell.truncated,
                    })
                    .collect()
            })
            .collect(),
        total_rows: table.total_rows,
    });
    Ok(super::WorkbookPreview {
        sheets: preview.sheets,
        selected_sheet: preview.selected_sheet,
        table,
    })
}
