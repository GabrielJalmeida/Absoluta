//! Fixed transaction messages over private worker stdio. The caller must
//! supervise blocking I/O. One version, one scope, one candidate and decision.
use crate::{
    FixtureScope,
    reservation::{Hold, MAX_HOLDS, ReservationSnapshot},
    snapshot_wire::{WireError, require_eof},
};
use std::io::{Read, Write};

const MAGIC: &[u8; 8] = b"ABSRS001";
const INITIAL: u8 = 1;
const CANDIDATE: u8 = 2;
const STAGED: u8 = 3;
const COMMIT: u8 = 4;
const ROLLBACK: u8 = 5;
const COMMITTED: u8 = 6;
const ROLLED_BACK: u8 = 7;
const UNCERTAIN: u8 = 8;

pub use crate::transaction_wire::{Decision, Resolution};

#[derive(Debug, PartialEq, Eq)]
pub enum Candidate {
    Stage(ReservationSnapshot),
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

// Fixed-width fields only: 1 scope byte + two i64 + one count byte,
// then at most 32 entries of 25 bytes. Bounds before any allocation.
fn write_bytes(output: &mut impl Write, bytes: &[u8]) -> Result<(), WireError> {
    output.write_all(bytes).map_err(|_| WireError::Io)
}

fn read<const N: usize>(input: &mut impl Read) -> Result<[u8; N], WireError> {
    let mut bytes = [0; N];
    input.read_exact(&mut bytes).map_err(|error| {
        if error.kind() == std::io::ErrorKind::UnexpectedEof {
            WireError::InvalidFrame
        } else {
            WireError::Io
        }
    })?;
    Ok(bytes)
}

fn validate(snapshot: &ReservationSnapshot, scope: FixtureScope) -> Result<(), WireError> {
    if snapshot.scope != scope {
        return Err(WireError::ScopeMismatch);
    }
    if snapshot.holds.len() > MAX_HOLDS {
        return Err(WireError::RowLimit);
    }
    snapshot.available().map_err(|_| WireError::InvalidFrame)?;
    Ok(())
}

fn write_snapshot(
    output: &mut impl Write,
    scope: FixtureScope,
    snapshot: &ReservationSnapshot,
) -> Result<(), WireError> {
    validate(snapshot, scope)?;
    write_bytes(output, &[scope.id() as u8])?;
    write_bytes(output, &snapshot.product_id.to_be_bytes())?;
    write_bytes(output, &snapshot.total.to_be_bytes())?;
    write_bytes(output, &[snapshot.holds.len() as u8])?;
    for row in &snapshot.holds {
        write_bytes(output, &row.id.to_be_bytes())?;
        write_bytes(output, &row.ordinal.to_be_bytes())?;
        write_bytes(output, &row.quantity.to_be_bytes())?;
        write_bytes(output, &[u8::from(row.active)])?;
    }
    output.flush().map_err(|_| WireError::Io)
}

fn read_frame(
    input: &mut impl Read,
    scope: FixtureScope,
) -> Result<ReservationSnapshot, WireError> {
    let [raw_scope] = read::<1>(input)?;
    if raw_scope != scope.id() as u8 {
        return Err(WireError::ScopeMismatch);
    }
    let product_id = i64::from_be_bytes(read(input)?);
    let total = i64::from_be_bytes(read(input)?);
    let count = usize::from(read::<1>(input)?[0]);
    if count > MAX_HOLDS {
        return Err(WireError::RowLimit);
    }
    let mut holds = Vec::new();
    holds
        .try_reserve_exact(count)
        .map_err(|_| WireError::Allocation)?;
    for _ in 0..count {
        let id = i64::from_be_bytes(read(input)?);
        let ordinal = i64::from_be_bytes(read(input)?);
        let quantity = i64::from_be_bytes(read(input)?);
        let active = match read::<1>(input)?[0] {
            0 => false,
            1 => true,
            _ => return Err(WireError::InvalidFrame),
        };
        holds.push(Hold {
            id,
            ordinal,
            quantity,
            active,
        });
    }
    let snapshot = ReservationSnapshot {
        scope,
        product_id,
        total,
        holds,
    };
    validate(&snapshot, scope)?;
    Ok(snapshot)
}

pub fn write_initial(
    output: &mut impl Write,
    scope: FixtureScope,
    snapshot: &ReservationSnapshot,
) -> Result<(), WireError> {
    header(output, INITIAL)?;
    write_snapshot(output, scope, snapshot)
}

pub fn read_initial(
    input: &mut impl Read,
    scope: FixtureScope,
) -> Result<ReservationSnapshot, WireError> {
    expect(input, INITIAL)?;
    read_frame(input, scope)
}

pub fn write_candidate(
    output: &mut impl Write,
    scope: FixtureScope,
    snapshot: &ReservationSnapshot,
) -> Result<(), WireError> {
    header(output, CANDIDATE)?;
    write_snapshot(output, scope, snapshot)
}

pub fn read_candidate(input: &mut impl Read, scope: FixtureScope) -> Result<Candidate, WireError> {
    match tag(input)? {
        CANDIDATE => Ok(Candidate::Stage(read_frame(input, scope)?)),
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
    snapshot: &ReservationSnapshot,
) -> Result<(), WireError> {
    header(output, STAGED)?;
    write_snapshot(output, scope, snapshot)
}

pub fn read_staged(
    input: &mut impl Read,
    scope: FixtureScope,
) -> Result<ReservationSnapshot, WireError> {
    expect(input, STAGED)?;
    read_frame(input, scope)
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

    fn sample(scope: FixtureScope) -> ReservationSnapshot {
        ReservationSnapshot {
            scope,
            product_id: 1,
            total: i64::MAX,
            holds: vec![
                Hold {
                    id: i64::MAX,
                    ordinal: 0,
                    quantity: i64::MAX,
                    active: false,
                },
                Hold {
                    id: 2,
                    ordinal: 1,
                    quantity: i64::MAX,
                    active: true,
                },
            ],
        }
    }

    #[test]
    fn closed_roundtrip_initial_candidate_staged() {
        let snapshot = sample(FixtureScope::B);
        let mut bytes = Vec::new();
        write_initial(&mut bytes, FixtureScope::B, &snapshot).unwrap();
        write_candidate(&mut bytes, FixtureScope::B, &snapshot).unwrap();
        write_staged(&mut bytes, FixtureScope::B, &snapshot).unwrap();
        write_decision(&mut bytes, Decision::Commit).unwrap();
        let mut input = Cursor::new(bytes);
        assert_eq!(
            read_initial(&mut input, FixtureScope::B),
            Ok(snapshot.clone())
        );
        assert_eq!(
            read_candidate(&mut input, FixtureScope::B),
            Ok(Candidate::Stage(snapshot.clone()))
        );
        assert_eq!(read_staged(&mut input, FixtureScope::B), Ok(snapshot));
        assert_eq!(read_decision(&mut input), Ok(Decision::Commit));
        let mut resolution = Vec::new();
        write_resolution(&mut resolution, Resolution::Committed).unwrap();
        assert_eq!(
            read_resolution(&mut Cursor::new(resolution)),
            Ok(Resolution::Committed)
        );
    }

    #[test]
    fn rejects_wrong_scope_tag_magic_truncation_and_bounds() {
        let snapshot = sample(FixtureScope::A);
        let mut bytes = Vec::new();
        write_initial(&mut bytes, FixtureScope::A, &snapshot).unwrap();
        assert_eq!(
            read_initial(&mut Cursor::new(&bytes), FixtureScope::B),
            Err(WireError::ScopeMismatch)
        );
        assert_eq!(
            read_staged(&mut Cursor::new(&bytes), FixtureScope::A),
            Err(WireError::InvalidFrame)
        );
        for n in 0..bytes.len() {
            assert!(read_initial(&mut Cursor::new(&bytes[..n]), FixtureScope::A).is_err());
        }
        let mut old_version = bytes.clone();
        old_version[3] = b'X';
        assert_eq!(
            read_initial(&mut Cursor::new(old_version), FixtureScope::A),
            Err(WireError::InvalidFrame)
        );
        // Header 9 + scope 1 + product/total 16: count at offset 26.
        bytes[26] = 33;
        assert_eq!(
            read_initial(&mut Cursor::new(bytes), FixtureScope::A),
            Err(WireError::RowLimit)
        );
    }

    #[test]
    fn rejects_invalid_snapshot_and_noncanonical_bool() {
        let mut bad = sample(FixtureScope::A);
        bad.holds[0].active = true;
        assert_eq!(
            write_initial(&mut Vec::new(), FixtureScope::A, &bad),
            Err(WireError::InvalidFrame)
        );
        let mut bytes = Vec::new();
        write_initial(&mut bytes, FixtureScope::A, &sample(FixtureScope::A)).unwrap();
        *bytes.last_mut().unwrap() = 2;
        assert_eq!(
            read_initial(&mut Cursor::new(bytes), FixtureScope::A),
            Err(WireError::InvalidFrame)
        );
    }

    #[test]
    fn resolution_and_rollback_require_terminal_eof() {
        let mut bytes = Vec::new();
        write_decision(&mut bytes, Decision::Rollback).unwrap();
        assert_eq!(
            read_candidate(&mut Cursor::new(&bytes), FixtureScope::A),
            Ok(Candidate::Rollback)
        );
        bytes.push(0);
        assert_eq!(
            read_candidate(&mut Cursor::new(&bytes), FixtureScope::A),
            Err(WireError::InvalidFrame)
        );
        assert_eq!(
            read_decision(&mut Cursor::new(bytes)),
            Err(WireError::InvalidFrame)
        );
        let mut bytes = Vec::new();
        write_resolution(&mut bytes, Resolution::Uncertain).unwrap();
        assert_eq!(
            read_resolution(&mut Cursor::new(&bytes)),
            Ok(Resolution::Uncertain)
        );
        bytes.push(0);
        assert_eq!(
            read_resolution(&mut Cursor::new(bytes)),
            Err(WireError::InvalidFrame)
        );
    }
}
