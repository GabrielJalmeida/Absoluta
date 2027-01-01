//! Driver-free storage DTO and ceilings for the disposable fixture.
//! A row is not a checked domain model. All consumers must revalidate it.
use std::fmt;

pub const MAX_ROWS: usize = 1000;
pub const MAX_NAME_BYTES: usize = 1024 * 1024;
pub const MAX_TOTAL_BYTES: usize = 8 * 1024 * 1024;

/// Conservative fixture ceilings. Trusted callers can only tighten them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnapshotLimits {
    rows: i64,
    name_bytes: i64,
    total_bytes: i64,
}

impl SnapshotLimits {
    pub fn new(rows: usize, name_bytes: usize, total_bytes: usize) -> Self {
        Self {
            rows: rows.min(MAX_ROWS) as i64,
            name_bytes: name_bytes.min(MAX_NAME_BYTES) as i64,
            total_bytes: total_bytes.min(MAX_TOTAL_BYTES) as i64,
        }
    }

    pub fn rows(self) -> i64 {
        self.rows
    }

    pub fn name_bytes(self) -> i64 {
        self.name_bytes
    }

    pub fn total_bytes(self) -> i64 {
        self.total_bytes
    }
}

impl Default for SnapshotLimits {
    fn default() -> Self {
        Self::new(MAX_ROWS, MAX_NAME_BYTES, MAX_TOTAL_BYTES)
    }
}

/// Exact storage DTO. The ordinal is storage metadata, not a model field.
#[derive(PartialEq, Eq)]
pub struct ProductRow {
    pub id: i64,
    pub ordinal: i64,
    pub name: String,
    pub quantity: i64,
}

impl fmt::Debug for ProductRow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProductRow").finish_non_exhaustive()
    }
}
