//! Fixed, scoped PostgreSQL snapshot read. This is a host-only DTO, not a
//! checked Absoluta model or a business dispatch endpoint.
use crate::schema::{SchemaError, begin_application_read, verify_application_transaction};
use absoluta_postgres_port::FixtureScope;
use postgres::{Client, Row, Transaction};
use std::collections::BTreeSet;

const READ_PRODUCT_SNAPSHOT: &str = include_str!("../queries/read_product_snapshot.sql");
const MAX_ROWS: usize = 1000;
const MAX_NAME_BYTES: usize = 1024 * 1024;
const MAX_TOTAL_BYTES: usize = 8 * 1024 * 1024;

/// Conservative fixture ceilings (domain capacity and default Core text
/// budgets). A trusted caller can only tighten these ceilings.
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
}

impl Default for SnapshotLimits {
    fn default() -> Self {
        Self::new(MAX_ROWS, MAX_NAME_BYTES, MAX_TOTAL_BYTES)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapshotError {
    Schema(SchemaError),
    Unavailable,
    RowLimit,
    NameLimit,
    TotalTextLimit,
    InvalidData,
}

/// Exact storage DTO. The ordinal is storage metadata, not a model field.
#[derive(Debug, PartialEq, Eq)]
pub struct ProductRow {
    pub id: i64,
    pub ordinal: i64,
    pub name: String,
    pub quantity: i64,
}

#[derive(Debug, PartialEq, Eq)]
struct Header {
    count: i64,
    total: i64,
    max: i64,
}

impl Header {
    fn from_row(row: &Row) -> Result<Self, SnapshotError> {
        Ok(Self {
            count: field(row, 0)?,
            total: field(row, 1)?,
            max: field(row, 2)?,
        })
    }

    fn rejected(&self, limits: SnapshotLimits) -> Result<Option<SnapshotError>, SnapshotError> {
        if !(0..=1001).contains(&self.count)
            || self.total < 0
            || self.max < 0
            || self.max > self.total
            || self.total < self.count
            || (self.count == 0 && self.total != 0)
            || (self.count > 0 && self.max == 0)
        {
            return Err(SnapshotError::InvalidData);
        }
        Ok(if self.count > limits.rows {
            Some(SnapshotError::RowLimit)
        } else if self.max > limits.name_bytes {
            Some(SnapshotError::NameLimit)
        } else if self.total > limits.total_bytes {
            Some(SnapshotError::TotalTextLimit)
        } else {
            None
        })
    }
}

fn field<T: postgres::types::FromSqlOwned>(row: &Row, index: usize) -> Result<T, SnapshotError> {
    row.try_get(index).map_err(|_| SnapshotError::InvalidData)
}

struct Decoder {
    ids: BTreeSet<i64>,
    rows: Vec<ProductRow>,
    total: i64,
    max: i64,
    limits: SnapshotLimits,
}

impl Decoder {
    fn new(limits: SnapshotLimits) -> Self {
        Self {
            ids: BTreeSet::new(),
            rows: Vec::new(),
            total: 0,
            max: 0,
            limits,
        }
    }

    fn push(
        &mut self,
        id: i64,
        ordinal: i64,
        quantity: i64,
        bytes: Vec<u8>,
    ) -> Result<(), SnapshotError> {
        if self.rows.len() as i64 >= self.limits.rows {
            return Err(SnapshotError::RowLimit);
        }
        if id <= 0
            || quantity < 0
            || !(0..1000).contains(&ordinal)
            || self.rows.last().is_some_and(|row| row.ordinal >= ordinal)
            || self.ids.contains(&id)
            || bytes.is_empty()
        {
            return Err(SnapshotError::InvalidData);
        }
        let size = i64::try_from(bytes.len()).map_err(|_| SnapshotError::NameLimit)?;
        if size > self.limits.name_bytes {
            return Err(SnapshotError::NameLimit);
        }
        let total = self
            .total
            .checked_add(size)
            .ok_or(SnapshotError::TotalTextLimit)?;
        if total > self.limits.total_bytes {
            return Err(SnapshotError::TotalTextLimit);
        }
        let name = String::from_utf8(bytes).map_err(|_| SnapshotError::InvalidData)?;
        self.total = total;
        self.max = self.max.max(size);
        self.ids.insert(id);
        self.rows.push(ProductRow {
            id,
            ordinal,
            name,
            quantity,
        });
        Ok(())
    }

    fn finish(self, header: &Header) -> Result<Vec<ProductRow>, SnapshotError> {
        if self.rows.len() as i64 != header.count
            || self.total != header.total
            || self.max != header.max
        {
            return Err(SnapshotError::InvalidData);
        }
        Ok(self.rows)
    }
}

fn query_snapshot(
    tx: &mut Transaction<'_>,
    scope: FixtureScope,
    limits: SnapshotLimits,
) -> Result<Vec<ProductRow>, SnapshotError> {
    let rows = tx
        .query(
            READ_PRODUCT_SNAPSHOT,
            &[
                &scope.id(),
                &limits.rows,
                &limits.name_bytes,
                &limits.total_bytes,
            ],
        )
        .map_err(|_| SnapshotError::Unavailable)?;
    let header = Header::from_row(rows.first().ok_or(SnapshotError::InvalidData)?)?;
    let rejection = header.rejected(limits)?;
    if rejection.is_some() || header.count == 0 {
        // Empty or over-budget results MUST be one metadata-only row, not
        // partially returned products. Verify this before reporting a limit.
        let [row] = rows.as_slice() else {
            return Err(SnapshotError::InvalidData);
        };
        if field::<Option<i64>>(row, 3)?.is_some()
            || field::<Option<i64>>(row, 4)?.is_some()
            || field::<Option<i64>>(row, 5)?.is_some()
            || field::<Option<Vec<u8>>>(row, 6)?.is_some()
        {
            return Err(SnapshotError::InvalidData);
        }
        return match rejection {
            Some(error) => Err(error),
            None => Ok(Vec::new()),
        };
    }
    if rows.len() as i64 != header.count {
        return Err(SnapshotError::InvalidData);
    }
    let mut decoder = Decoder::new(limits);
    for row in &rows {
        if Header::from_row(row)? != header {
            return Err(SnapshotError::InvalidData);
        }
        decoder.push(
            field(row, 3)?,
            field(row, 4)?,
            field(row, 5)?,
            field(row, 6)?,
        )?;
    }
    decoder.finish(&header)
}

/// Read the fixture with bounded materialization, exact UTF-8 and BIGINT
/// mapping. Schema checks, the shared migration lock and the query share the
/// same read-only transaction. No retry, write or domain execution.
pub fn read_snapshot(
    db: &mut Client,
    scope: FixtureScope,
    limits: SnapshotLimits,
) -> Result<Vec<ProductRow>, SnapshotError> {
    let mut tx = begin_application_read(db).map_err(SnapshotError::Schema)?;
    let result = verify_application_transaction(&mut tx, scope)
        .map_err(SnapshotError::Schema)
        .and_then(|()| query_snapshot(&mut tx, scope, limits));
    match result {
        Ok(snapshot) => {
            tx.commit().map_err(|_| SnapshotError::Unavailable)?;
            Ok(snapshot)
        }
        Err(error) => {
            tx.rollback().map_err(|_| SnapshotError::Unavailable)?;
            Err(error)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_are_tightening_only() {
        assert_eq!(
            SnapshotLimits::new(usize::MAX, usize::MAX, usize::MAX),
            SnapshotLimits::default()
        );
        assert_eq!(SnapshotLimits::new(0, 0, 0).rows, 0);
    }

    #[test]
    fn header_rejects_rows_name_total_and_inconsistent_metadata() {
        let limits = SnapshotLimits::new(2, 4, 6);
        for (header, expected) in [
            (
                Header {
                    count: 3,
                    total: 3,
                    max: 1,
                },
                Some(SnapshotError::RowLimit),
            ),
            (
                Header {
                    count: 1,
                    total: 5,
                    max: 5,
                },
                Some(SnapshotError::NameLimit),
            ),
            (
                Header {
                    count: 2,
                    total: 8,
                    max: 4,
                },
                Some(SnapshotError::TotalTextLimit),
            ),
            (
                Header {
                    count: 2,
                    total: 6,
                    max: 4,
                },
                None,
            ),
        ] {
            assert_eq!(header.rejected(limits), Ok(expected));
        }
        assert_eq!(
            Header {
                count: 0,
                total: 1,
                max: 1
            }
            .rejected(limits),
            Err(SnapshotError::InvalidData)
        );
        assert_eq!(
            Header {
                count: 1,
                total: 0,
                max: 0
            }
            .rejected(limits),
            Err(SnapshotError::InvalidData)
        );
    }

    #[test]
    fn decoder_accepts_exact_64_bit_and_utf8_without_normalization() {
        let mut decoder = Decoder::new(SnapshotLimits::default());
        let name = "  ação\0🚀  ";
        decoder
            .push(i64::MAX, 12, i64::MAX, name.as_bytes().to_vec())
            .unwrap();
        let size = name.len() as i64;
        let rows = decoder
            .finish(&Header {
                count: 1,
                total: size,
                max: size,
            })
            .unwrap();
        assert_eq!(
            rows,
            vec![ProductRow {
                id: i64::MAX,
                ordinal: 12,
                name: name.to_owned(),
                quantity: i64::MAX
            }]
        );
    }

    #[test]
    fn decoder_rejects_invalid_utf8_invariants_order_and_duplicate_ids() {
        let mut decoder = Decoder::new(SnapshotLimits::default());
        decoder.push(1, 10, 0, b"a".to_vec()).unwrap();
        for (id, ordinal, quantity, bytes) in [
            (0, 11, 0, b"a".to_vec()),
            (2, 1000, 0, b"a".to_vec()),
            (2, 11, -1, b"a".to_vec()),
            (2, 11, 0, Vec::new()),
            (2, 11, 0, vec![0xff]),
            (2, 10, 0, b"a".to_vec()),
            (1, 11, 0, b"a".to_vec()),
        ] {
            assert_eq!(
                decoder.push(id, ordinal, quantity, bytes),
                Err(SnapshotError::InvalidData)
            );
        }
        assert_eq!(decoder.rows.len(), 1);
    }

    #[test]
    fn decoder_rechecks_limits_and_exact_header() {
        let mut decoder = Decoder::new(SnapshotLimits::new(2, 3, 4));
        assert_eq!(
            decoder.push(1, 0, 0, b"four".to_vec()),
            Err(SnapshotError::NameLimit)
        );
        decoder.push(1, 0, 0, b"abc".to_vec()).unwrap();
        assert_eq!(
            decoder.push(2, 1, 0, b"ab".to_vec()),
            Err(SnapshotError::TotalTextLimit)
        );
        decoder.push(2, 1, 0, b"d".to_vec()).unwrap();
        assert_eq!(
            decoder.push(3, 2, 0, b"e".to_vec()),
            Err(SnapshotError::RowLimit)
        );
        assert_eq!(
            decoder.finish(&Header {
                count: 2,
                total: 4,
                max: 2
            }),
            Err(SnapshotError::InvalidData)
        );
    }
}
