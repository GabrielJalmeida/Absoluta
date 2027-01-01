//! Closed binary snapshot frame. Driver-free and independent of HTTP/ABS.
//! Readers must run under the process supervisor; this codec does not add
//! deadlines to arbitrary blocking Read/Write implementations.
use crate::FixtureScope;
use crate::snapshot::{MAX_ROWS, ProductRow, SnapshotLimits};
use std::collections::BTreeSet;
use std::io::{self, Read, Write};

const MAGIC: &[u8; 8] = b"ABSPG001";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireError {
    InvalidFrame,
    ScopeMismatch,
    RowLimit,
    NameLimit,
    TotalTextLimit,
    Allocation,
    Io,
}

fn read<const N: usize>(input: &mut impl Read) -> Result<[u8; N], WireError> {
    let mut bytes = [0; N];
    read_exact(input, &mut bytes)?;
    Ok(bytes)
}

fn read_exact(input: &mut impl Read, bytes: &mut [u8]) -> Result<(), WireError> {
    input.read_exact(bytes).map_err(|error| {
        if error.kind() == io::ErrorKind::UnexpectedEof {
            WireError::InvalidFrame
        } else {
            WireError::Io
        }
    })
}

fn write(output: &mut impl Write, bytes: &[u8]) -> Result<(), WireError> {
    output.write_all(bytes).map_err(|_| WireError::Io)
}

struct Validator {
    limits: SnapshotLimits,
    ids: BTreeSet<i64>,
    last: Option<i64>,
    total: usize,
}

impl Validator {
    fn new(count: usize, limits: SnapshotLimits) -> Result<Self, WireError> {
        if count > limits.rows() as usize {
            return Err(WireError::RowLimit);
        }
        Ok(Self {
            limits,
            ids: BTreeSet::new(),
            last: None,
            total: 0,
        })
    }

    /// Validate metadata and remaining budgets before allocating a name.
    fn row(&mut self, id: i64, ordinal: i64, quantity: i64, size: usize) -> Result<(), WireError> {
        if id <= 0
            || quantity < 0
            || !(0..MAX_ROWS as i64).contains(&ordinal)
            || self.last.is_some_and(|last| last >= ordinal)
            || self.ids.contains(&id)
            || size == 0
        {
            return Err(WireError::InvalidFrame);
        }
        if size > self.limits.name_bytes() as usize {
            return Err(WireError::NameLimit);
        }
        let total = self
            .total
            .checked_add(size)
            .ok_or(WireError::TotalTextLimit)?;
        if total > self.limits.total_bytes() as usize {
            return Err(WireError::TotalTextLimit);
        }
        self.total = total;
        self.ids.insert(id);
        self.last = Some(ordinal);
        Ok(())
    }
}

/// Format: 8-byte magic/version, scope u8, count u32 LE, total UTF-8 bytes
/// u32 LE; each row is id/ordinal/quantity i64 LE, name byte count u32 LE,
/// exact UTF-8 bytes. A completed single frame must end at EOF.
/// All rows are checked before emitting the first byte.
pub fn write_snapshot(
    output: &mut impl Write,
    scope: FixtureScope,
    limits: SnapshotLimits,
    rows: &[ProductRow],
) -> Result<(), WireError> {
    let mut validator = Validator::new(rows.len(), limits)?;
    for row in rows {
        validator.row(row.id, row.ordinal, row.quantity, row.name.len())?;
    }
    write(output, MAGIC)?;
    write(output, &[scope.id() as u8])?;
    write(output, &(rows.len() as u32).to_le_bytes())?;
    write(output, &(validator.total as u32).to_le_bytes())?;
    for row in rows {
        write(output, &row.id.to_le_bytes())?;
        write(output, &row.ordinal.to_le_bytes())?;
        write(output, &row.quantity.to_le_bytes())?;
        write(output, &(row.name.len() as u32).to_le_bytes())?;
        write(output, row.name.as_bytes())?;
    }
    output.flush().map_err(|_| WireError::Io)
}

/// Check count and advertised total before allocating the vector; check
/// metadata, per-name and remaining total before each name allocation.
/// Never return a partial result or accept trailing bytes.
pub fn read_snapshot(
    input: &mut impl Read,
    scope: FixtureScope,
    limits: SnapshotLimits,
) -> Result<Vec<ProductRow>, WireError> {
    let rows = read_frame(input, scope, limits)?;
    require_eof(input)?;
    Ok(rows)
}

// Only the closed transaction codec may consume a frame without EOF.
pub(crate) fn read_frame(
    input: &mut impl Read,
    scope: FixtureScope,
    limits: SnapshotLimits,
) -> Result<Vec<ProductRow>, WireError> {
    if &read::<8>(input)? != MAGIC {
        return Err(WireError::InvalidFrame);
    }
    if read::<1>(input)?[0] != scope.id() as u8 {
        return Err(WireError::ScopeMismatch);
    }
    let count = u32::from_le_bytes(read(input)?) as usize;
    let total = u32::from_le_bytes(read(input)?) as usize;
    let mut validator = Validator::new(count, limits)?;
    if total > limits.total_bytes() as usize {
        return Err(WireError::TotalTextLimit);
    }
    if total < count || (count == 0 && total != 0) {
        return Err(WireError::InvalidFrame);
    }
    let mut rows = Vec::new();
    rows.try_reserve_exact(count)
        .map_err(|_| WireError::Allocation)?;
    for _ in 0..count {
        let id = i64::from_le_bytes(read(input)?);
        let ordinal = i64::from_le_bytes(read(input)?);
        let quantity = i64::from_le_bytes(read(input)?);
        let size = u32::from_le_bytes(read(input)?) as usize;
        validator.row(id, ordinal, quantity, size)?;
        if validator.total > total {
            return Err(WireError::InvalidFrame);
        }
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(size)
            .map_err(|_| WireError::Allocation)?;
        bytes.resize(size, 0);
        read_exact(input, &mut bytes)?;
        let name = String::from_utf8(bytes).map_err(|_| WireError::InvalidFrame)?;
        rows.push(ProductRow {
            id,
            ordinal,
            name,
            quantity,
        });
    }
    if validator.total != total {
        return Err(WireError::InvalidFrame);
    }
    Ok(rows)
}

pub(crate) fn require_eof(input: &mut impl Read) -> Result<(), WireError> {
    let mut trailing = [0; 1];
    match input.read_exact(&mut trailing) {
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => Ok(()),
        Err(_) => Err(WireError::Io),
        Ok(()) => Err(WireError::InvalidFrame),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn row(id: i64, ordinal: i64, name: &str, quantity: i64) -> ProductRow {
        ProductRow {
            id,
            ordinal,
            name: name.to_owned(),
            quantity,
        }
    }

    fn frame(rows: &[ProductRow]) -> Vec<u8> {
        let mut bytes = Vec::new();
        write_snapshot(&mut bytes, FixtureScope::A, SnapshotLimits::default(), rows).unwrap();
        bytes
    }

    fn parse(bytes: &[u8], limits: SnapshotLimits) -> Result<Vec<ProductRow>, WireError> {
        read_snapshot(&mut Cursor::new(bytes), FixtureScope::A, limits)
    }

    #[test]
    fn exact_roundtrip_and_empty() {
        let rows = vec![
            row(i64::MAX, 2, "  ação\0🚀  ", i64::MAX),
            row(2, 9, " ", 0),
        ];
        assert_eq!(
            parse(&frame(&rows), SnapshotLimits::default()).unwrap(),
            rows
        );
        assert!(
            parse(&frame(&[]), SnapshotLimits::new(0, 0, 0))
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn header_rejects_version_scope_count_total_without_payload() {
        let mut bytes = frame(&[]);
        bytes[0] = 0;
        assert_eq!(
            parse(&bytes, SnapshotLimits::default()),
            Err(WireError::InvalidFrame)
        );
        bytes = frame(&[]);
        bytes[8] = 2;
        assert_eq!(
            parse(&bytes, SnapshotLimits::default()),
            Err(WireError::ScopeMismatch)
        );
        bytes = frame(&[]);
        bytes[9..13].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(
            parse(&bytes, SnapshotLimits::default()),
            Err(WireError::RowLimit)
        );
        bytes = frame(&[]);
        bytes[13..17].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(
            parse(&bytes, SnapshotLimits::default()),
            Err(WireError::TotalTextLimit)
        );
    }

    #[test]
    fn row_bounds_precede_payload_allocation_or_read() {
        let mut bytes = frame(&[row(1, 0, "é", 0)]);
        bytes.truncate(45);
        bytes[41..45].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(
            parse(&bytes, SnapshotLimits::default()),
            Err(WireError::NameLimit)
        );
        bytes[41..45].copy_from_slice(&3_u32.to_le_bytes());
        assert_eq!(
            parse(&bytes, SnapshotLimits::new(1, 3, 2)),
            Err(WireError::TotalTextLimit)
        );
        assert_eq!(
            parse(&bytes, SnapshotLimits::new(1, 3, 3)),
            Err(WireError::InvalidFrame)
        );
    }

    #[test]
    fn rejects_truncation_trailing_and_corrupt_utf8() {
        let bytes = frame(&[row(1, 2, "é", 5)]);
        for i in 0..bytes.len() {
            assert_eq!(
                parse(&bytes[..i], SnapshotLimits::default()),
                Err(WireError::InvalidFrame)
            );
        }
        let mut extra = bytes.clone();
        extra.push(9);
        assert_eq!(
            parse(&extra, SnapshotLimits::default()),
            Err(WireError::InvalidFrame)
        );
        let mut bad = bytes;
        bad[45] = 0xff;
        assert_eq!(
            parse(&bad, SnapshotLimits::default()),
            Err(WireError::InvalidFrame)
        );
    }

    #[test]
    fn writer_rejects_invalid_and_limits_before_first_byte() {
        let cases = [
            (vec![row(0, 0, "a", 1)], WireError::InvalidFrame),
            (vec![row(1, 0, "", 1)], WireError::InvalidFrame),
            (vec![row(1, 0, "a", -1)], WireError::InvalidFrame),
            (vec![row(1, 1000, "a", 1)], WireError::InvalidFrame),
            (
                vec![row(1, 2, "a", 1), row(2, 1, "b", 1)],
                WireError::InvalidFrame,
            ),
            (
                vec![row(1, 0, "a", 1), row(1, 1, "b", 1)],
                WireError::InvalidFrame,
            ),
            (vec![row(1, 0, "abc", 1)], WireError::NameLimit),
            (
                vec![row(1, 0, "ab", 1), row(2, 1, "ab", 1)],
                WireError::TotalTextLimit,
            ),
            (
                vec![row(1, 0, "a", 1), row(2, 1, "b", 1), row(3, 2, "c", 1)],
                WireError::RowLimit,
            ),
        ];
        for (rows, expected) in cases {
            let mut bytes = Vec::new();
            assert_eq!(
                write_snapshot(
                    &mut bytes,
                    FixtureScope::A,
                    SnapshotLimits::new(2, 2, 3),
                    &rows
                ),
                Err(expected)
            );
            assert!(bytes.is_empty());
        }
    }

    #[test]
    fn reader_rechecks_metadata_and_total() {
        let mut bytes = frame(&[row(1, 0, "a", 1), row(2, 1, "b", 2)]);
        bytes[46..54].copy_from_slice(&1_i64.to_le_bytes());
        assert_eq!(
            parse(&bytes, SnapshotLimits::default()),
            Err(WireError::InvalidFrame)
        );
        let mut bytes = frame(&[row(1, 0, "a", 1)]);
        bytes[13..17].copy_from_slice(&2_u32.to_le_bytes());
        assert_eq!(
            parse(&bytes, SnapshotLimits::default()),
            Err(WireError::InvalidFrame)
        );
    }

    #[test]
    fn read_and_write_enforce_exact_budget() {
        let rows = vec![row(1, 0, "é", 1), row(2, 1, "a", 1)];
        let bytes = frame(&rows);
        assert_eq!(parse(&bytes, SnapshotLimits::new(2, 2, 3)).unwrap(), rows);
        assert_eq!(
            parse(&bytes, SnapshotLimits::new(1, 2, 3)),
            Err(WireError::RowLimit)
        );
        assert_eq!(
            parse(&bytes, SnapshotLimits::new(2, 1, 3)),
            Err(WireError::NameLimit)
        );
        assert_eq!(
            parse(&bytes, SnapshotLimits::new(2, 2, 2)),
            Err(WireError::TotalTextLimit)
        );
    }
}
