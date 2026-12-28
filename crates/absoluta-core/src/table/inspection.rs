//! Pure, bounded observations. Not a Table, schema, or executable value.
use super::{MAX_NAME_BYTES, Separator, forbidden_control};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InspectionSpec {
    Auto,
    Csv(Separator),
    Sheet(Box<str>),
}

impl InspectionSpec {
    pub(crate) fn target(&self) -> super::TableTarget {
        match self {
            Self::Auto => super::TableTarget::InspectDefault,
            Self::Csv(_) => super::TableTarget::ReadWithSeparator,
            Self::Sheet(_) => super::TableTarget::ReadXlsx,
        }
    }
}

pub const PREVIEW_ROWS: usize = 10;
pub const PREVIEW_CELL_BYTES: usize = 80;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewKind {
    Raw,
    Text,
    Number,
    Bool,
    Null,
}

#[derive(Clone, PartialEq, Eq)]
pub struct PreviewCell {
    pub kind: PreviewKind,
    pub text: String,
    pub truncated: bool,
}

impl PreviewCell {
    pub(super) fn new(kind: PreviewKind, text: &str) -> Self {
        let mut end = text.len().min(PREVIEW_CELL_BYTES);
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        Self {
            kind,
            text: text[..end].to_owned(),
            truncated: end != text.len(),
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct PreviewColumn {
    pub name: String,
    pub observed: Vec<PreviewKind>,
}

/// Metadata is not an inferred schema. Only native scalar categories are
/// observed, over every record. CSV has raw fields with no inferred types.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct TablePreview {
    pub columns: Vec<PreviewColumn>,
    pub rows: Vec<Vec<PreviewCell>>,
    pub total_rows: usize,
}

impl fmt::Debug for TablePreview {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TablePreview")
            .field("columns", &self.columns.len())
            .field("sample_rows", &self.rows.len())
            .field("total_rows", &self.total_rows)
            .finish()
    }
}

impl TablePreview {
    pub(super) fn add_column(&mut self, name: String) {
        self.columns.push(PreviewColumn {
            name,
            observed: Vec::new(),
        });
    }

    pub(super) fn push_row(&mut self, row: Vec<PreviewCell>) {
        for (column, cell) in self.columns.iter_mut().zip(&row) {
            if !column.observed.contains(&cell.kind) {
                column.observed.push(cell.kind);
            }
        }
        if self.rows.len() < PREVIEW_ROWS {
            self.rows.push(row);
        }
        self.total_rows += 1;
    }
}

pub(super) fn valid_name(name: &str) -> bool {
    name.len() <= MAX_NAME_BYTES
        && !name.trim().is_empty()
        && !name.chars().any(|c| c.is_control() || forbidden_control(c))
}

#[derive(Clone, PartialEq, Eq)]
pub struct WorkbookPreview {
    pub sheets: Vec<String>,
    pub selected_sheet: Option<String>,
    pub table: Option<TablePreview>,
}

impl fmt::Debug for WorkbookPreview {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WorkbookPreview")
            .field("sheets", &self.sheets.len())
            .field("table", &self.table)
            .finish()
    }
}
