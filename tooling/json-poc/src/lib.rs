//! F4d.1: isolated typed JSON array-of-records codec experiment.
//! No paths, filesystem, ambient authority, script execution or generic JSON
//! values. ParsedRows is a temporary codec boundary, not a second table engine.

use absoluta_core::table::{
    Cell, MAX_CELLS, MAX_FIELD_BYTES, MAX_INPUT_BYTES, MAX_NAME_BYTES, MAX_OUTPUT_BYTES, MAX_ROWS,
    Schema, Table,
};
use absoluta_core::{FiniteFloat, ScalarType};
use serde::de::{self, DeserializeSeed, MapAccess, SeqAccess, Visitor};
use serde::ser::{self, SerializeMap, SerializeSeq};
use serde::{Deserializer, Serialize, Serializer};
use serde_json::value::RawValue;
use std::cell::Cell as ErrorSlot;
use std::fmt;
use std::io::{self, Write};

/// One array, then one record object. Nested data is a future feature.
pub const MAX_DEPTH: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    InputLimit,
    OutputLimit,
    RowLimit,
    CellLimit,
    FieldLimit,
    DepthLimit,
    InvalidUtf8,
    InvalidJsonOrShape,
    UnknownField,
    DuplicateField,
    MissingField,
    InvalidCell,
    InvalidControl,
    CodecDisagreement,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JsonError {
    pub kind: ErrorKind,
    /// One-based logical record in the array (no header record).
    pub row: Option<usize>,
    /// One-based column in the declared schema, if known.
    pub column: Option<usize>,
    /// Parser position where available; not necessarily the start of the field.
    pub line: Option<usize>,
    pub byte_column: Option<usize>,
}

impl JsonError {
    fn new(kind: ErrorKind, row: Option<usize>, column: Option<usize>) -> Self {
        Self {
            kind,
            row,
            column,
            line: None,
            byte_column: None,
        }
    }
}

impl fmt::Display for JsonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.kind)?;
        if let Some(row) = self.row {
            write!(f, " at record {row}")?;
        }
        if let Some(column) = self.column {
            write!(f, ", column {column}")?;
        }
        if let (Some(line), Some(column)) = (self.line, self.byte_column) {
            write!(f, " (JSON line {line}, byte column {column})")?;
        }
        Ok(())
    }
}

impl std::error::Error for JsonError {}

fn plain(kind: ErrorKind) -> JsonError {
    JsonError::new(kind, None, None)
}

fn fail<E: de::Error>(
    slot: &ErrorSlot<Option<JsonError>>,
    kind: ErrorKind,
    row: usize,
    column: Option<usize>,
) -> E {
    slot.set(Some(JsonError::new(kind, Some(row), column)));
    E::custom("typed JSON contract")
}

/// Only a lexical depth guard, not a substitute JSON parser. Escaped quotes
/// and all structure characters inside string literals are ignored. The actual
/// grammar, UTF-8 escapes and end-of-input are validated by serde_json.
fn guard_depth(bytes: &[u8]) -> Result<(), JsonError> {
    let mut depth = 0_usize;
    let mut in_string = false;
    let mut escaped = false;
    for &byte in bytes {
        if in_string {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_string = false;
            }
            continue;
        }
        match byte {
            b'"' => in_string = true,
            b'[' | b'{' => {
                depth += 1;
                if depth > MAX_DEPTH {
                    return Err(plain(ErrorKind::DepthLimit));
                }
            }
            b']' | b'}' => {
                depth = depth
                    .checked_sub(1)
                    .ok_or_else(|| plain(ErrorKind::InvalidJsonOrShape))?;
            }
            _ => {}
        }
    }
    if in_string || depth != 0 {
        return Err(plain(ErrorKind::InvalidJsonOrShape));
    }
    Ok(())
}

#[derive(Clone, PartialEq, Eq)]
enum OwnedCell {
    Text(String),
    Int(i64),
    Float(FiniteFloat),
    Bool(bool),
}

impl OwnedCell {
    fn as_cell(&self) -> Cell<'_> {
        match self {
            Self::Text(value) => Cell::Text(value),
            Self::Int(value) => Cell::Int(*value),
            Self::Float(value) => Cell::Float(*value),
            Self::Bool(value) => Cell::Bool(*value),
        }
    }
}

/// Temporary validated row buffers. Constructors remain private.
/// Deliberately omit cell contents from Debug.
#[derive(PartialEq, Eq)]
pub struct ParsedRows {
    schema: Schema,
    rows: Vec<Vec<OwnedCell>>,
}

impl fmt::Debug for ParsedRows {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ParsedRows")
            .field("rows", &self.rows.len())
            .field("columns", &self.schema.columns().len())
            .finish_non_exhaustive()
    }
}

impl ParsedRows {
    pub fn schema(&self) -> &Schema {
        &self.schema
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn cell(&self, row: usize, column: usize) -> Option<Cell<'_>> {
        self.rows.get(row)?.get(column).map(OwnedCell::as_cell)
    }
}

fn forbidden_control(c: char) -> bool {
    // Match the existing CSV table text policy.
    (c.is_control() && !matches!(c, '\t' | '\r' | '\n'))
        || matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// JSON has one numeric grammar; the declared schema determines the type.
/// Preserve exact Int tokens and reject lossy integer-to-float conversion.
/// Fractional/exponent Float values use normal finite binary64 rounding.
fn parse_float(raw: &str) -> Option<FiniteFloat> {
    if !raw.contains(['.', 'e', 'E']) {
        let integer = raw.parse::<i64>().ok()?;
        let value = integer as f64;
        if value as i128 != i128::from(integer) {
            return None;
        }
        return FiniteFloat::new(value);
    }

    let value = raw.parse::<f64>().ok()?;
    if value == 0.0
        && raw
            .split(['e', 'E'])
            .next()?
            .bytes()
            .any(|b| matches!(b, b'1'..=b'9'))
    {
        // Do not silently turn a nonzero numeric token into zero.
        return None;
    }
    FiniteFloat::new(value)
}

fn parse_cell(raw: &RawValue, kind: ScalarType) -> Result<OwnedCell, ErrorKind> {
    let raw = raw.get();
    let invalid = ErrorKind::InvalidCell;
    match kind {
        ScalarType::Text => {
            let value: String = serde_json::from_str(raw).map_err(|_| invalid)?;
            if value.len() > MAX_FIELD_BYTES {
                return Err(ErrorKind::FieldLimit);
            }
            if value.chars().any(forbidden_control) {
                return Err(ErrorKind::InvalidControl);
            }
            Ok(OwnedCell::Text(value))
        }
        ScalarType::Int | ScalarType::Float => {
            if raw.len() > MAX_FIELD_BYTES {
                return Err(ErrorKind::FieldLimit);
            }
            if kind == ScalarType::Int {
                raw.parse::<i64>().map(OwnedCell::Int).map_err(|_| invalid)
            } else {
                parse_float(raw).map(OwnedCell::Float).ok_or(invalid)
            }
        }
        ScalarType::Bool => match raw {
            "true" => Ok(OwnedCell::Bool(true)),
            "false" => Ok(OwnedCell::Bool(false)),
            _ => Err(invalid),
        },
    }
}

struct RowsSeed<'a> {
    schema: &'a Schema,
    error: &'a ErrorSlot<Option<JsonError>>,
}

impl<'de> DeserializeSeed<'de> for RowsSeed<'_> {
    type Value = Vec<Vec<OwnedCell>>;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_seq(self)
    }
}

impl<'de> Visitor<'de> for RowsSeed<'_> {
    type Value = Vec<Vec<OwnedCell>>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON array of typed records")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let mut rows = Vec::new();
        // Never trust size_hint, even if the dependency supplies one.
        while let Some(row) = seq.next_element_seed(RowSeed {
            schema: self.schema,
            error: self.error,
            row: rows.len() + 1,
        })? {
            rows.push(row);
        }
        Ok(rows)
    }
}

struct RowSeed<'a> {
    schema: &'a Schema,
    error: &'a ErrorSlot<Option<JsonError>>,
    row: usize,
}

impl<'de> DeserializeSeed<'de> for RowSeed<'_> {
    type Value = Vec<OwnedCell>;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        // SeqAccess only invokes this seed for an actual element. Check
        // dimensions before reserving slots or parsing that object's fields.
        if self.row > MAX_ROWS {
            return Err(fail(self.error, ErrorKind::RowLimit, self.row, None));
        }
        if self.row > MAX_CELLS / self.schema.columns().len() {
            return Err(fail(self.error, ErrorKind::CellLimit, self.row, None));
        }
        deserializer.deserialize_map(self)
    }
}

impl<'de> Visitor<'de> for RowSeed<'_> {
    type Value = Vec<OwnedCell>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("one typed JSON record")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut slots = vec![None; self.schema.columns().len()];
        while let Some(key) = map.next_key::<String>()? {
            if key.len() > MAX_NAME_BYTES {
                return Err(fail(self.error, ErrorKind::FieldLimit, self.row, None));
            }
            let Some(index) = self.schema.columns().iter().position(|c| c.name == key) else {
                return Err(fail(self.error, ErrorKind::UnknownField, self.row, None));
            };
            if slots[index].is_some() {
                return Err(fail(
                    self.error,
                    ErrorKind::DuplicateField,
                    self.row,
                    Some(index + 1),
                ));
            }
            // Keep the original numeric spelling until schema-directed
            // conversion; no Value/Map materialization that can erase duplicates.
            let raw = map.next_value::<&'de RawValue>()?;
            slots[index] = Some(
                parse_cell(raw, self.schema.columns()[index].kind).map_err(|kind| {
                    fail::<A::Error>(self.error, kind, self.row, Some(index + 1))
                })?,
            );
        }

        slots
            .into_iter()
            .enumerate()
            .map(|(index, slot)| {
                slot.ok_or_else(|| {
                    fail::<A::Error>(
                        self.error,
                        ErrorKind::MissingField,
                        self.row,
                        Some(index + 1),
                    )
                })
            })
            .collect()
    }
}

pub fn read_json(input: &[u8], schema: Schema) -> Result<ParsedRows, JsonError> {
    if input.len() > MAX_INPUT_BYTES {
        return Err(plain(ErrorKind::InputLimit));
    }
    let text = std::str::from_utf8(input).map_err(|_| plain(ErrorKind::InvalidUtf8))?;
    // Like CSV, tolerate exactly one initial UTF-8 BOM.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    guard_depth(text.as_bytes())?;
    let error = ErrorSlot::new(None);
    let mut deserializer = serde_json::Deserializer::from_str(text);
    let result = RowsSeed {
        schema: &schema,
        error: &error,
    }
    .deserialize(&mut deserializer)
    .and_then(|rows| {
        deserializer.end()?;
        Ok(rows)
    });
    let rows = result.map_err(|e| {
        let mut mapped = error
            .get()
            .unwrap_or_else(|| plain(ErrorKind::InvalidJsonOrShape));
        mapped.line = Some(e.line());
        mapped.byte_column = Some(e.column());
        // The dependency's raw error may include input contents.
        // Never return or format it here.
        mapped
    })?;
    Ok(ParsedRows { schema, rows })
}

// Private borrowed serialization views. No second filter implementation.
trait TableView {
    fn schema(&self) -> &Schema;
    fn len(&self) -> usize;
    fn cell(&self, row: usize, column: usize) -> Option<Cell<'_>>;
}

impl TableView for ParsedRows {
    fn schema(&self) -> &Schema {
        ParsedRows::schema(self)
    }

    fn len(&self) -> usize {
        ParsedRows::len(self)
    }

    fn cell(&self, row: usize, column: usize) -> Option<Cell<'_>> {
        ParsedRows::cell(self, row, column)
    }
}

impl TableView for Table {
    fn schema(&self) -> &Schema {
        Table::schema(self)
    }

    fn len(&self) -> usize {
        Table::len(self)
    }

    fn cell(&self, row: usize, column: usize) -> Option<Cell<'_>> {
        Table::cell(self, row, column)
    }
}

struct JsonScalar<'a>(Cell<'a>);

impl Serialize for JsonScalar<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.0 {
            Cell::Text(value) => serializer.serialize_str(value),
            Cell::Int(value) => serializer.serialize_i64(value),
            Cell::Float(value) => serializer.serialize_f64(value.get()),
            Cell::Bool(value) => serializer.serialize_bool(value),
        }
    }
}

struct JsonRecord<'a, T> {
    table: &'a T,
    row: usize,
}

impl<T: TableView> Serialize for JsonRecord<'_, T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let columns = self.table.schema().columns();
        let mut map = serializer.serialize_map(Some(columns.len()))?;
        for (index, column) in columns.iter().enumerate() {
            let value = self
                .table
                .cell(self.row, index)
                .ok_or_else(|| <S::Error as ser::Error>::custom("missing typed cell"))?;
            map.serialize_entry(&column.name, &JsonScalar(value))?;
        }
        map.end()
    }
}

struct JsonDocument<'a, T>(&'a T);

impl<T: TableView> Serialize for JsonDocument<'_, T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut seq = serializer.serialize_seq(Some(self.0.len()))?;
        for row in 0..self.0.len() {
            seq.serialize_element(&JsonRecord { table: self.0, row })?;
        }
        seq.end()
    }
}

struct CappedWriter {
    bytes: Vec<u8>,
    limit: usize,
    exceeded: bool,
}

impl Write for CappedWriter {
    fn write(&mut self, input: &[u8]) -> io::Result<usize> {
        if input.len() > self.limit - self.bytes.len() {
            self.exceeded = true;
            return Err(io::Error::other("JSON output limit"));
        }
        self.bytes.extend_from_slice(input);
        Ok(input.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn encode<T: TableView>(table: &T, max_bytes: usize) -> Result<Vec<u8>, JsonError> {
    let mut writer = CappedWriter {
        bytes: Vec::new(),
        limit: max_bytes.min(MAX_OUTPUT_BYTES),
        exceeded: false,
    };
    serde_json::to_writer(&mut writer, &JsonDocument(table)).map_err(|_| {
        plain(if writer.exceeded {
            ErrorKind::OutputLimit
        } else {
            ErrorKind::CodecDisagreement
        })
    })?;
    Ok(writer.bytes)
}

/// Return complete compact JSON bytes, or error without partial output.
pub fn save_json(rows: &ParsedRows) -> Result<Vec<u8>, JsonError> {
    save_json_bounded(rows, MAX_OUTPUT_BYTES)
}

pub fn save_json_bounded(rows: &ParsedRows, max_bytes: usize) -> Result<Vec<u8>, JsonError> {
    encode(rows, max_bytes)
}

/// Prove that the canonical CSV table and its existing filter can be encoded
/// as JSON without a CSV-specific second table engine.
pub fn save_json_from_table(table: &Table) -> Result<Vec<u8>, JsonError> {
    encode(table, MAX_OUTPUT_BYTES)
}
