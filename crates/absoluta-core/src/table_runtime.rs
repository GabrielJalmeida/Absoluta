//! Pure table runtime, deliberately disconnected from script effects.
//! Trusted callers supply bytes; no paths, file handles, or grants enter here.

use crate::syntax::DocumentView;
use crate::table::{
    Cell, DataError, ErrorKind, JsonError, JsonErrorKind, MAX_CELLS, MAX_COLUMNS, MAX_INPUT_BYTES,
    MAX_NAME_BYTES, MAX_ROWS, PreviewKind, Schema, Separator, Table, TablePreview, WorkbookPreview,
    XlsxError, declared_expansion, inspect_csv, inspect_json, inspect_xlsx, read_csv, read_json,
    read_xlsx, save_csv_bounded, save_json_bounded,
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
    InvalidDocumentView,
    Ai(crate::ai::runtime::Failure),
    Data(DataError),
    Json(JsonError),
    Xlsx(XlsxError),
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

impl From<XlsxError> for TableRuntimeError {
    fn from(error: XlsxError) -> Self {
        Self::Xlsx(error)
    }
}

impl fmt::Display for TableRuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Data(error) => fmt::Display::fmt(error, f),
            Self::Json(error) => fmt::Display::fmt(error, f),
            Self::Xlsx(error) => fmt::Display::fmt(error, f),
            Self::Ai(error) => fmt::Display::fmt(error, f),
            other => write!(f, "{other:?}"),
        }
    }
}

impl std::error::Error for TableRuntimeError {}

// Immutable inspection backing; no typed table operations can consume it.
enum DocumentData {
    Table(TablePreview),
    Workbook(WorkbookPreview),
}

struct DocumentStorage {
    owner: Arc<()>,
    data: DocumentData,
    // Conservative logical cost for bounded rendering.
    size: usize,
}

pub struct DocumentValue(Arc<DocumentStorage>);

impl PartialEq for DocumentValue {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
impl Eq for DocumentValue {}

impl fmt::Debug for DocumentValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DocumentValue(..)")
    }
}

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

    /// Reserve logical cost before any DEFLATE/XML processing. The verified
    /// ZIP envelope bounds expansion; metadata never substitutes for actual
    /// decompressed length, CRC or the codec's own cell and event limits.
    pub fn decode_xlsx(
        &mut self,
        input: &[u8],
        sheet: &str,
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
        // Bound the framing check before it runs. It does not decompress.
        self.work(input.len())?;
        let expanded = declared_expansion(input)?;

        let width = schema.columns().len();
        // A real row requires at least the literal "<row" in its XML.
        // Using four bytes is a conservative upper bound, not a row count.
        let rows = (expanded / 4).min(MAX_ROWS).min(MAX_CELLS / width);
        // Shared strings can be referenced repeatedly. Reserve the codec's
        // full independent 1 MiB copied-text ceiling, not the ZIP byte count.
        let reservation = estimate(&schema, rows, MIB);
        // Retained XML + decoded XML resources + logical shared-string metadata
        // (each physical entry requires bytes) + intermediate row storage.
        // This is deliberately conservative logical accounting, not RSS.
        let scratch = 2 * expanded + 32 * (expanded / 2).min(MAX_CELLS) + reservation;
        self.work(8 * expanded + 4 * reservation + scratch)?;
        self.materialize(reservation + scratch)?;
        Ok(self.wrap(read_xlsx(input, sheet, schema)?))
    }

    // The sample is bounded independently of input length. Account for
    // headers, observed categories, row/cell metadata and UTF-8 prefixes.
    const DOCUMENT_RESERVATION: usize = 1024
        + MAX_COLUMNS * (128 + MAX_NAME_BYTES)
        + PREVIEW_ROWS * (32 + MAX_COLUMNS * (64 + PREVIEW_TEXT_BYTES))
        + 32 * (64 + MAX_NAME_BYTES);

    fn inspect_input(&mut self, input: &[u8]) -> Result<(), TableRuntimeError> {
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
        Ok(())
    }

    fn document(&self, data: DocumentData) -> DocumentValue {
        // No payload copies: codecs transfer their bounded previews.
        fn measure_preview(table: &TablePreview) -> usize {
            256 + table
                .columns
                .iter()
                .map(|c| 128 + c.name.len())
                .sum::<usize>()
                + table
                    .rows
                    .iter()
                    .map(|row| 32 + row.iter().map(|c| 64 + c.text.len()).sum::<usize>())
                    .sum::<usize>()
        }
        let size = match &data {
            DocumentData::Table(table) => measure_preview(table),
            DocumentData::Workbook(book) => {
                256 + book
                    .sheets
                    .iter()
                    .map(|name| 64 + name.len())
                    .sum::<usize>()
                    + book.table.as_ref().map_or(0, measure_preview)
            }
        };
        DocumentValue(Arc::new(DocumentStorage {
            owner: Arc::clone(&self.owner),
            data,
            size,
        }))
    }

    pub(crate) fn inspect_csv(
        &mut self,
        input: &[u8],
        separator: Separator,
    ) -> Result<DocumentValue, TableRuntimeError> {
        self.inspect_input(input)?;
        // Scanner origins, temporary records and bounded sample.
        self.materialize(Self::DOCUMENT_RESERVATION + 3 * input.len() + 32 * MAX_ROWS)?;
        self.work(8 * input.len() + Self::DOCUMENT_RESERVATION)?;
        Ok(self.document(DocumentData::Table(inspect_csv(input, separator)?)))
    }

    pub(crate) fn inspect_json(
        &mut self,
        input: &[u8],
    ) -> Result<DocumentValue, TableRuntimeError> {
        self.inspect_input(input)?;
        // Key equality and duplicate checks are bounded by 128 fields.
        self.materialize(Self::DOCUMENT_RESERVATION + 4 * input.len() + 32 * MAX_ROWS)?;
        self.work(64 * input.len() + Self::DOCUMENT_RESERVATION)?;
        Ok(self.document(DocumentData::Table(inspect_json(input)?)))
    }

    pub(crate) fn inspect_xlsx(
        &mut self,
        input: &[u8],
        sheet: Option<&str>,
    ) -> Result<DocumentValue, TableRuntimeError> {
        self.inspect_input(input)?;
        let expanded = declared_expansion(input)?;
        let scratch = 2 * expanded + 32 * (expanded / 2).min(MAX_CELLS) + MIB;
        self.materialize(Self::DOCUMENT_RESERVATION + scratch)?;
        self.work(8 * expanded + scratch + Self::DOCUMENT_RESERVATION)?;
        Ok(self.document(DocumentData::Workbook(inspect_xlsx(input, sheet)?)))
    }

    pub(crate) fn share_document(
        &mut self,
        value: &DocumentValue,
    ) -> Result<DocumentValue, TableRuntimeError> {
        self.begin()?;
        if !Arc::ptr_eq(&self.owner, &value.0.owner) {
            return Err(TableRuntimeError::ForeignValue);
        }
        self.work(1)?;
        self.materialize(32)?;
        Ok(DocumentValue(Arc::clone(&value.0)))
    }

    pub(crate) fn show_document(
        &mut self,
        value: &DocumentValue,
        view: DocumentView,
        max_bytes: usize,
    ) -> Result<String, TableRuntimeError> {
        self.begin()?;
        if !Arc::ptr_eq(&self.owner, &value.0.owner) {
            return Err(TableRuntimeError::ForeignValue);
        }
        self.work(4 * value.0.size)?;
        let mut preview = Preview {
            text: String::new(),
            limit: self.remaining.output_bytes.min(max_bytes),
        };
        match (&value.0.data, view) {
            (DocumentData::Workbook(book), DocumentView::Sheets) => {
                preview.names(book.sheets.iter().map(String::as_str))?;
            }
            (DocumentData::Workbook(book), DocumentView::Preview) if book.table.is_none() => {
                preview.names(book.sheets.iter().map(String::as_str))?;
            }
            (data, view) => {
                let table = match data {
                    DocumentData::Table(table) => Some(table),
                    DocumentData::Workbook(book) => book.table.as_ref(),
                }
                .ok_or(TableRuntimeError::InvalidDocumentView)?;
                match view {
                    DocumentView::Columns => {
                        preview.names(table.columns.iter().map(|c| c.name.as_str()))?
                    }
                    DocumentView::Preview => preview.document_table(table)?,
                    DocumentView::Sheets => return Err(TableRuntimeError::InvalidDocumentView),
                }
            }
        }
        self.output(preview.text.len())?;
        Ok(preview.text)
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
                worksheet_row: None,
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

    /// Explicit replay only. Reserve table-runtime work and storage in
    /// addition to the AI engine's independent cumulative budgets.
    pub(crate) fn classify_replay(
        &mut self,
        value: &TableValue,
        plan: &crate::ai::CheckedClassify,
        expected: &Schema,
        session: &mut crate::ai::runtime::Session<crate::ai::runtime::ReplayProvider>,
    ) -> Result<TableValue, TableRuntimeError> {
        self.begin()?;
        self.own(value)?;
        if !crate::ai::matches_checked_schema(value.schema(), plan, expected) {
            return Err(DataError {
                kind: ErrorKind::CodecDisagreement,
                origin: None,
                worksheet_row: None,
                column: None,
            }
            .into());
        }
        let extra = &expected.columns()[value.schema().columns().len()..];
        let category_bytes = plan
            .options
            .categories
            .iter()
            .map(String::len)
            .max()
            .unwrap_or(0);
        let size = value.0.size
            + extra.iter().map(|c| 128 + c.name.len()).sum::<usize>()
            + value.0.table.len() * (3 * 32 + category_bytes + 32);
        // Include bounded response decoding/comparison and the complete copy.
        // Logical work only; no claim about CPU or token consumption.
        let calls = value
            .0
            .table
            .len()
            .min(crate::ai::runtime::Limits::default().calls);
        self.work(4 * size + calls * 4096)?;
        self.materialize(size)?;
        let table = session
            .classify(&value.0.table, &plan.options)
            .map_err(TableRuntimeError::Ai)?;
        if table.schema() != expected {
            return Err(DataError {
                kind: ErrorKind::CodecDisagreement,
                origin: None,
                worksheet_row: None,
                column: None,
            }
            .into());
        }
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
                        worksheet_row: None,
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

    fn quoted(&mut self, text: &str, truncated: bool) -> Result<(), TableRuntimeError> {
        self.push("\"")?;
        let mut buffer = [0; 4];
        for ch in text.chars() {
            for escaped in ch.escape_debug() {
                self.push(escaped.encode_utf8(&mut buffer))?;
            }
        }
        self.push("\"")?;
        if truncated {
            self.push("…")?;
        }
        Ok(())
    }

    fn names<'a>(&mut self, names: impl Iterator<Item = &'a str>) -> Result<(), TableRuntimeError> {
        self.push("[")?;
        for (i, name) in names.enumerate() {
            if i != 0 {
                self.push(", ")?;
            }
            self.quoted(name, false)?;
        }
        self.push("]\n")
    }

    fn document_table(&mut self, table: &TablePreview) -> Result<(), TableRuntimeError> {
        if !table.columns.is_empty() {
            for (i, column) in table.columns.iter().enumerate() {
                if i != 0 {
                    self.push("\t")?;
                }
                self.quoted(&column.name, false)?;
            }
            self.push("\n")?;
        }
        for row in &table.rows {
            for (i, cell) in row.iter().enumerate() {
                if i != 0 {
                    self.push("\t")?;
                }
                match cell.kind {
                    PreviewKind::Raw | PreviewKind::Text => {
                        self.quoted(&cell.text, cell.truncated)?
                    }
                    PreviewKind::Bool | PreviewKind::Null | PreviewKind::Number => {
                        if cell
                            .text
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
                        {
                            self.push(&cell.text)?;
                            if cell.truncated {
                                self.push("…")?;
                            }
                        } else {
                            self.quoted(&cell.text, cell.truncated)?;
                        }
                    }
                }
            }
            self.push("\n")?;
        }
        self.push(&format!(
            "Rows: {} (showing {})\n",
            table.total_rows,
            table.rows.len()
        ))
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
