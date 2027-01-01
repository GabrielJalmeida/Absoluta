//! Fixed transaction messages over private worker stdio. The caller must
//! supervise blocking I/O. One version, one scope, one candidate and decision.
use crate::{
    FixtureScope,
    snapshot::{ProductRow, SnapshotLimits},
    snapshot_wire::{WireError, read_frame, require_eof, write_snapshot},
};
use std::io::{Read, Write};

const MAGIC: &[u8; 8] = b"ABSTX001";
const INITIAL: u8 = 1;
const CANDIDATE: u8 = 2;
const STAGED: u8 = 3;
const COMMIT: u8 = 4;
const ROLLBACK: u8 = 5;
const COMMITTED: u8 = 6;
const ROLLED_BACK: u8 = 7;
const UNCERTAIN: u8 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Commit,
    Rollback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolution {
    Committed,
    RolledBack,
    Uncertain,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Candidate {
    Stage(Vec<ProductRow>),
    Rollback,
}

fn header(output: &mut impl Write, tag: u8) -> Result<(), WireError> {
    output
        .write_all(MAGIC)
        .and_then(|()| output.write_all(&[tag]))
        .map_err(|_| WireError::Io)
}

fn tag(input: &mut impl Read) -> Result<u8, WireError> {
    let mut bytes = [0; 9];
    input.read_exact(&mut bytes).map_err(|error| {
        if error.kind() == std::io::ErrorKind::UnexpectedEof {
            WireError::InvalidFrame
        } else {
            WireError::Io
        }
    })?;
    if &bytes[..8] != MAGIC {
        return Err(WireError::InvalidFrame);
    }
    Ok(bytes[8])
}

fn send_tag(output: &mut impl Write, kind: u8) -> Result<(), WireError> {
    header(output, kind)?;
    output.flush().map_err(|_| WireError::Io)
}

fn expect(input: &mut impl Read, kind: u8) -> Result<(), WireError> {
    if tag(input)? == kind {
        Ok(())
    } else {
        Err(WireError::InvalidFrame)
    }
}

pub fn write_initial(
    output: &mut impl Write,
    scope: FixtureScope,
    limits: SnapshotLimits,
    rows: &[ProductRow],
) -> Result<(), WireError> {
    header(output, INITIAL)?;
    write_snapshot(output, scope, limits, rows)
}

pub fn read_initial(
    input: &mut impl Read,
    scope: FixtureScope,
    limits: SnapshotLimits,
) -> Result<Vec<ProductRow>, WireError> {
    expect(input, INITIAL)?;
    read_frame(input, scope, limits)
}

pub fn write_candidate(
    output: &mut impl Write,
    scope: FixtureScope,
    limits: SnapshotLimits,
    rows: &[ProductRow],
) -> Result<(), WireError> {
    header(output, CANDIDATE)?;
    write_snapshot(output, scope, limits, rows)
}

pub fn read_candidate(
    input: &mut impl Read,
    scope: FixtureScope,
    limits: SnapshotLimits,
) -> Result<Candidate, WireError> {
    match tag(input)? {
        CANDIDATE => Ok(Candidate::Stage(read_frame(input, scope, limits)?)),
        ROLLBACK => {
            require_eof(input)?;
            Ok(Candidate::Rollback)
        }
        _ => Err(WireError::InvalidFrame),
    }
}

pub fn write_staged(
    output: &mut impl Write,
    scope: FixtureScope,
    limits: SnapshotLimits,
    rows: &[ProductRow],
) -> Result<(), WireError> {
    header(output, STAGED)?;
    write_snapshot(output, scope, limits, rows)
}

pub fn read_staged(
    input: &mut impl Read,
    scope: FixtureScope,
    limits: SnapshotLimits,
) -> Result<Vec<ProductRow>, WireError> {
    expect(input, STAGED)?;
    read_frame(input, scope, limits)
}

pub fn write_decision(output: &mut impl Write, decision: Decision) -> Result<(), WireError> {
    send_tag(
        output,
        match decision {
            Decision::Commit => COMMIT,
            Decision::Rollback => ROLLBACK,
        },
    )
}

/// EOF is required before authorizing COMMIT, so concatenated decisions,
/// trailing bytes and incomplete commands cannot be accepted.
pub fn read_decision(input: &mut impl Read) -> Result<Decision, WireError> {
    let decision = match tag(input)? {
        COMMIT => Decision::Commit,
        ROLLBACK => Decision::Rollback,
        _ => return Err(WireError::InvalidFrame),
    };
    require_eof(input)?;
    Ok(decision)
}

pub fn write_resolution(output: &mut impl Write, result: Resolution) -> Result<(), WireError> {
    send_tag(
        output,
        match result {
            Resolution::Committed => COMMITTED,
            Resolution::RolledBack => ROLLED_BACK,
            Resolution::Uncertain => UNCERTAIN,
        },
    )
}

pub fn read_resolution(input: &mut impl Read) -> Result<Resolution, WireError> {
    let result = match tag(input)? {
        COMMITTED => Resolution::Committed,
        ROLLED_BACK => Resolution::RolledBack,
        UNCERTAIN => Resolution::Uncertain,
        _ => return Err(WireError::InvalidFrame),
    };
    require_eof(input)?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    const S: FixtureScope = FixtureScope::A;

    #[test]
    fn initial_candidate_and_staged_frames_are_distinct_and_bounded() {
        let rows = vec![ProductRow {
            id: 10,
            ordinal: 4,
            name: "ação\0".to_owned(),
            quantity: 7,
        }];
        let limits = SnapshotLimits::default();
        let mut bytes = Vec::new();
        write_initial(&mut bytes, S, limits, &rows).unwrap();
        assert_eq!(
            read_initial(&mut Cursor::new(&bytes), S, limits).unwrap(),
            rows
        );
        assert_eq!(
            read_staged(&mut Cursor::new(&bytes), S, limits),
            Err(WireError::InvalidFrame)
        );
        assert_eq!(
            read_initial(&mut Cursor::new(&bytes), FixtureScope::B, limits),
            Err(WireError::ScopeMismatch)
        );
        assert_eq!(
            read_initial(&mut Cursor::new(&bytes), S, SnapshotLimits::new(0, 0, 0)),
            Err(WireError::RowLimit)
        );
        bytes.clear();
        write_candidate(&mut bytes, S, limits, &rows).unwrap();
        write_decision(&mut bytes, Decision::Commit).unwrap();
        let mut cursor = Cursor::new(bytes);
        assert_eq!(
            read_candidate(&mut cursor, S, limits).unwrap(),
            Candidate::Stage(rows)
        );
        assert_eq!(read_decision(&mut cursor), Ok(Decision::Commit));
    }

    #[test]
    fn only_exact_terminal_decision_and_resolution_with_eof() {
        for decision in [Decision::Commit, Decision::Rollback] {
            let mut bytes = Vec::new();
            write_decision(&mut bytes, decision).unwrap();
            assert_eq!(read_decision(&mut Cursor::new(&bytes)), Ok(decision));
            for i in 0..bytes.len() {
                assert_eq!(
                    read_decision(&mut Cursor::new(&bytes[..i])),
                    Err(WireError::InvalidFrame)
                );
            }
            bytes.push(0);
            assert_eq!(
                read_decision(&mut Cursor::new(&bytes)),
                Err(WireError::InvalidFrame)
            );
        }
        for result in [
            Resolution::Committed,
            Resolution::RolledBack,
            Resolution::Uncertain,
        ] {
            let mut bytes = Vec::new();
            write_resolution(&mut bytes, result).unwrap();
            assert_eq!(read_resolution(&mut Cursor::new(&bytes)), Ok(result));
            bytes.extend_from_within(..);
            assert_eq!(
                read_resolution(&mut Cursor::new(&bytes)),
                Err(WireError::InvalidFrame)
            );
        }
    }

    #[test]
    fn commit_cannot_replace_candidate_and_early_rollback_needs_eof() {
        let mut bytes = Vec::new();
        write_decision(&mut bytes, Decision::Commit).unwrap();
        assert_eq!(
            read_candidate(&mut Cursor::new(&bytes), S, SnapshotLimits::default()),
            Err(WireError::InvalidFrame)
        );
        bytes.clear();
        write_decision(&mut bytes, Decision::Rollback).unwrap();
        assert_eq!(
            read_candidate(&mut Cursor::new(&bytes), S, SnapshotLimits::default()),
            Ok(Candidate::Rollback)
        );
        bytes.push(1);
        assert_eq!(
            read_candidate(&mut Cursor::new(&bytes), S, SnapshotLimits::default()),
            Err(WireError::InvalidFrame)
        );
    }
}
