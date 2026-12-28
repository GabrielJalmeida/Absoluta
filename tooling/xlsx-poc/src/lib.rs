//! Isolated experiment: bounded package inspection and typed decoding in memory.
//! Never extracts or opens files, follows host paths, or executes workbook content.
#![forbid(unsafe_code)]

// Performance diagnostics exist only in the isolated codec's unit-test
// build. In ordinary builds this macro expands to the original expression.
#[cfg(test)]
macro_rules! profile_step {
    ($phase:ident, $value:expr) => {
        $crate::profiling::measure($crate::profiling::Phase::$phase, || $value)
    };
}
#[cfg(not(test))]
macro_rules! profile_step {
    ($phase:ident, $value:expr) => {
        $value
    };
}

#[cfg(test)]
mod profiling;

mod decode;
mod envelope;
mod physical;
mod xml;
pub use decode::{
    Column, DecodeError, DecodeErrorKind, DecodedTable, PreviewCell, PreviewColumn, PreviewKind,
    Scalar, ScalarType, SheetPreview, WorkbookPreview, inspect_workbook, read_table,
};

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read};

use envelope::{Part, read_envelope};
use zip::ZipArchive;

pub const MAX_INPUT: usize = 1024 * 1024;
pub const MAX_PART: usize = 2 * 1024 * 1024;
pub const MAX_EXPANDED: usize = 8 * 1024 * 1024;
pub const MAX_PARTS: usize = 128;
pub const MAX_SHEETS: usize = 32;
pub const MAX_DEPTH: usize = 64;
pub const MAX_EVENTS: usize = 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuardError {
    InputLimit,
    PartLimit,
    ExpandedLimit,
    PartCount,
    SheetCount,
    XmlDepth,
    XmlEvents,
    XmlAttributes,
    InvalidZip,
    UnsupportedZip,
    DuplicatePart,
    UnsupportedPart,
    MissingPart,
    InvalidXml,
    UnsupportedXml,
    InvalidRelationship,
    InvalidManifest,
    Formula,
}

impl std::fmt::Display for GuardError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Fixed codes, never reflect paths, XML text, cell values or dependency errors.
        write!(f, "{self:?}")
    }
}

impl std::error::Error for GuardError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inspection {
    pub parts: usize,
    pub expanded_bytes: usize,
    pub xml_events: usize,
    pub sheets: usize,
}

#[derive(Clone, Copy)]
struct Limits {
    input: usize,
    part: usize,
    expanded: usize,
    parts: usize,
    sheets: usize,
    depth: usize,
    events: usize,
}

const LIMITS: Limits = Limits {
    input: MAX_INPUT,
    part: MAX_PART,
    expanded: MAX_EXPANDED,
    parts: MAX_PARTS,
    sheets: MAX_SHEETS,
    depth: MAX_DEPTH,
    events: MAX_EVENTS,
};

/// Validate bounded ZIP framing and return the declared expansion solely for
/// reserving a caller's resource budget. Not proof of decoded length, CRC,
/// XML validity, or successful decompression. read_table revalidates all of it.
pub fn declared_expansion(bytes: &[u8]) -> Result<usize, GuardError> {
    let parts = read_envelope(bytes, LIMITS)?;
    // read_envelope already checked the aggregate against MAX_EXPANDED.
    Ok(parts.iter().map(|part| part.size).sum())
}

/// Inspect a bounded, in-memory ZIP32 subset of XLSX. No caller can raise the limits.
/// Success permits only the next isolated experiment, not real filesystem access.
pub fn inspect(bytes: &[u8]) -> Result<Inspection, GuardError> {
    inspect_with_limits(bytes, LIMITS)
}

fn inspect_with_limits(bytes: &[u8], limits: Limits) -> Result<Inspection, GuardError> {
    scan_package(bytes, limits, false).map(|package| package.stats)
}

/// The decoder gets exactly the immutable XML bytes consumed by the guard.
/// inspect() still discards each part immediately; only decode retains them,
/// under the already checked total decompressed limit.
struct GuardedPackage {
    stats: Inspection,
    parts: BTreeMap<String, Vec<u8>>,
    sheets: BTreeMap<String, String>,
}

fn scan_package(bytes: &[u8], limits: Limits, retain: bool) -> Result<GuardedPackage, GuardError> {
    let parts = profile_step!(Envelope, read_envelope(bytes, limits))?;
    let names: BTreeSet<&str> = parts.iter().map(|part| part.name).collect();
    for required in [
        "[Content_Types].xml",
        "_rels/.rels",
        "xl/workbook.xml",
        "xl/_rels/workbook.xml.rels",
    ] {
        if !names.contains(required) {
            return Err(GuardError::MissingPart);
        }
    }
    let sheet_parts = parts.iter().filter(|p| is_sheet(p.name)).count();
    if sheet_parts == 0 {
        return Err(GuardError::MissingPart);
    }
    if sheet_parts > limits.sheets {
        return Err(GuardError::SheetCount);
    }

    let mut archive = profile_step!(ZipIndex, ZipArchive::new(Cursor::new(bytes)))
        .map_err(|_| GuardError::InvalidZip)?;
    if archive.len() != parts.len() {
        return Err(GuardError::InvalidZip);
    }
    profile_step!(ZipIndex, archive.validate_header_consistency())
        .map_err(|_| GuardError::InvalidZip)?;

    let mut expanded = 0;
    let mut events = 0;
    let mut graph = xml::Graph::default();
    let mut retained = BTreeMap::new();
    for (index, part) in parts.iter().enumerate() {
        {
            // Inspect the raw entry metadata, without constructing a second decoder.
            let entry = archive
                .by_index_raw(index)
                .map_err(|_| GuardError::InvalidZip)?;
            if entry.name_raw() != part.name.as_bytes()
                || entry.size() != part.size as u64
                || entry.compressed_size() != part.compressed.len() as u64
                || entry.crc32() != part.crc
            {
                return Err(GuardError::InvalidZip);
            }
        }
        let data = profile_step!(Physical, physical::read_part(part, &mut expanded, limits))?;
        profile_step!(
            XmlGuard,
            xml::inspect_part(part.name, &data, &names, &mut graph, &mut events, limits)
        )?;
        if retain {
            retained.insert(part.name.to_owned(), data);
        }
    }
    profile_step!(Graph, graph.finish(&names, sheet_parts))?;
    let sheets = profile_step!(Graph, graph.sheet_paths())?;

    Ok(GuardedPackage {
        stats: Inspection {
            parts: parts.len(),
            expanded_bytes: expanded,
            xml_events: events,
            sheets: sheet_parts,
        },
        parts: retained,
        sheets,
    })
}

fn read_bounded(
    reader: &mut impl Read,
    part: &Part<'_>,
    expanded: &mut usize,
    limits: Limits,
) -> Result<Vec<u8>, GuardError> {
    // Capacity is bounded by a checked metadata value. Actual output is charged too.
    let mut out = Vec::with_capacity(part.size);
    let mut buffer = [0_u8; 8192];
    loop {
        // Read at most the remaining allowance + one byte to detect overflow.
        let room = physical::remaining(part, out.len(), *expanded, limits);
        let amount = buffer.len().min(room.saturating_add(1));
        let n = reader
            .read(&mut buffer[..amount])
            .map_err(|_| GuardError::InvalidZip)?;
        if n == 0 {
            break;
        }
        physical::append(part, &mut out, expanded, limits, &buffer[..n])?;
    }
    // Verify the declared length; physical::read_part verifies the CRC.
    if out.len() != part.size {
        return Err(GuardError::InvalidZip);
    }
    Ok(out)
}

fn is_sheet(name: &str) -> bool {
    let Some(number) = name
        .strip_prefix("xl/worksheets/sheet")
        .and_then(|s| s.strip_suffix(".xml"))
    else {
        return false;
    };
    !number.starts_with('0')
        && !number.is_empty()
        && number.bytes().all(|b| b.is_ascii_digit())
        && number.parse::<u32>().is_ok()
}

fn is_supported_part(name: &str) -> bool {
    matches!(
        name,
        "[Content_Types].xml"
            | "_rels/.rels"
            | "xl/workbook.xml"
            | "xl/_rels/workbook.xml.rels"
            | "xl/styles.xml"
            | "xl/sharedStrings.xml"
            | "xl/theme/theme1.xml"
            | "docProps/core.xml"
            | "docProps/app.xml"
    ) || is_sheet(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &[u8] = include_bytes!("../tests/fixtures/openpyxl.xlsx");

    #[test]
    fn public_caps_are_fixed() {
        assert_eq!(MAX_INPUT, 1_048_576);
        assert_eq!(MAX_EXPANDED, 8_388_608);
        assert_eq!(MAX_PART, 2_097_152);
    }

    #[test]
    fn exact_input_limit_and_one_under() {
        let limits = Limits {
            input: GOOD.len(),
            ..LIMITS
        };
        assert!(inspect_with_limits(GOOD, limits).is_ok());
        assert_eq!(
            inspect_with_limits(
                GOOD,
                Limits {
                    input: GOOD.len() - 1,
                    ..limits
                }
            ),
            Err(GuardError::InputLimit)
        );
    }

    #[test]
    fn exact_aggregate_and_event_limits() {
        let stats = inspect(GOOD).unwrap();
        assert!(
            inspect_with_limits(
                GOOD,
                Limits {
                    expanded: stats.expanded_bytes,
                    events: stats.xml_events,
                    parts: stats.parts,
                    ..LIMITS
                }
            )
            .is_ok()
        );
        assert_eq!(
            inspect_with_limits(
                GOOD,
                Limits {
                    expanded: stats.expanded_bytes - 1,
                    ..LIMITS
                }
            ),
            Err(GuardError::ExpandedLimit)
        );
        assert_eq!(
            inspect_with_limits(
                GOOD,
                Limits {
                    events: stats.xml_events - 1,
                    ..LIMITS
                }
            ),
            Err(GuardError::XmlEvents)
        );
        assert_eq!(
            inspect_with_limits(
                GOOD,
                Limits {
                    parts: stats.parts - 1,
                    ..LIMITS
                }
            ),
            Err(GuardError::PartCount)
        );
    }

    #[test]
    fn actual_output_is_charged_not_just_header() {
        let part = Part {
            name: "xl/workbook.xml",
            size: 4,
            method: 0,
            crc: crc32fast::hash(b"1234"),
            compressed: b"1234",
        };
        let mut used = 0;
        let exact = read_bounded(&mut Cursor::new(b"1234"), &part, &mut used, LIMITS).unwrap();
        assert_eq!(exact.as_slice(), b"1234");
        assert_eq!(used, 4);
        assert_eq!(
            read_bounded(&mut Cursor::new(b"12345"), &part, &mut 0, LIMITS),
            Err(GuardError::InvalidZip)
        );
        assert_eq!(
            read_bounded(&mut Cursor::new(b"123"), &part, &mut 0, LIMITS),
            Err(GuardError::InvalidZip)
        );
        assert_eq!(
            read_bounded(
                &mut Cursor::new(b"1234"),
                &part,
                &mut 0,
                Limits { part: 3, ..LIMITS }
            ),
            Err(GuardError::PartLimit)
        );
        assert_eq!(
            read_bounded(
                &mut Cursor::new(b"1234"),
                &part,
                &mut 1,
                Limits {
                    expanded: 4,
                    ..LIMITS
                }
            ),
            Err(GuardError::ExpandedLimit)
        );
    }

    #[test]
    fn exact_part_and_sheet_limit() {
        let parts = read_envelope(GOOD, LIMITS).unwrap();
        let maximum = parts.iter().map(|p| p.size).max().unwrap();
        assert!(
            inspect_with_limits(
                GOOD,
                Limits {
                    part: maximum,
                    sheets: 2,
                    ..LIMITS
                }
            )
            .is_ok()
        );
        assert_eq!(
            inspect_with_limits(
                GOOD,
                Limits {
                    part: maximum - 1,
                    ..LIMITS
                }
            ),
            Err(GuardError::PartLimit)
        );
        assert_eq!(
            inspect_with_limits(
                GOOD,
                Limits {
                    sheets: 1,
                    ..LIMITS
                }
            ),
            Err(GuardError::SheetCount)
        );
    }

    #[test]
    fn depth_and_part_limit() {
        assert_eq!(
            inspect_with_limits(GOOD, Limits { depth: 1, ..LIMITS }),
            Err(GuardError::XmlDepth)
        );
        assert_eq!(
            inspect_with_limits(GOOD, Limits { part: 32, ..LIMITS }),
            Err(GuardError::PartLimit)
        );
    }
}
