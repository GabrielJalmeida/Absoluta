//! Strict typed XLSX subset. Intermediate owned table for this isolated PoC only.
//! No interpreter, files, or public language types are changed.
mod numbers;
mod resources;
mod walker;

use std::collections::BTreeSet;

use crate::{GuardError, LIMITS, scan_package, xml::xml_space};
use resources::Style;
use walker::{Attrs, Signal, attr_index, only_attrs, unsigned, walk};

pub const MAX_ROWS: usize = 10_000;
pub const MAX_COLUMNS: usize = 128;
pub const MAX_CELLS: usize = 131_072;
pub const MAX_FIELD_BYTES: usize = 64 * 1024;
// Cap copies made from repeated shared string references, independently of ZIP.
const MAX_TABLE_TEXT: usize = 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScalarType {
    Int,
    Float,
    Text,
    Bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Column {
    pub name: String,
    pub kind: ScalarType,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Scalar {
    Int(i64),
    Float(f64),
    Text(String),
    Bool(bool),
}

#[derive(Debug, PartialEq)]
pub struct DecodedTable {
    columns: Vec<Column>,
    rows: Vec<Vec<Scalar>>,
}

impl DecodedTable {
    pub fn columns(&self) -> &[Column] {
        &self.columns
    }
    pub fn len(&self) -> usize {
        self.rows.len()
    }
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
    pub fn cell(&self, row: usize, column: usize) -> Option<&Scalar> {
        self.rows.get(row)?.get(column)
    }
    /// Transfer ownership of validated data rows without recopying text.
    /// The dense worksheet contract proved all original rows start at A1
    /// and are contiguous, with row 1 reserved for the header.
    pub fn into_rows(self) -> impl ExactSizeIterator<Item = (usize, Vec<Scalar>)> {
        self.rows
            .into_iter()
            .enumerate()
            .map(|(index, row)| (index + 2, row))
    }

    /// Original one-based worksheet row, not a synthetic byte or line offset.
    pub fn sheet_row(&self, row: usize) -> Option<usize> {
        self.rows.get(row).map(|_| row + 2)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeErrorKind {
    Guard(GuardError),
    Schema,
    SheetNotFound,
    XmlProfile,
    Dimension,
    Coordinate,
    Header,
    MissingCell,
    InvalidWidth,
    InvalidCell,
    InvalidControl,
    UnsupportedCell,
    Style,
    SharedString,
    RowLimit,
    ColumnLimit,
    CellLimit,
    FieldLimit,
    TextBudget,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecodeError {
    pub kind: DecodeErrorKind,
    pub row: Option<usize>,
    pub column: Option<usize>,
}

impl DecodeError {
    fn plain(kind: DecodeErrorKind) -> Self {
        Self {
            kind,
            row: None,
            column: None,
        }
    }
    fn guard(kind: GuardError) -> Self {
        Self::plain(DecodeErrorKind::Guard(kind))
    }
    fn at(kind: DecodeErrorKind, row: usize, column: Option<usize>) -> Self {
        Self {
            kind,
            row: Some(row),
            column,
        }
    }
}

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self.kind)?;
        if let Some(row) = self.row {
            write!(f, " at row {row}")?;
        }
        if let Some(col) = self.column {
            write!(f, ", column {col}")?;
        }
        Ok(())
    }
}
impl std::error::Error for DecodeError {}
type E = DecodeError;
type K = DecodeErrorKind;

fn validate_schema(columns: &[Column]) -> Result<(), E> {
    if columns.is_empty() || columns.len() > MAX_COLUMNS {
        return Err(E::plain(K::Schema));
    }
    let mut names = BTreeSet::new();
    for col in columns {
        let mut chars = col.name.bytes();
        if col.name.len() > 128
            || !matches!(chars.next(), Some(b) if b.is_ascii_alphabetic() || b == b'_')
            || !chars.all(|b| b.is_ascii_alphanumeric() || b == b'_')
            || !names.insert(col.name.as_str())
        {
            return Err(E::plain(K::Schema));
        }
    }
    Ok(())
}

/// Read a named sheet using an explicit schema. All sheets pass the package
/// and supported structural/cell profile; only the selected sheet is materialized.
pub fn read_table(bytes: &[u8], sheet: &str, columns: &[Column]) -> Result<DecodedTable, E> {
    profile_step!(Schema, validate_schema(columns))?;
    let package = scan_package(bytes, LIMITS, true).map_err(E::guard)?;
    if !package.sheets.contains_key(sheet) {
        return Err(E::plain(K::SheetNotFound));
    }
    let mut events = 0;
    let (strings, expected_refs) = profile_step!(
        Resources,
        resources::shared_strings(
            package.parts.get("xl/sharedStrings.xml").map(Vec::as_slice),
            &mut events
        )
    )?;
    let styles = profile_step!(
        Resources,
        resources::styles(
            package.parts.get("xl/styles.xml").map(Vec::as_slice),
            &mut events
        )
    )?;
    let mut budgets = Budgets::default();
    let mut result = None;
    for (name, path) in &package.sheets {
        let schema = (name == sheet).then_some(columns);
        let data = package
            .parts
            .get(path)
            .ok_or_else(|| E::plain(K::XmlProfile))?;
        let rows = profile_step!(
            Worksheets,
            sheet_rows(data, schema, &strings, &styles, &mut budgets, &mut events)
        )?;
        if schema.is_some() {
            result = Some(DecodedTable {
                columns: columns.to_vec(),
                rows,
            });
        }
    }
    if expected_refs.is_some_and(|n| n != budgets.shared_refs) {
        return Err(E::plain(K::SharedString));
    }
    result.ok_or_else(|| E::plain(K::SheetNotFound))
}

/// Native cell categories, never inferred language types.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewKind {
    Text,
    Number,
    Bool,
}

pub struct PreviewCell {
    pub kind: PreviewKind,
    pub text: String,
    pub truncated: bool,
}

pub struct PreviewColumn {
    pub name: String,
    pub observed: Vec<PreviewKind>,
}

#[derive(Default)]
pub struct SheetPreview {
    pub columns: Vec<PreviewColumn>,
    pub rows: Vec<Vec<PreviewCell>>,
    pub total_rows: usize,
}

pub struct WorkbookPreview {
    pub sheets: Vec<String>,
    pub selected_sheet: Option<String>,
    pub table: Option<SheetPreview>,
}

impl std::fmt::Debug for WorkbookPreview {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WorkbookPreview")
            .field("sheets", &self.sheets.len())
            .field("rows", &self.table.as_ref().map(|t| t.total_rows))
            .finish()
    }
}

impl SheetPreview {
    fn observe(
        &mut self,
        row: usize,
        col: usize,
        value: ValueRef<'_>,
        budgets: &mut Budgets,
    ) -> Result<(), E> {
        if row == 1 {
            let ValueRef::Text(name) = value else {
                return Err(E::plain(K::Header));
            };
            if name.len() > 128
                || name.trim().is_empty()
                || name.chars().any(char::is_control)
                || self.columns.iter().any(|c| c.name == name)
            {
                return Err(E::plain(K::Header));
            }
            self.columns.push(PreviewColumn {
                name: name.to_owned(),
                observed: Vec::new(),
            });
            return Ok(());
        }
        let (kind, text) = match value {
            ValueRef::Text(text) => {
                // Preserve the existing selected-sheet logical text budget,
                // including repeated shared string references beyond the sample.
                if text.len() > MAX_TABLE_TEXT.saturating_sub(budgets.table_text) {
                    return Err(E::plain(K::TextBudget));
                }
                budgets.table_text += text.len();
                (PreviewKind::Text, text)
            }
            ValueRef::Number { raw, .. } => (PreviewKind::Number, raw),
            ValueRef::Bool(value) => (PreviewKind::Bool, if value { "true" } else { "false" }),
        };
        let column = self
            .columns
            .get_mut(col - 1)
            .ok_or_else(|| E::plain(K::Header))?;
        if !column.observed.contains(&kind) {
            column.observed.push(kind);
        }
        if row <= 11 {
            if col == 1 {
                self.rows.push(Vec::with_capacity(self.columns.len()));
            }
            let mut end = text.len().min(80);
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            self.rows
                .last_mut()
                .ok_or_else(|| E::plain(K::Coordinate))?
                .push(PreviewCell {
                    kind,
                    text: text[..end].to_owned(),
                    truncated: end != text.len(),
                });
        }
        Ok(())
    }
}

/// Discover worksheet names without selecting one implicitly. All sheets
/// pass the same guard and worksheet scanner as typed reading.
pub fn inspect_workbook(bytes: &[u8], sheet: Option<&str>) -> Result<WorkbookPreview, E> {
    let package = scan_package(bytes, LIMITS, true).map_err(E::guard)?;
    if sheet.is_some_and(|name| !package.sheets.contains_key(name)) {
        return Err(E::plain(K::SheetNotFound));
    }
    let mut events = 0;
    let (strings, expected_refs) = profile_step!(
        Resources,
        resources::shared_strings(
            package.parts.get("xl/sharedStrings.xml").map(Vec::as_slice),
            &mut events
        )
    )?;
    let styles = profile_step!(
        Resources,
        resources::styles(
            package.parts.get("xl/styles.xml").map(Vec::as_slice),
            &mut events
        )
    )?;
    let mut budgets = Budgets::default();
    let mut table = None;
    for (name, path) in &package.sheets {
        checked_text(name)?;
        if name.len() > 128 || name.trim().is_empty() || name.chars().any(char::is_control) {
            return Err(E::plain(K::Header));
        }
        let data = package
            .parts
            .get(path)
            .ok_or_else(|| E::plain(K::XmlProfile))?;
        let mut preview = SheetPreview::default();
        let selected = sheet == Some(name.as_str());
        let _ = profile_step!(
            Worksheets,
            scan_sheet(
                data,
                None,
                &strings,
                &styles,
                &mut budgets,
                &mut events,
                selected.then_some(&mut preview)
            )
        )?;
        if selected {
            table = Some(preview);
        }
    }
    if expected_refs.is_some_and(|n| n != budgets.shared_refs) {
        return Err(E::plain(K::SharedString));
    }
    Ok(WorkbookPreview {
        sheets: package.sheets.keys().cloned().collect(),
        selected_sheet: sheet.map(str::to_owned),
        table,
    })
}

#[derive(Default)]
struct Budgets {
    cells: usize,
    shared_refs: usize,
    table_text: usize,
}

fn checked_text(text: &str) -> Result<(), E> {
    if text.len() > MAX_FIELD_BYTES {
        return Err(E::plain(K::FieldLimit));
    }
    if text.chars().any(|c| {
        (c.is_control() && !matches!(c, '\t' | '\r' | '\n'))
            || matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    }) {
        return Err(E::plain(K::InvalidControl));
    }
    // SpreadsheetML also has special _xHHHH_ escapes. Until that encoding
    // is specified and implemented, do not misinterpret even escaped literals.
    if text.contains('_')
        && text.as_bytes().windows(7).any(|w| {
            w[0] == b'_'
                && matches!(w[1], b'x' | b'X')
                && w[2..6].iter().all(u8::is_ascii_hexdigit)
                && w[6] == b'_'
        })
    {
        return Err(E::plain(K::UnsupportedCell));
    }
    Ok(())
}

fn coordinate(value: &str) -> Result<(usize, usize), E> {
    if value.len() > 16 {
        return Err(E::plain(K::Coordinate));
    }
    let split = value.bytes().take_while(u8::is_ascii_uppercase).count();
    let (letters, digits) = value.split_at(split);
    if letters.is_empty() || letters.len() > 3 {
        return Err(E::plain(K::Coordinate));
    }
    let row = unsigned(digits)
        .filter(|r| *r != 0)
        .ok_or_else(|| E::plain(K::Coordinate))?;
    let col = letters
        .bytes()
        .fold(0_usize, |n, b| n * 26 + usize::from(b - b'A' + 1));
    if row > MAX_ROWS + 1 {
        return Err(E::plain(K::RowLimit));
    }
    if col > MAX_COLUMNS {
        return Err(E::plain(K::ColumnLimit));
    }
    Ok((row, col))
}

fn dimension(value: &str) -> Result<(usize, usize), E> {
    let (start, end) = value.split_once(':').unwrap_or((value, value));
    if coordinate(start)? != (1, 1) {
        return Err(E::plain(K::Dimension));
    }
    coordinate(end)
}

#[derive(Clone, Copy)]
enum CellType {
    TextInline,
    TextShared,
    Number,
    Bool,
}

struct PendingCell {
    kind: CellType,
    style: usize,
    raw: Option<String>,
    inline: bool,
}

enum ValueRef<'a> {
    Text(&'a str),
    Number { raw: &'a str, parsed: f64 },
    Bool(bool),
}

impl PendingCell {
    fn new(attrs: &Attrs<'_>, styles: &[Style]) -> Result<Self, E> {
        if !only_attrs(attrs, &["r", "t", "s"]) {
            return Err(E::plain(K::UnsupportedCell));
        }
        let kind = match attrs.get("t") {
            Some("inlineStr") => CellType::TextInline,
            Some("s") => CellType::TextShared,
            Some("n") | None => CellType::Number,
            Some("b") => CellType::Bool,
            _ => return Err(E::plain(K::UnsupportedCell)),
        };
        let style = match attrs.get("s") {
            Some(raw) => unsigned(raw).ok_or_else(|| E::plain(K::Style))?,
            None => 0,
        };
        if style >= styles.len() {
            return Err(E::plain(K::Style));
        }
        Ok(Self {
            kind,
            style,
            raw: None,
            inline: false,
        })
    }

    fn value<'a>(
        &'a self,
        strings: &'a [String],
        styles: &[Style],
        budgets: &mut Budgets,
    ) -> Result<ValueRef<'a>, E> {
        let raw = self
            .raw
            .as_deref()
            .ok_or_else(|| E::plain(K::MissingCell))?;
        match self.kind {
            CellType::TextInline => {
                if !self.inline {
                    return Err(E::plain(K::MissingCell));
                }
                checked_text(raw)?;
                Ok(ValueRef::Text(raw))
            }
            CellType::TextShared => {
                let idx = unsigned(raw).ok_or_else(|| E::plain(K::SharedString))?;
                let value = strings.get(idx).ok_or_else(|| E::plain(K::SharedString))?;
                budgets.shared_refs += 1;
                Ok(ValueRef::Text(value))
            }
            CellType::Number => {
                if !styles[self.style].numeric_general {
                    return Err(E::plain(K::Style));
                }
                // Validate lexical grammar and range independently of the selected schema.
                // Exactly representable XLSX Ints (15 digits) always satisfy this check.
                let parsed = numbers::floating(raw).ok_or_else(|| E::plain(K::InvalidCell))?;
                Ok(ValueRef::Number { raw, parsed })
            }
            CellType::Bool => match raw {
                "0" => Ok(ValueRef::Bool(false)),
                "1" => Ok(ValueRef::Bool(true)),
                _ => Err(E::plain(K::InvalidCell)),
            },
        }
    }
}

fn materialize(value: ValueRef<'_>, kind: ScalarType, budgets: &mut Budgets) -> Result<Scalar, E> {
    match (kind, value) {
        (ScalarType::Text, ValueRef::Text(text)) => {
            if text.len() > MAX_TABLE_TEXT.saturating_sub(budgets.table_text) {
                return Err(E::plain(K::TextBudget));
            }
            budgets.table_text += text.len();
            Ok(Scalar::Text(text.to_owned()))
        }
        (ScalarType::Int, ValueRef::Number { raw, .. }) => numbers::integer(raw)
            .map(Scalar::Int)
            .ok_or_else(|| E::plain(K::InvalidCell)),
        (ScalarType::Float, ValueRef::Number { parsed, .. }) => Ok(Scalar::Float(parsed)),
        (ScalarType::Bool, ValueRef::Bool(value)) => Ok(Scalar::Bool(value)),
        _ => Err(E::plain(K::InvalidCell)),
    }
}

// Classify an exact worksheet path once on entry. Children of any unexpected
// path remain Other, and only the existing layout sections inherit Layout.
// Text and exit events reuse the classification of the open element.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SheetPath {
    Root,
    Dimension,
    Data,
    Row,
    Cell,
    Inline,
    InlineText,
    Value,
    Layout,
    Other,
}
impl SheetPath {
    fn child(parent: Option<Self>, name: &str) -> Self {
        match (parent, name) {
            (None, "worksheet") => Self::Root,
            (Some(Self::Root), "dimension") => Self::Dimension,
            (Some(Self::Root), "sheetData") => Self::Data,
            (Some(Self::Data), "row") => Self::Row,
            (Some(Self::Row), "c") => Self::Cell,
            (Some(Self::Cell), "is") => Self::Inline,
            (Some(Self::Inline), "t") => Self::InlineText,
            (Some(Self::Cell), "v") => Self::Value,
            (
                Some(Self::Root),
                "sheetPr" | "sheetViews" | "sheetFormatPr" | "pageMargins" | "pageSetup"
                | "printOptions",
            )
            | (Some(Self::Layout), _) => Self::Layout,
            _ => Self::Other,
        }
    }
}

struct SheetScan<'a> {
    preview: Option<&'a mut SheetPreview>,
    schema: Option<&'a [Column]>,
    strings: &'a [String],
    styles: &'a [Style],
    budgets: &'a mut Budgets,
    dim: Option<(usize, usize)>,
    data_seen: bool,
    sections: BTreeSet<String>,
    row: usize,
    col: usize,
    header_width: Option<usize>,
    current: Option<PendingCell>,
    // Reused only after a cell has finished; an absent raw value is still distinct
    // from an explicitly empty one. Never reserve from untrusted XML counts.
    cell_buffer: String,
    values: Vec<Scalar>,
    rows: Vec<Vec<Scalar>>,
}

impl SheetScan<'_> {
    fn err(&self, kind: K) -> E {
        if self.row == 0 {
            E::plain(kind)
        } else {
            E::at(kind, self.row, (self.col != 0).then_some(self.col))
        }
    }

    fn enter(&mut self, p: &[String], path: SheetPath, attrs: &Attrs) -> Result<(), E> {
        if p.len() == 1 {
            return Ok(());
        }
        if p.len() == 2 && !self.sections.insert(p[1].clone()) {
            return Err(self.err(K::XmlProfile));
        }
        if path == SheetPath::Dimension {
            if self.data_seen || !only_attrs(attrs, &["ref"]) {
                return Err(self.err(K::Dimension));
            }
            self.dim = Some(dimension(
                attrs.get("ref").ok_or_else(|| self.err(K::Dimension))?,
            )?);
        } else if path == SheetPath::Data {
            if self.dim.is_none() || !attrs.is_empty() {
                return Err(self.err(K::Dimension));
            }
            self.data_seen = true;
        } else if path == SheetPath::Row {
            if attrs.contains_key("s")
                || attrs
                    .get("customFormat")
                    .is_some_and(|s| !matches!(s, "0" | "false"))
            {
                return Err(self.err(K::Style));
            }
            let row = attr_index(attrs, "r").ok_or_else(|| self.err(K::Coordinate))?;
            if row > MAX_ROWS + 1 {
                return Err(E::at(K::RowLimit, row, None));
            }
            if row != self.row + 1 {
                return Err(E::at(K::Coordinate, row, None));
            }
            self.row = row;
            self.col = 0;
            self.values.clear();
        } else if path == SheetPath::Cell {
            let (r, c) = coordinate(attrs.get("r").ok_or_else(|| self.err(K::Coordinate))?)?;
            if r != self.row || c != self.col + 1 {
                return Err(E::at(K::Coordinate, r, Some(c)));
            }
            if self.schema.is_some_and(|schema| c > schema.len())
                || self.header_width.is_some_and(|w| c > w)
            {
                return Err(E::at(
                    if r == 1 { K::Header } else { K::InvalidWidth },
                    r,
                    Some(c),
                ));
            }
            if self.budgets.cells >= MAX_CELLS {
                return Err(E::at(K::CellLimit, r, Some(c)));
            }
            self.budgets.cells += 1;
            self.col = c;
            self.current =
                Some(PendingCell::new(attrs, self.styles).map_err(|e| self.err(e.kind))?);
        } else if path == SheetPath::Inline {
            let cell = self
                .current
                .as_mut()
                .ok_or_else(|| E::plain(K::InvalidCell))?;
            if !matches!(cell.kind, CellType::TextInline) || cell.inline || !attrs.is_empty() {
                return Err(self.err(K::UnsupportedCell));
            }
            cell.inline = true;
        } else if matches!(path, SheetPath::InlineText | SheetPath::Value) {
            let inline = path == SheetPath::InlineText;
            let cell = self
                .current
                .as_mut()
                .ok_or_else(|| E::plain(K::InvalidCell))?;
            if cell.raw.is_some()
                || inline != matches!(cell.kind, CellType::TextInline)
                || (inline && !only_attrs(attrs, &["xml:space"]))
                || (!inline && !attrs.is_empty())
            {
                return Err(self.err(K::UnsupportedCell));
            }
            cell.raw = Some(std::mem::take(&mut self.cell_buffer));
        } else if path == SheetPath::Layout {
            // These are layout-only in this subset. No structural tokens or
            // style defaults are accepted inside an ignored section.
            if p[1] == "sheetFormatPr" && attrs.keys().any(|k| k == "s" || k == "style") {
                return Err(self.err(K::Style));
            }
            if p.len() > 2
                && matches!(
                    p.last().map(String::as_str),
                    Some(
                        "row"
                            | "c"
                            | "v"
                            | "is"
                            | "t"
                            | "sheetData"
                            | "dimension"
                            | "mergeCells"
                            | "col"
                            | "cols"
                    )
                )
            {
                return Err(self.err(K::UnsupportedCell));
            }
        } else {
            return Err(self.err(K::UnsupportedCell));
        }
        Ok(())
    }

    fn text(&mut self, path: SheetPath, text: &str) -> Result<(), E> {
        if matches!(path, SheetPath::InlineText | SheetPath::Value) {
            let buffer = self
                .current
                .as_mut()
                .and_then(|cell| cell.raw.as_mut())
                .ok_or_else(|| E::plain(K::InvalidCell))?;
            if text.len() > MAX_FIELD_BYTES.saturating_sub(buffer.len()) {
                return Err(self.err(K::FieldLimit));
            }
            buffer.push_str(text);
        } else if !xml_space(text) {
            return Err(self.err(K::XmlProfile));
        }
        Ok(())
    }

    fn exit(&mut self, path: SheetPath) -> Result<(), E> {
        if path == SheetPath::Cell {
            let cell = self
                .current
                .take()
                .ok_or_else(|| self.err(K::InvalidCell))?;
            let value = cell
                .value(self.strings, self.styles, self.budgets)
                .map_err(|e| E::at(e.kind, self.row, Some(self.col)))?;
            if let Some(schema) = self.schema {
                let column = schema
                    .get(self.col - 1)
                    .ok_or_else(|| self.err(K::Header))?;
                if self.row == 1 {
                    if !matches!(value, ValueRef::Text(s) if s == column.name.as_str()) {
                        return Err(self.err(K::Header));
                    }
                } else {
                    let value = materialize(value, column.kind, self.budgets)
                        .map_err(|e| E::at(e.kind, self.row, Some(self.col)))?;
                    self.values.push(value);
                }
            } else if let Some(preview) = self.preview.as_mut() {
                preview
                    .observe(self.row, self.col, value, self.budgets)
                    .map_err(|e| E::at(e.kind, self.row, Some(self.col)))?;
            }
            if let Some(mut raw) = cell.raw {
                raw.clear();
                self.cell_buffer = raw;
            }
        } else if path == SheetPath::Row {
            if self.col == 0
                || self.schema.is_some_and(|schema| self.col != schema.len())
                || self.header_width.is_some_and(|w| w != self.col)
            {
                return Err(E::at(K::MissingCell, self.row, Some(self.col + 1)));
            }
            if self.row == 1 {
                self.header_width = Some(self.col);
            } else if self.schema.is_some() {
                self.rows.push(std::mem::take(&mut self.values));
            } else if let Some(preview) = self.preview.as_mut() {
                preview.total_rows += 1;
            }
        }
        Ok(())
    }
}

fn sheet_rows(
    data: &[u8],
    schema: Option<&[Column]>,
    strings: &[String],
    styles: &[Style],
    budgets: &mut Budgets,
    events: &mut usize,
) -> Result<Vec<Vec<Scalar>>, E> {
    scan_sheet(data, schema, strings, styles, budgets, events, None)
}

fn scan_sheet(
    data: &[u8],
    schema: Option<&[Column]>,
    strings: &[String],
    styles: &[Style],
    budgets: &mut Budgets,
    events: &mut usize,
    preview: Option<&mut SheetPreview>,
) -> Result<Vec<Vec<Scalar>>, E> {
    let mut scan = SheetScan {
        preview,
        schema,
        strings,
        styles,
        budgets,
        dim: None,
        data_seen: false,
        sections: BTreeSet::new(),
        row: 0,
        col: 0,
        header_width: None,
        current: None,
        cell_buffer: String::new(),
        values: Vec::new(),
        rows: Vec::new(),
    };
    // The walker enforces MAX_DEPTH and passes the complete live XML path.
    // Entries overwrite their own slot, so no stale sibling state is visible.
    let mut kinds = [SheetPath::Other; crate::MAX_DEPTH];
    walk(data, "worksheet", events, |p, signal| {
        let index = p.len().checked_sub(1);
        match signal {
            Signal::Enter(attrs) => {
                let index = index.ok_or_else(|| E::plain(K::XmlProfile))?;
                let parent = index.checked_sub(1).map(|i| kinds[i]);
                let path = SheetPath::child(parent, &p[index]);
                kinds[index] = path;
                scan.enter(p, path, attrs)
            }
            Signal::Text(text) => scan.text(index.map_or(SheetPath::Other, |i| kinds[i]), text),
            Signal::Exit => scan.exit(index.map_or(SheetPath::Other, |i| kinds[i])),
        }
    })?;
    if !scan.data_seen || scan.dim != scan.header_width.map(|width| (scan.row, width)) {
        return Err(E::plain(K::Dimension));
    }
    Ok(scan.rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worksheet_path_transitions_match_exact_previous_path_checks() {
        use SheetPath::*;
        fn previous(path: &[&str]) -> SheetPath {
            match path {
                ["worksheet"] => Root,
                ["worksheet", "dimension"] => Dimension,
                ["worksheet", "sheetData"] => Data,
                ["worksheet", "sheetData", "row"] => Row,
                ["worksheet", "sheetData", "row", "c"] => Cell,
                ["worksheet", "sheetData", "row", "c", "is"] => Inline,
                ["worksheet", "sheetData", "row", "c", "is", "t"] => InlineText,
                ["worksheet", "sheetData", "row", "c", "v"] => Value,
                [
                    "worksheet",
                    "sheetPr" | "sheetViews" | "sheetFormatPr" | "pageMargins" | "pageSetup"
                    | "printOptions",
                    ..,
                ] => Layout,
                _ => Other,
            }
        }
        fn check(path: &[&str]) {
            let mut state = None;
            for (index, name) in path.iter().enumerate() {
                let next = SheetPath::child(state, name);
                assert_eq!(
                    next,
                    previous(&path[..=index]),
                    "path {:?}",
                    &path[..=index]
                );
                state = Some(next);
            }
        }
        let paths: &[&[&str]] = &[
            &["worksheet", "dimension"],
            &["worksheet", "sheetData", "row", "c", "is", "t"],
            &["worksheet", "sheetData", "row", "c", "v"],
            &["worksheet", "sheetPr", "row", "c", "v"],
            &["worksheet", "sheetViews", "x", "y"],
            &["worksheet", "sheetFormatPr"],
            &["worksheet", "pageMargins", "x"],
            &["worksheet", "pageSetup", "x"],
            &["worksheet", "printOptions"],
        ];
        let names = [
            "worksheet",
            "dimension",
            "sheetData",
            "row",
            "c",
            "is",
            "t",
            "v",
            "sheetPr",
            "sheetViews",
            "sheetFormatPr",
            "pageMargins",
            "pageSetup",
            "printOptions",
            "f",
            "col",
            "unknown",
            "ROW",
        ];
        for &path in paths {
            check(path);
            for index in 0..path.len() {
                for name in names {
                    let mut changed = path.to_vec();
                    changed[index] = name;
                    check(&changed);
                }
            }
            let mut extension = path.to_vec();
            for name in names {
                extension.push(name);
                check(&extension);
                extension.pop();
            }
        }
    }

    const BUFFER_SHEET: &str = r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><dimension ref="A1:C3"/><sheetData>
<row r="1"><c r="A1" t="inlineStr"><is><t>name</t></is></c><c r="B1" t="inlineStr"><is><t>number</t></is></c><c r="C1" t="inlineStr"><is><t>active</t></is></c></row>
<row r="2"><c r="A2" t="inlineStr"><is><t>old&amp;value</t></is></c><c r="B2"><v>-0.0</v></c><c r="C2" t="b"><v>1</v></c></row>
<row r="3"><c r="A3" t="inlineStr"><is><t/></is></c><c r="B3"><v>5e-324</v></c><c r="C3" t="b"><v>0</v></c></row>
</sheetData></worksheet>"#;

    fn buffer_schema() -> [Column; 3] {
        [
            Column {
                name: "name".into(),
                kind: ScalarType::Text,
            },
            Column {
                name: "number".into(),
                kind: ScalarType::Float,
            },
            Column {
                name: "active".into(),
                kind: ScalarType::Bool,
            },
        ]
    }

    #[test]
    fn reused_cell_buffer_preserves_empty_split_text_and_numeric_bits() {
        let styles = [Style {
            numeric_general: true,
        }];
        let columns = buffer_schema();
        let mut budgets = Budgets::default();
        let mut events = 0;
        let rows = sheet_rows(
            BUFFER_SHEET.as_bytes(),
            Some(&columns),
            &[],
            &styles,
            &mut budgets,
            &mut events,
        )
        .unwrap();
        assert_eq!(
            rows,
            vec![
                vec![
                    Scalar::Text("old&value".into()),
                    Scalar::Float(0.0),
                    Scalar::Bool(true)
                ],
                vec![
                    Scalar::Text(String::new()),
                    Scalar::Float(f64::from_bits(1)),
                    Scalar::Bool(false)
                ],
            ]
        );
        let Scalar::Float(value) = &rows[0][1] else {
            panic!("expected float");
        };
        assert_eq!(value.to_bits(), 0);
        assert_eq!(budgets.cells, 9);
        assert_eq!(budgets.table_text, "old&value".len());

        let mut preview = SheetPreview::default();
        let mut preview_budgets = Budgets::default();
        let mut preview_events = 0;
        scan_sheet(
            BUFFER_SHEET.as_bytes(),
            None,
            &[],
            &styles,
            &mut preview_budgets,
            &mut preview_events,
            Some(&mut preview),
        )
        .unwrap();
        assert_eq!(preview.total_rows, 2);
        assert_eq!(preview.rows[0][0].text, "old&value");
        assert_eq!(preview.rows[1][0].text, "");
        assert_eq!(preview.rows[0][1].text, "-0.0");
        assert_eq!(preview.rows[1][1].text, "5e-324");
        assert_eq!(preview.rows[1][2].text, "false");
        assert_eq!(preview_budgets.table_text, budgets.table_text);
        assert_eq!(preview_budgets.cells, budgets.cells);
        assert_eq!(preview_events, events);
    }

    #[test]
    fn reused_buffer_does_not_hide_missing_or_invalid_cells() {
        let styles = [Style {
            numeric_general: true,
        }];
        let columns = buffer_schema();
        for (data, kind, col) in [
            (
                BUFFER_SHEET.replace("<is><t/></is>", "<is/>"),
                K::MissingCell,
                1,
            ),
            (BUFFER_SHEET.replace("5e-324", "1e-999"), K::InvalidCell, 2),
            (BUFFER_SHEET.replace("<v>0</v>", "<v/>"), K::InvalidCell, 3),
        ] {
            // All sheets, selected or not, must validate each cell.
            for schema in [Some(columns.as_slice()), None] {
                let mut budgets = Budgets::default();
                let mut events = 0;
                let error = sheet_rows(
                    data.as_bytes(),
                    schema,
                    &[],
                    &styles,
                    &mut budgets,
                    &mut events,
                )
                .unwrap_err();
                assert_eq!(error, E::at(kind, 3, Some(col)));
            }
        }
    }

    #[test]
    fn coordinate_limits_are_exact() {
        assert_eq!(coordinate("DX10001").unwrap(), (10001, 128));
        assert_eq!(coordinate("DY10001").unwrap_err().kind, K::ColumnLimit);
        assert_eq!(coordinate("A10002").unwrap_err().kind, K::RowLimit);
        for raw in ["A0", "A01", "a1", "A", "1", "$A$1", "Ａ1", "A-1"] {
            assert_eq!(coordinate(raw).unwrap_err().kind, K::Coordinate);
        }
    }

    #[test]
    fn counts_physical_cells_before_allocating_more() {
        let mut budgets = Budgets {
            cells: MAX_CELLS - 1,
            ..Budgets::default()
        };
        let mut events = 0;
        let data = br#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><dimension ref="A1:A2"/><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>v</t></is></c></row><row r="2"><c r="A2"><v>1</v></c></row></sheetData></worksheet>"#;
        let styles = [Style {
            numeric_general: true,
        }];
        let columns = [Column {
            name: "v".into(),
            kind: ScalarType::Int,
        }];
        assert_eq!(
            sheet_rows(
                data,
                Some(&columns),
                &[],
                &styles,
                &mut budgets,
                &mut events
            )
            .unwrap_err()
            .kind,
            K::CellLimit
        );
        assert_eq!(budgets.cells, MAX_CELLS);
    }
}
