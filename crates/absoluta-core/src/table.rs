//! Bounded pure tabular data layer; not yet reachable from scripts.
//! No file, network, console, interpreter, or authority-changing operation.

use crate::{FiniteFloat, ScalarType};
use std::collections::BTreeSet;
use std::fmt;
use std::io::{self, Write};

mod json;
pub use json::{ErrorKind as JsonErrorKind, JsonError, read_json, save_json, save_json_bounded};

pub const MAX_INPUT_BYTES: usize = 1024 * 1024;
pub const MAX_OUTPUT_BYTES: usize = 1024 * 1024;
pub const MAX_ROWS: usize = 10_000;
pub const MAX_COLUMNS: usize = 128;
pub const MAX_FIELD_BYTES: usize = 64 * 1024;
pub const MAX_CELLS: usize = 131_072;
pub const MAX_NAME_BYTES: usize = 128;
/// Bound structural schema interning per source program.
pub const MAX_SCHEMAS: usize = 512;

/// The index of an ordered structural schema in one analysis. IDs are not
/// portable across programs and are never paths, grants or runtime values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchemaId(u16);

impl SchemaId {
    // The registry is bounded to MAX_SCHEMAS (512). Keep IDs compact so
    // adding a schema-bearing variant does not inflate every scalar Type.
    pub(crate) fn from_index(index: usize) -> Option<Self> {
        u16::try_from(index).ok().map(Self)
    }

    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}

/// One-based logical record (CSV header is record 1; JSON starts at the
/// first object), one-based physical line at record start, zero-based
/// byte offset in the original input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Origin {
    pub record: usize,
    pub line: usize,
    pub byte: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    InputLimit,
    OutputLimit,
    RowLimit,
    ColumnLimit,
    CellLimit,
    FieldLimit,
    InvalidUtf8,
    InvalidSeparator,
    InvalidSchema,
    DuplicateColumn,
    MissingHeader,
    HeaderMismatch,
    InvalidWidth,
    EmptyRecord,
    MalformedQuote,
    InvalidNewline,
    InvalidControl,
    InvalidCell,
    FormulaRisk,
    UnknownColumn,
    IncompatibleType,
    CodecDisagreement,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DataError {
    pub kind: ErrorKind,
    pub origin: Option<Origin>,
    /// One-based field index, if known.
    pub column: Option<usize>,
}

impl DataError {
    fn new(kind: ErrorKind) -> Self {
        Self {
            kind,
            origin: None,
            column: None,
        }
    }

    fn at(kind: ErrorKind, origin: Origin, column: usize) -> Self {
        Self {
            kind,
            origin: Some(origin),
            column: Some(column),
        }
    }
}

impl fmt::Display for DataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.kind)?;
        if let Some(o) = self.origin {
            write!(
                f,
                " at record {}, line {}, byte {}",
                o.record, o.line, o.byte
            )?;
        }
        if let Some(column) = self.column {
            write!(f, ", column {column}")?;
        }
        Ok(())
    }
}

impl std::error::Error for DataError {}

/// Distinguish the table option at each file effect site. The path proof
/// must not cache a scalar read or a default-format read as a stricter site.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum TableTarget {
    Untyped,
    ReadDefault,
    ReadWithSeparator,
    Write,
}

/// Dispatch strictly by the approved, case-sensitive extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TableFormat {
    Csv,
    Json,
}

impl TableFormat {
    pub(crate) fn from_path(path: &str) -> Option<Self> {
        if path.ends_with(".csv") {
            Some(Self::Csv)
        } else if path.ends_with(".json") {
            Some(Self::Json)
        } else {
            None
        }
    }
}

impl TableTarget {
    /// Both approved codecs are available to simulation and the explicitly
    /// authorized experimental port; scalar Text I/O retains its contract.
    pub(crate) fn accepts(self, path: &str) -> bool {
        match self {
            Self::Untyped => true,
            Self::ReadDefault | Self::Write => TableFormat::from_path(path).is_some(),
            Self::ReadWithSeparator => TableFormat::from_path(path) == Some(TableFormat::Csv),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Separator(u8);

impl Default for Separator {
    fn default() -> Self {
        Self(b',')
    }
}

impl Separator {
    pub fn new(text: &str) -> Result<Self, DataError> {
        let [byte] = text.as_bytes() else {
            return Err(DataError::new(ErrorKind::InvalidSeparator));
        };
        // CSV library delimiters are single bytes. Whitespace other than tab,
        // quotes, alphanumeric characters and non-ASCII are not accepted.
        if *byte == b'\t' || (byte.is_ascii_punctuation() && *byte != b'"') {
            Ok(Self(*byte))
        } else {
            Err(DataError::new(ErrorKind::InvalidSeparator))
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnSpec {
    pub name: String,
    pub kind: ScalarType,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schema {
    columns: Vec<ColumnSpec>,
}

pub(crate) fn identifier(name: &str) -> bool {
    let mut bytes = name.bytes();
    matches!(bytes.next(), Some(b) if b.is_ascii_alphabetic() || b == b'_')
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && name.len() <= MAX_NAME_BYTES
}

impl Schema {
    pub fn new(columns: Vec<ColumnSpec>) -> Result<Self, DataError> {
        if columns.is_empty() {
            return Err(DataError::new(ErrorKind::InvalidSchema));
        }
        if columns.len() > MAX_COLUMNS {
            return Err(DataError::new(ErrorKind::ColumnLimit));
        }
        let mut seen = BTreeSet::new();
        for column in &columns {
            if !identifier(&column.name) {
                return Err(DataError::new(ErrorKind::InvalidSchema));
            }
            if !seen.insert(column.name.as_str()) {
                return Err(DataError::new(ErrorKind::DuplicateColumn));
            }
        }
        Ok(Self { columns })
    }

    pub fn columns(&self) -> &[ColumnSpec] {
        &self.columns
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cell<'a> {
    Text(&'a str),
    Int(i64),
    Float(FiniteFloat),
    Bool(bool),
}

impl Cell<'_> {
    fn kind(self) -> ScalarType {
        match self {
            Self::Text(_) => ScalarType::Text,
            Self::Int(_) => ScalarType::Int,
            Self::Float(_) => ScalarType::Float,
            Self::Bool(_) => ScalarType::Bool,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Column {
    Text(Vec<String>),
    Int(Vec<i64>),
    Float(Vec<FiniteFloat>),
    Bool(Vec<bool>),
}

impl Column {
    fn empty(kind: ScalarType, rows: usize) -> Self {
        match kind {
            ScalarType::Text => Self::Text(Vec::with_capacity(rows)),
            ScalarType::Int => Self::Int(Vec::with_capacity(rows)),
            ScalarType::Float => Self::Float(Vec::with_capacity(rows)),
            ScalarType::Bool => Self::Bool(Vec::with_capacity(rows)),
        }
    }

    fn get(&self, row: usize) -> Option<Cell<'_>> {
        match self {
            Self::Text(values) => values.get(row).map(|v| Cell::Text(v)),
            Self::Int(values) => values.get(row).copied().map(Cell::Int),
            Self::Float(values) => values.get(row).copied().map(Cell::Float),
            Self::Bool(values) => values.get(row).copied().map(Cell::Bool),
        }
    }

    fn push(&mut self, cell: Cell<'_>) -> Result<(), DataError> {
        match (self, cell) {
            (Self::Text(values), Cell::Text(v)) => values.push(v.to_owned()),
            (Self::Int(values), Cell::Int(v)) => values.push(v),
            (Self::Float(values), Cell::Float(v)) => values.push(v),
            (Self::Bool(values), Cell::Bool(v)) => values.push(v),
            _ => return Err(DataError::new(ErrorKind::CodecDisagreement)),
        }
        Ok(())
    }
}

/// Immutable from outside this module. Column lengths always match origins.
#[derive(Debug, PartialEq, Eq)]
pub struct Table {
    schema: Schema,
    columns: Vec<Column>,
    origins: Vec<Origin>,
}

impl Table {
    fn empty(schema: Schema, rows: usize) -> Self {
        let columns = schema
            .columns
            .iter()
            .map(|c| Column::empty(c.kind, rows))
            .collect();
        Self {
            schema,
            columns,
            origins: Vec::with_capacity(rows),
        }
    }

    pub fn schema(&self) -> &Schema {
        &self.schema
    }

    pub fn len(&self) -> usize {
        self.origins.len()
    }

    pub fn is_empty(&self) -> bool {
        self.origins.is_empty()
    }

    pub fn origin(&self, row: usize) -> Option<Origin> {
        self.origins.get(row).copied()
    }

    pub fn cell(&self, row: usize, column: usize) -> Option<Cell<'_>> {
        self.columns.get(column)?.get(row)
    }

    /// Prototype of an immutable equality filter. This creates a bounded copy;
    /// aggregate runtime accounting and expression lowering are future work.
    pub fn filter_eq(&self, name: &str, equals: Cell<'_>) -> Result<Self, DataError> {
        let column = self
            .schema
            .columns
            .iter()
            .position(|c| c.name == name)
            .ok_or_else(|| DataError::new(ErrorKind::UnknownColumn))?;
        if self.schema.columns[column].kind != equals.kind() {
            return Err(DataError::new(ErrorKind::IncompatibleType));
        }
        let count = (0..self.len())
            .filter(|&row| self.cell(row, column) == Some(equals))
            .count();
        let schema = Schema {
            columns: self
                .schema
                .columns
                .iter()
                .map(|c| ColumnSpec {
                    name: c.name.clone(),
                    kind: c.kind,
                })
                .collect(),
        };
        let mut output = Self::empty(schema, count);
        for row in 0..self.len() {
            if self.cell(row, column) == Some(equals) {
                for (src, dst) in self.columns.iter().zip(&mut output.columns) {
                    dst.push(
                        src.get(row)
                            .ok_or_else(|| DataError::new(ErrorKind::CodecDisagreement))?,
                    )?;
                }
                output.origins.push(self.origins[row]);
            }
        }
        Ok(output)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Start,
    Bare,
    Quoted,
    AfterQuote,
}

/// Strict scanner validates syntax and budgets BEFORE the permissive CSV
/// library may allocate. It stores only record origins, not decoded cells.
struct Scan {
    state: State,
    origin: Origin,
    physical_line: usize,
    column: usize,
    field_bytes: usize,
    record_has_bytes: bool,
    rows: Vec<Origin>,
    width: usize,
}

impl Scan {
    fn error(&self, kind: ErrorKind) -> DataError {
        DataError::at(kind, self.origin, self.column)
    }

    fn add_field_bytes(&mut self, n: usize) -> Result<(), DataError> {
        self.field_bytes += n;
        if self.field_bytes > MAX_FIELD_BYTES {
            return Err(self.error(ErrorKind::FieldLimit));
        }
        Ok(())
    }

    fn next_field(&mut self) -> Result<(), DataError> {
        if self.column >= self.width {
            return Err(self.error(ErrorKind::InvalidWidth));
        }
        self.column += 1;
        self.field_bytes = 0;
        self.state = State::Start;
        self.record_has_bytes = true;
        Ok(())
    }

    fn finish_record(&mut self, next_offset: usize) -> Result<(), DataError> {
        if !self.record_has_bytes {
            return Err(self.error(ErrorKind::EmptyRecord));
        }
        if self.column != self.width {
            return Err(self.error(ErrorKind::InvalidWidth));
        }
        if self.origin.record > MAX_ROWS + 1 {
            return Err(self.error(ErrorKind::RowLimit));
        }
        // Header is record one. Bound total data-cell allocation independently
        // of byte size, since empty fields are cheap in input and not in memory.
        if (self.origin.record - 1) * self.width > MAX_CELLS {
            return Err(self.error(ErrorKind::CellLimit));
        }
        self.rows.push(self.origin);
        self.origin = Origin {
            record: self.origin.record + 1,
            line: self.physical_line,
            byte: next_offset,
        };
        self.state = State::Start;
        self.column = 1;
        self.field_bytes = 0;
        self.record_has_bytes = false;
        Ok(())
    }
}

fn strict_scan(
    bytes: &[u8],
    offset: usize,
    sep: Separator,
    width: usize,
) -> Result<Vec<Origin>, DataError> {
    let mut scan = Scan {
        state: State::Start,
        origin: Origin {
            record: 1,
            line: 1,
            byte: offset,
        },
        physical_line: 1,
        column: 1,
        field_bytes: 0,
        record_has_bytes: false,
        rows: Vec::new(),
        width,
    };
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        // Validate CRLF even inside quotes, count a physical line once.
        let newline = match b {
            b'\n' => 1,
            b'\r' if bytes.get(i + 1) == Some(&b'\n') => 2,
            b'\r' => return Err(scan.error(ErrorKind::InvalidNewline)),
            _ => 0,
        };
        if newline != 0 {
            scan.physical_line += 1;
            i += newline;
            if scan.state == State::Quoted {
                scan.add_field_bytes(newline)?;
            } else {
                scan.finish_record(offset + i)?;
            }
            continue;
        }
        scan.record_has_bytes = true;
        match scan.state {
            State::Start if b == b'"' => scan.state = State::Quoted,
            State::Start | State::Bare if b == sep.0 => scan.next_field()?,
            State::Start | State::Bare if b == b'"' => {
                return Err(scan.error(ErrorKind::MalformedQuote));
            }
            State::Start | State::Bare => {
                scan.state = State::Bare;
                scan.add_field_bytes(1)?;
            }
            State::Quoted if b == b'"' => scan.state = State::AfterQuote,
            State::Quoted => scan.add_field_bytes(1)?,
            State::AfterQuote if b == b'"' => {
                scan.state = State::Quoted;
                scan.add_field_bytes(1)?;
            }
            State::AfterQuote if b == sep.0 => scan.next_field()?,
            State::AfterQuote => return Err(scan.error(ErrorKind::MalformedQuote)),
        }
        i += 1;
    }
    if scan.state == State::Quoted {
        return Err(scan.error(ErrorKind::MalformedQuote));
    }
    if scan.record_has_bytes {
        scan.finish_record(offset + i)?;
    }
    if scan.rows.is_empty() {
        return Err(DataError::new(ErrorKind::MissingHeader));
    }
    Ok(scan.rows)
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

fn unsigned(s: &str) -> &str {
    s.strip_prefix('-')
        .or_else(|| s.strip_prefix('+'))
        .unwrap_or(s)
}

fn decimal(s: &str) -> bool {
    let s = unsigned(s);
    match s.split_once('.') {
        Some((a, b)) => digits(a) && digits(b),
        None => digits(s),
    }
}

fn forbidden_control(c: char) -> bool {
    (c.is_control() && !matches!(c, '\t' | '\r' | '\n'))
        || matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

fn parse_cell(
    text: &str,
    ty: ScalarType,
    origin: Origin,
    column: usize,
) -> Result<Cell<'_>, DataError> {
    if text.chars().any(forbidden_control) {
        return Err(DataError::at(ErrorKind::InvalidControl, origin, column));
    }
    let value = match ty {
        ScalarType::Text => Some(Cell::Text(text)),
        ScalarType::Int if digits(unsigned(text)) => text.parse::<i64>().ok().map(Cell::Int),
        ScalarType::Float if decimal(text) => text
            .parse::<f64>()
            .ok()
            .and_then(FiniteFloat::new)
            .map(Cell::Float),
        ScalarType::Bool => match text {
            "true" => Some(Cell::Bool(true)),
            "false" => Some(Cell::Bool(false)),
            _ => None,
        },
        _ => None,
    };
    value.ok_or_else(|| DataError::at(ErrorKind::InvalidCell, origin, column))
}

/// Decode only bytes obtained from a trusted caller. No file path accepted.
pub fn read_csv(input: &[u8], schema: Schema, separator: Separator) -> Result<Table, DataError> {
    if input.len() > MAX_INPUT_BYTES {
        return Err(DataError::new(ErrorKind::InputLimit));
    }
    let text = std::str::from_utf8(input).map_err(|_| DataError::new(ErrorKind::InvalidUtf8))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    // Prevent the dependency's BOM handling from silently consuming a second
    // BOM; header identity must be exact after the one permitted initial BOM.
    if text.starts_with('\u{feff}') {
        return Err(DataError::new(ErrorKind::HeaderMismatch));
    }
    let offset = input.len() - text.len();
    let width = schema.columns.len();
    let origins = strict_scan(text.as_bytes(), offset, separator, width)?;
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .delimiter(separator.0)
        .flexible(false)
        .from_reader(text.as_bytes());
    let mut records = reader.records();
    let header = records
        .next()
        .ok_or_else(|| DataError::new(ErrorKind::CodecDisagreement))?
        .map_err(|_| DataError::new(ErrorKind::CodecDisagreement))?;
    if header.len() != width {
        return Err(DataError::new(ErrorKind::CodecDisagreement));
    }
    // Exact order, names, and width. No implicit renaming or normalization.
    for (i, (actual, declared)) in header.iter().zip(&schema.columns).enumerate() {
        if actual != declared.name {
            return Err(DataError::at(ErrorKind::HeaderMismatch, origins[0], i + 1));
        }
    }
    let mut table = Table::empty(schema, origins.len() - 1);
    for &origin in &origins[1..] {
        let record = records
            .next()
            .ok_or_else(|| DataError::new(ErrorKind::CodecDisagreement))?
            .map_err(|_| DataError::new(ErrorKind::CodecDisagreement))?;
        if record.len() != width {
            return Err(DataError::new(ErrorKind::CodecDisagreement));
        }
        for (i, field) in record.iter().enumerate() {
            let kind = table.schema.columns[i].kind;
            let cell = parse_cell(field, kind, origin, i + 1)?;
            table.columns[i].push(cell)?;
        }
        table.origins.push(origin);
    }
    if records.next().is_some() {
        return Err(DataError::new(ErrorKind::CodecDisagreement));
    }
    Ok(table)
}

/// Reject potential spreadsheet formulas, never silently prefix/mutate Text.
/// Also reject initial invisible BOM/zero-width chars preceding the text.
fn formula_risk(s: &str) -> bool {
    let trimmed = s.trim_start_matches(|c: char| {
        c.is_whitespace()
            || c.is_control()
            || matches!(c, '\u{feff}' | '\u{200b}' | '\u{200c}' | '\u{200d}')
    });
    s.starts_with(['\t', '\r', '\n'])
        || trimmed.starts_with(['=', '+', '-', '@', '＝', '＋', '－', '＠'])
}

struct CappedWriter {
    bytes: Vec<u8>,
    limit: usize,
}

impl Write for CappedWriter {
    fn write(&mut self, input: &[u8]) -> io::Result<usize> {
        if input.len() > self.limit - self.bytes.len() {
            return Err(io::Error::other("CSV output limit"));
        }
        self.bytes.extend_from_slice(input);
        Ok(input.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn writer_error(error: csv::Error) -> DataError {
    if error.is_io_error() {
        DataError::new(ErrorKind::OutputLimit)
    } else {
        DataError::new(ErrorKind::CodecDisagreement)
    }
}

/// Returns a complete bounded serialization or error. The caller never sees
/// partial bytes; no filesystem operation can occur here.
pub fn save_csv(table: &Table, separator: Separator) -> Result<Vec<u8>, DataError> {
    save_csv_bounded(table, separator, MAX_OUTPUT_BYTES)
}

pub(crate) fn save_csv_bounded(
    table: &Table,
    separator: Separator,
    max_bytes: usize,
) -> Result<Vec<u8>, DataError> {
    let output = CappedWriter {
        bytes: Vec::new(),
        limit: max_bytes.min(MAX_OUTPUT_BYTES),
    };
    let mut writer = csv::WriterBuilder::new()
        .delimiter(separator.0)
        .terminator(csv::Terminator::Any(b'\n'))
        .from_writer(output);
    writer
        .write_record(table.schema.columns.iter().map(|c| c.name.as_str()))
        .map_err(writer_error)?;
    for (row, &origin) in table.origins.iter().enumerate() {
        let mut fields = Vec::with_capacity(table.columns.len());
        for (column, data) in table.columns.iter().enumerate() {
            let cell = data
                .get(row)
                .ok_or_else(|| DataError::new(ErrorKind::CodecDisagreement))?;
            let value = match cell {
                Cell::Text(s) => {
                    if formula_risk(s) {
                        return Err(DataError::at(ErrorKind::FormulaRisk, origin, column + 1));
                    }
                    s.to_owned()
                }
                Cell::Int(n) => n.to_string(),
                Cell::Float(n) => n.to_string(),
                Cell::Bool(n) => n.to_string(),
            };
            if value.len() > MAX_FIELD_BYTES {
                return Err(DataError::at(ErrorKind::FieldLimit, origin, column + 1));
            }
            fields.push(value);
        }
        writer.write_record(fields).map_err(writer_error)?;
    }
    writer
        .flush()
        .map_err(|_| DataError::new(ErrorKind::OutputLimit))?;
    let output = writer
        .into_inner()
        .map_err(|_| DataError::new(ErrorKind::OutputLimit))?;
    Ok(output.bytes)
}
