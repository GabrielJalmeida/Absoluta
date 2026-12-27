//! Pure table runtime, deliberately disconnected from script effects.
//! Trusted callers supply bytes; no paths, file handles, or grants enter here.

use crate::table::{
    Cell, DataError, ErrorKind, JsonError, JsonErrorKind, MAX_CELLS, MAX_INPUT_BYTES, MAX_ROWS,
    Schema, Separator, Table, read_csv, read_json, save_csv_bounded, save_json_bounded,
};
use std::fmt;
use std::sync::Arc;

const MIB: usize = 1024 * 1024;
pub const PREVIEW_ROWS: usize = 10;
pub const PREVIEW_TEXT_BYTES: usize = 80;

/// Cumulative logical charges, not allocator measurements or OS limits.
/// Callers may narrow but cannot expand these ceilings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TableLimits {
    pub operations: usize,
    pub input_bytes: usize,
    pub materialized_bytes: usize,
    pub work: usize,
    pub output_bytes: usize,
}

impl Default for TableLimits {
    fn default() -> Self {
        Self {
            operations: 1024,
            input_bytes: 8 * MIB,
            materialized_bytes: 64 * MIB,
            work: 128 * MIB,
            output_bytes: MIB,
        }
    }
}

impl TableLimits {
    fn restricted(self) -> Self {
        let ceiling = Self::default();
        Self {
            operations: self.operations.min(ceiling.operations),
            input_bytes: self.input_bytes.min(ceiling.input_bytes),
            materialized_bytes: self.materialized_bytes.min(ceiling.materialized_bytes),
            work: self.work.min(ceiling.work),
            output_bytes: self.output_bytes.min(ceiling.output_bytes),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableRuntimeError {
    OperationLimit,
    InputLimit,
    MaterializationLimit,
    WorkLimit,
    OutputLimit,
    ForeignValue,
    Data(DataError),
    Json(JsonError),
}

impl From<DataError> for TableRuntimeError {
    fn from(error: DataError) -> Self {
        Self::Data(error)
    }
}

impl From<JsonError> for TableRuntimeError {
    fn from(error: JsonError) -> Self {
        Self::Json(error)
    }
}

impl fmt::Display for TableRuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Data(error) => fmt::Display::fmt(error, f),
            Self::Json(error) => fmt::Display::fmt(error, f),
            other => write!(f, "{other:?}"),
        }
    }
}

impl std::error::Error for TableRuntimeError {}

struct Storage {
    owner: Arc<()>,
    table: Table,
    size: usize,
}

/// One immutable, session-bound handle. It cannot be forged or cloned
/// without the runtime; aliasing has constant cost and does not copy cells.
/// Used by the checked evaluator during explicit simulation.
pub struct TableValue(Arc<Storage>);

// Identity comparison is for Rust's internal Value invariant only, not
// equality in the Absoluta language. Never traverse cells on comparison.
impl PartialEq for TableValue {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for TableValue {}

impl fmt::Debug for TableValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Do not include cell content in an incidental Debug message.
        f.debug_struct("TableValue")
            .field("rows", &self.0.table.len())
            .field("columns", &self.0.table.schema().columns().len())
            .finish_non_exhaustive()
    }
}

impl TableValue {
    pub fn schema(&self) -> &Schema {
        self.0.table.schema()
    }
}

/// Fixed platform-independent logical accounting: backing metadata, columns,
/// cells, row origins, schema names and text payload. It deliberately does
/// not track allocator capacity/overhead or a process's resident memory.
fn estimate(schema: &Schema, rows: usize, text_bytes: usize) -> usize {
    // All callers use validated codec dimensions and bounded byte counts.
    256 + schema.columns().len() * 128
        + schema.columns().iter().map(|c| c.name.len()).sum::<usize>()
        + rows * (32 + schema.columns().len() * 32)
        + text_bytes
}

fn measure(table: &Table) -> usize {
    let mut text_bytes = 0;
    for row in 0..table.len() {
        for column in 0..table.schema().columns().len() {
            if let Some(Cell::Text(text)) = table.cell(row, column) {
                text_bytes += text.len();
            }
        }
    }
    estimate(table.schema(), table.len(), text_bytes)
}

fn take(
    remaining: &mut usize,
    cost: usize,
    error: TableRuntimeError,
) -> Result<(), TableRuntimeError> {
    *remaining = remaining.checked_sub(cost).ok_or(error)?;
    Ok(())
}

/// One runtime per execution, with no refunds after failure or drop.
/// All expensive work reserves its charge before starting. The returned
/// strings/bytes are complete, never partially successful.
pub struct TableRuntime {
    owner: Arc<()>,
    remaining: TableLimits,
}

impl TableRuntime {
    pub fn new(limits: TableLimits) -> Self {
        Self {
            owner: Arc::new(()),
            remaining: limits.restricted(),
        }
    }

    pub fn remaining(&self) -> TableLimits {
        self.remaining
    }

    fn begin(&mut self) -> Result<(), TableRuntimeError> {
        take(
            &mut self.remaining.operations,
            1,
            TableRuntimeError::OperationLimit,
        )
    }

    fn own(&self, value: &TableValue) -> Result<(), TableRuntimeError> {
        if !Arc::ptr_eq(&self.owner, &value.0.owner) {
            return Err(TableRuntimeError::ForeignValue);
        }
        Ok(())
    }

    fn work(&mut self, amount: usize) -> Result<(), TableRuntimeError> {
        take(
            &mut self.remaining.work,
            amount,
            TableRuntimeError::WorkLimit,
        )
    }

    fn materialize(&mut self, amount: usize) -> Result<(), TableRuntimeError> {
        take(
            &mut self.remaining.materialized_bytes,
            amount,
            TableRuntimeError::MaterializationLimit,
        )
    }

    fn output(&mut self, amount: usize) -> Result<(), TableRuntimeError> {
        take(
            &mut self.remaining.output_bytes,
            amount,
            TableRuntimeError::OutputLimit,
        )
    }

    fn wrap(&self, table: Table) -> TableValue {
        let size = measure(&table);
        TableValue(Arc::new(Storage {
            owner: Arc::clone(&self.owner),
            table,
            size,
        }))
    }

    pub fn decode(
        &mut self,
        input: &[u8],
        schema: Schema,
        separator: Separator,
    ) -> Result<TableValue, TableRuntimeError> {
        self.begin()?;
        // Reject before scanning or allocating. Attempts are still charged.
        if input.len() > MAX_INPUT_BYTES {
            return Err(TableRuntimeError::InputLimit);
        }
        take(
            &mut self.remaining.input_bytes,
            input.len(),
            TableRuntimeError::InputLimit,
        )?;
        self.work(input.len())?;
        // Each data record requires at least one LF separating it from the
        // header or previous record. Quoted LF only increases this bound.
        let width = schema.columns().len();
        let rows = input
            .iter()
            .filter(|&&byte| byte == b'\n')
            .count()
            .min(MAX_ROWS)
            .min(MAX_CELLS / width);
        let reservation = estimate(&schema, rows, input.len());
        // Reserve prior to strict scanner, CSV decoder and cell copies.
        self.work(4 * input.len() + 2 * reservation)?;
        self.materialize(reservation)?;
        let table = read_csv(input, schema, separator)?;
        Ok(self.wrap(table))
    }

    /// Same canonical storage, ownership and cumulative ceilings as CSV.
    /// Reserve before the lexical guard, decoder and canonical cell copies.
    pub fn decode_json(
        &mut self,
        input: &[u8],
        schema: Schema,
    ) -> Result<TableValue, TableRuntimeError> {
        self.begin()?;
        if input.len() > MAX_INPUT_BYTES {
            return Err(TableRuntimeError::InputLimit);
        }
        take(
            &mut self.remaining.input_bytes,
            input.len(),
            TableRuntimeError::InputLimit,
        )?;
        self.work(input.len())?;
        // Every valid record requires an opening brace; braces inside
        // strings only increase this conservative bound. No trust of
        // JSON length hints or input-declared allocations.
        let rows = input
            .iter()
            .filter(|&&byte| byte == b'{')
            .count()
            .min(MAX_ROWS)
            .min(MAX_CELLS / schema.columns().len());
        let reservation = estimate(&schema, rows, input.len());
        // Charge extra for the lexical scan, parser, bounded field/key
        // decoding, ordered schema lookup and cell copies. Logical work,
        // not CPU time. All arithmetic operands are bounded above.
        // Count transient decoded strings, record-origin scratch and
        // schema lookup slots as well as canonical storage.
        let scratch = input.len() + rows * 32 + schema.columns().len() * 64;
        self.work(16 * input.len() + 4 * reservation + scratch)?;
        self.materialize(reservation + scratch)?;
        Ok(self.wrap(read_json(input, schema)?))
    }

    pub fn share(&mut self, value: &TableValue) -> Result<TableValue, TableRuntimeError> {
        self.begin()?;
        self.own(value)?;
        self.work(1)?;
        self.materialize(32)?;
        Ok(TableValue(Arc::clone(&value.0)))
    }

    pub fn len(&mut self, value: &TableValue) -> Result<i64, TableRuntimeError> {
        self.begin()?;
        self.own(value)?;
        self.work(1)?;
        // Bounded by MAX_ROWS, independent of platform word size.
        Ok(value.0.table.len() as i64)
    }

    /// A checked column index, not dynamic name evaluation. The existing
    /// codec filter validates the literal type and preserves row origins.
    pub fn filter_eq(
        &mut self,
        value: &TableValue,
        column: usize,
        literal: Cell<'_>,
    ) -> Result<TableValue, TableRuntimeError> {
        self.begin()?;
        self.own(value)?;
        let name = value
            .schema()
            .columns()
            .get(column)
            .ok_or(TableRuntimeError::Data(DataError {
                kind: ErrorKind::UnknownColumn,
                origin: None,
                column: None,
            }))?;
        // At worst every row matches. Copy counts include text payload and
        // provenance; equality comparison cannot exceed source text bytes.
        let size = value.0.size;
        self.work(4 * size)?;
        self.materialize(size)?;
        let table = value.0.table.filter_eq(&name.name, literal)?;
        Ok(self.wrap(table))
    }

    /// Escaped, deterministic preview: header, at most ten data rows and
    /// total row count. Cell text is truncated at a UTF-8 boundary.
    pub fn show(&mut self, value: &TableValue) -> Result<String, TableRuntimeError> {
        self.show_bounded(value, usize::MAX)
    }

    pub(crate) fn show_bounded(
        &mut self,
        value: &TableValue,
        max_bytes: usize,
    ) -> Result<String, TableRuntimeError> {
        self.begin()?;
        self.own(value)?;
        self.work(4 * value.0.size)?;
        let table = &value.0.table;
        let mut preview = Preview {
            text: String::new(),
            limit: self.remaining.output_bytes.min(max_bytes),
        };
        for (i, column) in table.schema().columns().iter().enumerate() {
            if i != 0 {
                preview.push("\t")?;
            }
            preview.push(&column.name)?;
        }
        preview.push("\n")?;
        for row in 0..table.len().min(PREVIEW_ROWS) {
            for column in 0..table.schema().columns().len() {
                if column != 0 {
                    preview.push("\t")?;
                }
                match table
                    .cell(row, column)
                    .ok_or(TableRuntimeError::Data(DataError {
                        kind: ErrorKind::CodecDisagreement,
                        origin: None,
                        column: None,
                    }))? {
                    Cell::Text(text) => preview.cell(text)?,
                    Cell::Int(value) => preview.push(&value.to_string())?,
                    Cell::Float(value) => preview.push(&value.to_string())?,
                    Cell::Bool(value) => preview.push(if value { "true" } else { "false" })?,
                }
            }
            preview.push("\n")?;
        }
        preview.push(&format!(
            "Rows: {} (showing {})\n",
            table.len(),
            table.len().min(PREVIEW_ROWS)
        ))?;
        self.output(preview.text.len())?;
        Ok(preview.text)
    }

    /// Pure serialization only. The existing spreadsheet rejection and CSV
    /// rules are unchanged; the writer also respects the remaining budget.
    pub fn encode(
        &mut self,
        value: &TableValue,
        separator: Separator,
    ) -> Result<Vec<u8>, TableRuntimeError> {
        self.encode_bounded(value, separator, usize::MAX)
    }

    pub(crate) fn encode_bounded(
        &mut self,
        value: &TableValue,
        separator: Separator,
        max_bytes: usize,
    ) -> Result<Vec<u8>, TableRuntimeError> {
        self.begin()?;
        self.own(value)?;
        self.work(4 * value.0.size)?;
        let bytes = save_csv_bounded(
            &value.0.table,
            separator,
            self.remaining.output_bytes.min(max_bytes),
        )
        .map_err(|error| {
            if error.kind == ErrorKind::OutputLimit {
                TableRuntimeError::OutputLimit
            } else {
                error.into()
            }
        })?;
        self.output(bytes.len())?;
        Ok(bytes)
    }

    /// Encode the same canonical table as compact UTF-8 JSON. All output
    /// bytes share the budget used by CSV serialization and previews.
    pub fn encode_json(&mut self, value: &TableValue) -> Result<Vec<u8>, TableRuntimeError> {
        self.encode_json_bounded(value, usize::MAX)
    }

    pub(crate) fn encode_json_bounded(
        &mut self,
        value: &TableValue,
        max_bytes: usize,
    ) -> Result<Vec<u8>, TableRuntimeError> {
        self.begin()?;
        self.own(value)?;
        let table = &value.0.table;
        // JSON repeats column names for each row. Account for this bounded
        // traversal as well as values, escaping, punctuation and copies.
        let key_bytes: usize = table.schema().columns().iter().map(|c| c.name.len()).sum();
        self.work(4 * value.0.size + 4 * (table.len() * key_bytes))?;
        let bytes = save_json_bounded(table, self.remaining.output_bytes.min(max_bytes)).map_err(
            |error| {
                if error.kind == JsonErrorKind::OutputLimit {
                    TableRuntimeError::OutputLimit
                } else {
                    error.into()
                }
            },
        )?;
        self.output(bytes.len())?;
        Ok(bytes)
    }
}

struct Preview {
    text: String,
    limit: usize,
}

impl Preview {
    fn push(&mut self, part: &str) -> Result<(), TableRuntimeError> {
        if part.len() > self.limit - self.text.len() {
            return Err(TableRuntimeError::OutputLimit);
        }
        self.text.push_str(part);
        Ok(())
    }

    fn cell(&mut self, text: &str) -> Result<(), TableRuntimeError> {
        self.push("\"")?;
        let mut buffer = [0; 4];
        let mut end = 0;
        for ch in text.chars() {
            if end + ch.len_utf8() > PREVIEW_TEXT_BYTES {
                break;
            }
            end += ch.len_utf8();
            // Escape controls, invisible formatting and quotes. An input
            // newline or tab cannot add a row or a column to the preview.
            for escaped in ch.escape_debug() {
                self.push(escaped.encode_utf8(&mut buffer))?;
            }
        }
        if end < text.len() {
            self.push("…")?;
        }
        self.push("\"")
    }
}
