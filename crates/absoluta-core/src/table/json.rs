//! Strict typed JSON decode and encode using the canonical Table.
//! No paths, filesystem, ambient authority or generic JSON values.

use super::{
    Cell, MAX_CELLS, MAX_FIELD_BYTES, MAX_INPUT_BYTES, MAX_NAME_BYTES, MAX_OUTPUT_BYTES, MAX_ROWS,
    Origin, RowOrigin, Schema, Table,
};
use crate::{FiniteFloat, ScalarType};
use serde::de::{self, DeserializeSeed, MapAccess, SeqAccess, Visitor};
use serde::ser::{self, SerializeMap, SerializeSeq};
use serde::{Deserializer, Serialize, Serializer};
use serde_json::value::RawValue;
use std::cell::Cell as ErrorSlot;
use std::collections::BTreeMap;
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
fn guard_depth(bytes: &[u8], offset: usize) -> Result<Vec<Origin>, JsonError> {
    let mut depth = 0_usize;
    let mut in_string = false;
    let mut escaped = false;
    let mut origins = Vec::new();
    let mut line = 1;
    for (index, &byte) in bytes.iter().enumerate() {
        if byte == b'\n' {
            line += 1;
        }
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
                if depth == 1 && byte == b'{' && origins.len() < MAX_ROWS {
                    origins.push(Origin {
                        record: origins.len() + 1,
                        line,
                        byte: offset + index,
                    });
                }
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
    Ok(origins)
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
            if value.chars().any(super::forbidden_control) {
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
    indices: &'a BTreeMap<&'a str, usize>,
    origins: &'a [Origin],
    error: &'a ErrorSlot<Option<JsonError>>,
}

impl<'de> DeserializeSeed<'de> for RowsSeed<'_> {
    type Value = Table;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_seq(self)
    }
}

impl<'de> Visitor<'de> for RowsSeed<'_> {
    type Value = Table;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON array of typed records")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let capacity = self
            .origins
            .len()
            .min(MAX_CELLS / self.schema.columns().len());
        let mut table = Table::empty(self.schema.clone(), capacity);
        // Each record is validated first, then appended to the same canonical
        // columns used by CSV. Only this record's temporary cells exist.
        while let Some(cells) = seq.next_element_seed(RowSeed {
            schema: self.schema,
            indices: self.indices,
            error: self.error,
            row: table.len() + 1,
        })? {
            let row = table.len() + 1;
            let origin = self.origins.get(row - 1).copied().ok_or_else(|| {
                fail::<A::Error>(self.error, ErrorKind::CodecDisagreement, row, None)
            })?;
            for (index, (dst, cell)) in table.columns.iter_mut().zip(cells.iter()).enumerate() {
                dst.push(cell.as_cell()).map_err(|_| {
                    fail::<A::Error>(
                        self.error,
                        ErrorKind::CodecDisagreement,
                        row,
                        Some(index + 1),
                    )
                })?;
            }
            table.origins.push(RowOrigin::Text(origin));
        }
        if table.len() != self.origins.len() {
            return Err(fail(
                self.error,
                ErrorKind::CodecDisagreement,
                table.len() + 1,
                None,
            ));
        }
        Ok(table)
    }
}

struct RowSeed<'a> {
    schema: &'a Schema,
    indices: &'a BTreeMap<&'a str, usize>,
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
            let Some(&index) = self.indices.get(key.as_str()) else {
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

pub fn read_json(input: &[u8], schema: Schema) -> Result<Table, JsonError> {
    if input.len() > MAX_INPUT_BYTES {
        return Err(plain(ErrorKind::InputLimit));
    }
    let text = std::str::from_utf8(input).map_err(|_| plain(ErrorKind::InvalidUtf8))?;
    // Like CSV, tolerate exactly one initial UTF-8 BOM.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    // Lexical record starts (bounded) enable exact origin of valid JSON rows.
    let origins = guard_depth(text.as_bytes(), input.len() - text.len())?;
    let indices = schema
        .columns()
        .iter()
        .enumerate()
        .map(|(index, column)| (column.name.as_str(), index))
        .collect::<BTreeMap<_, _>>();
    let error = ErrorSlot::new(None);
    let mut deserializer = serde_json::Deserializer::from_str(text);
    let result = RowsSeed {
        schema: &schema,
        indices: &indices,
        origins: &origins,
        error: &error,
    }
    .deserialize(&mut deserializer)
    .and_then(|rows| {
        deserializer.end()?;
        Ok(rows)
    });
    result.map_err(|e| {
        let mut mapped = error
            .get()
            .unwrap_or_else(|| plain(ErrorKind::InvalidJsonOrShape));
        mapped.line = Some(e.line());
        mapped.byte_column = Some(e.column());
        // The dependency's raw error may include input contents.
        // Never return or format it here.
        mapped
    })
}

// Keep native JSON token categories, not an inferred programming type.
use super::{MAX_COLUMNS, PreviewCell, PreviewColumn, PreviewKind, TablePreview};

fn preview_cell(raw: &RawValue) -> Result<PreviewCell, ErrorKind> {
    let raw = raw.get();
    if raw.starts_with('"') {
        let value: String = serde_json::from_str(raw).map_err(|_| ErrorKind::InvalidCell)?;
        if value.len() > MAX_FIELD_BYTES {
            return Err(ErrorKind::FieldLimit);
        }
        if value.chars().any(super::forbidden_control) {
            return Err(ErrorKind::InvalidControl);
        }
        return Ok(PreviewCell::new(PreviewKind::Text, &value));
    }
    if raw.len() > MAX_FIELD_BYTES {
        return Err(ErrorKind::FieldLimit);
    }
    let kind = match raw {
        "true" | "false" => PreviewKind::Bool,
        "null" => PreviewKind::Null,
        _ if matches!(raw.as_bytes().first(), Some(b'-' | b'0'..=b'9')) => PreviewKind::Number,
        _ => return Err(ErrorKind::InvalidCell),
    };
    Ok(PreviewCell::new(kind, raw))
}

struct PreviewRowsSeed<'a> {
    error: &'a ErrorSlot<Option<JsonError>>,
    count: usize,
}

impl<'de> Visitor<'de> for PreviewRowsSeed<'_> {
    type Value = TablePreview;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("an array of flat records")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let mut result = TablePreview::default();
        while let Some(fields) = seq.next_element_seed(PreviewRowSeed {
            columns: &result.columns,
            error: self.error,
            row: result.total_rows + 1,
        })? {
            if result.columns.is_empty() {
                for (name, _) in &fields {
                    result.add_column(name.clone());
                }
            }
            // Map order in later objects may differ. Normalize only the
            // presentation order, never the names or values.
            let mut fields: BTreeMap<String, PreviewCell> = fields.into_iter().collect();
            let row = result
                .columns
                .iter()
                .enumerate()
                .map(|(index, column)| {
                    fields.remove(&column.name).ok_or_else(|| {
                        fail::<A::Error>(
                            self.error,
                            ErrorKind::MissingField,
                            result.total_rows + 1,
                            Some(index + 1),
                        )
                    })
                })
                .collect::<Result<Vec<_>, _>>()?;
            result.push_row(row);
        }
        if result.total_rows != self.count {
            return Err(fail(
                self.error,
                ErrorKind::CodecDisagreement,
                result.total_rows + 1,
                None,
            ));
        }
        Ok(result)
    }
}

struct PreviewRowSeed<'a> {
    columns: &'a [PreviewColumn],
    error: &'a ErrorSlot<Option<JsonError>>,
    row: usize,
}

type PreviewFields = Vec<(String, PreviewCell)>;

impl<'de> DeserializeSeed<'de> for PreviewRowSeed<'_> {
    type Value = PreviewFields;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        if self.row > MAX_ROWS {
            return Err(fail(self.error, ErrorKind::RowLimit, self.row, None));
        }
        if !self.columns.is_empty() && self.row > MAX_CELLS / self.columns.len() {
            return Err(fail(self.error, ErrorKind::CellLimit, self.row, None));
        }
        deserializer.deserialize_map(self)
    }
}

impl<'de> Visitor<'de> for PreviewRowSeed<'_> {
    type Value = PreviewFields;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("one nonempty object with scalar values")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut fields = Vec::<(String, PreviewCell)>::new();
        while let Some(key) = map.next_key::<String>()? {
            let index = fields.len() + 1;
            if key.len() > MAX_NAME_BYTES {
                return Err(fail(
                    self.error,
                    ErrorKind::FieldLimit,
                    self.row,
                    Some(index),
                ));
            }
            if !super::inspection::valid_name(&key) {
                return Err(fail(
                    self.error,
                    ErrorKind::InvalidJsonOrShape,
                    self.row,
                    Some(index),
                ));
            }
            if fields.iter().any(|(name, _)| name == &key) {
                return Err(fail(
                    self.error,
                    ErrorKind::DuplicateField,
                    self.row,
                    Some(index),
                ));
            }
            if !self.columns.is_empty() && !self.columns.iter().any(|c| c.name == key) {
                return Err(fail(
                    self.error,
                    ErrorKind::UnknownField,
                    self.row,
                    Some(index),
                ));
            }
            if index > MAX_COLUMNS {
                return Err(fail(
                    self.error,
                    ErrorKind::CellLimit,
                    self.row,
                    Some(index),
                ));
            }
            let raw = map.next_value::<&'de RawValue>()?;
            let cell = preview_cell(raw)
                .map_err(|kind| fail::<A::Error>(self.error, kind, self.row, Some(index)))?;
            fields.push((key, cell));
        }
        if fields.is_empty() {
            return Err(fail(
                self.error,
                ErrorKind::InvalidJsonOrShape,
                self.row,
                None,
            ));
        }
        Ok(fields)
    }
}

/// Inspect the existing flat JSON profile. Duplicate and inconsistent keys
/// fail, native null remains distinct from empty text, and numbers are not
/// coerced to binary64 or an integer type. An empty array has no columns.
pub fn inspect_json(input: &[u8]) -> Result<TablePreview, JsonError> {
    if input.len() > MAX_INPUT_BYTES {
        return Err(plain(ErrorKind::InputLimit));
    }
    let text = std::str::from_utf8(input).map_err(|_| plain(ErrorKind::InvalidUtf8))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let origins = guard_depth(text.as_bytes(), input.len() - text.len())?;
    let error = ErrorSlot::new(None);
    let mut deserializer = serde_json::Deserializer::from_str(text);
    let result = (&mut deserializer)
        .deserialize_seq(PreviewRowsSeed {
            error: &error,
            count: origins.len(),
        })
        .and_then(|preview| {
            deserializer.end()?;
            Ok(preview)
        });
    result.map_err(|e| {
        let mut mapped = error
            .get()
            .unwrap_or_else(|| plain(ErrorKind::InvalidJsonOrShape));
        mapped.line = Some(e.line());
        mapped.byte_column = Some(e.column());
        mapped
    })
}

// Borrow the canonical columns; no materialized generic JSON value or map.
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

struct JsonRecord<'a> {
    table: &'a Table,
    row: usize,
}

impl Serialize for JsonRecord<'_> {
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

struct JsonDocument<'a>(&'a Table);

impl Serialize for JsonDocument<'_> {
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

pub fn save_json_bounded(table: &Table, max_bytes: usize) -> Result<Vec<u8>, JsonError> {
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

/// Complete deterministic UTF-8 JSON, or an error without partial bytes.
pub fn save_json(table: &Table) -> Result<Vec<u8>, JsonError> {
    save_json_bounded(table, MAX_OUTPUT_BYTES)
}
