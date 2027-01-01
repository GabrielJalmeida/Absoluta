//! Internal framed exchange for one key/command. Supervisor owns deadline,
//! cancellation and terminal EOF. No extensible payload or SQL.
use crate::{
    FixtureScope,
    reservation::ReservationSnapshot,
    reservation_receipt::{MAX_RECEIPT_BYTES, ReservationEvaluation},
    snapshot_wire::{WireError, require_eof},
};
use std::io::{Read, Write};
const MAGIC: &[u8; 8] = b"ABSRI001";
pub use crate::transaction_wire::{Decision, Resolution};
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Frame {
    New(ReservationSnapshot),
    Replay(ReservationEvaluation),
    Conflict,
    Stage(ReservationEvaluation),
}
fn write_header(output: &mut impl Write, tag: u8) -> Result<(), WireError> {
    output
        .write_all(MAGIC)
        .and_then(|()| output.write_all(&[tag]))
        .map_err(|_| WireError::Io)
}
fn read_header(input: &mut impl Read) -> Result<u8, WireError> {
    let mut bytes = [0; 9];
    input
        .read_exact(&mut bytes)
        .map_err(|_| WireError::InvalidFrame)?;
    if &bytes[..8] != MAGIC {
        return Err(WireError::InvalidFrame);
    }
    Ok(bytes[8])
}
fn write_body(
    output: &mut impl Write,
    scope: FixtureScope,
    receipt: &ReservationEvaluation,
) -> Result<(), WireError> {
    let bytes = receipt.encode_receipt(scope)?;
    output
        .write_all(&(bytes.len() as u16).to_be_bytes())
        .and_then(|()| output.write_all(&bytes))
        .map_err(|_| WireError::Io)
}
fn read_body(
    input: &mut impl Read,
    scope: FixtureScope,
) -> Result<ReservationEvaluation, WireError> {
    let mut prefix = [0; 2];
    input
        .read_exact(&mut prefix)
        .map_err(|_| WireError::InvalidFrame)?;
    let n = usize::from(u16::from_be_bytes(prefix));
    if !(2..=MAX_RECEIPT_BYTES).contains(&n) {
        return Err(WireError::InvalidFrame);
    }
    let mut bytes = [0; MAX_RECEIPT_BYTES];
    input
        .read_exact(&mut bytes[..n])
        .map_err(|_| WireError::InvalidFrame)?;
    ReservationEvaluation::decode_receipt(scope, &bytes[..n])
}
pub fn write_initial(
    output: &mut impl Write,
    scope: FixtureScope,
    frame: &Frame,
) -> Result<(), WireError> {
    match frame {
        Frame::New(snapshot) => {
            write_header(output, 1)?;
            write_body(
                output,
                scope,
                &ReservationEvaluation::Candidate(snapshot.clone()),
            )?;
        }
        Frame::Replay(value) => {
            write_header(output, 2)?;
            write_body(output, scope, value)?;
        }
        Frame::Conflict => write_header(output, 3)?,
        Frame::Stage(_) => return Err(WireError::InvalidFrame),
    }
    output.flush().map_err(|_| WireError::Io)
}
pub fn read_initial(input: &mut impl Read, scope: FixtureScope) -> Result<Frame, WireError> {
    match read_header(input)? {
        1 => match read_body(input, scope)? {
            ReservationEvaluation::Candidate(snapshot) => Ok(Frame::New(snapshot)),
            _ => Err(WireError::InvalidFrame),
        },
        2 => Ok(Frame::Replay(read_body(input, scope)?)),
        3 => Ok(Frame::Conflict),
        _ => Err(WireError::InvalidFrame),
    }
}
pub fn write_candidate(
    output: &mut impl Write,
    scope: FixtureScope,
    frame: &Frame,
) -> Result<(), WireError> {
    let Frame::Stage(receipt) = frame else {
        return Err(WireError::InvalidFrame);
    };
    write_header(output, 4)?;
    write_body(output, scope, receipt)?;
    output.flush().map_err(|_| WireError::Io)
}
pub fn read_candidate(
    input: &mut impl Read,
    scope: FixtureScope,
) -> Result<Option<ReservationEvaluation>, WireError> {
    match read_header(input)? {
        4 => Ok(Some(read_body(input, scope)?)),
        7 => {
            require_eof(input)?;
            Ok(None)
        }
        _ => Err(WireError::InvalidFrame),
    }
}
pub fn write_staged(
    output: &mut impl Write,
    scope: FixtureScope,
    receipt: &ReservationEvaluation,
) -> Result<(), WireError> {
    write_header(output, 5)?;
    write_body(output, scope, receipt)?;
    output.flush().map_err(|_| WireError::Io)
}
pub fn read_staged(input: &mut impl Read, scope: FixtureScope) -> Result<Frame, WireError> {
    if read_header(input)? != 5 {
        return Err(WireError::InvalidFrame);
    }
    Ok(Frame::Stage(read_body(input, scope)?))
}
pub fn write_decision(output: &mut impl Write, decision: Decision) -> Result<(), WireError> {
    write_header(
        output,
        match decision {
            Decision::Commit => 6,
            Decision::Rollback => 7,
        },
    )?;
    output.flush().map_err(|_| WireError::Io)
}
pub fn read_decision(input: &mut impl Read) -> Result<Decision, WireError> {
    let decision = match read_header(input)? {
        6 => Decision::Commit,
        7 => Decision::Rollback,
        _ => return Err(WireError::InvalidFrame),
    };
    require_eof(input)?;
    Ok(decision)
}
pub fn write_resolution(output: &mut impl Write, resolution: Resolution) -> Result<(), WireError> {
    write_header(
        output,
        match resolution {
            Resolution::Committed => 8,
            Resolution::RolledBack => 9,
            Resolution::Uncertain => 10,
        },
    )?;
    output.flush().map_err(|_| WireError::Io)
}
pub fn read_resolution(input: &mut impl Read) -> Result<Resolution, WireError> {
    let resolution = match read_header(input)? {
        8 => Resolution::Committed,
        9 => Resolution::RolledBack,
        10 => Resolution::Uncertain,
        _ => return Err(WireError::InvalidFrame),
    };
    require_eof(input)?;
    Ok(resolution)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reservation_receipt::ReservationRejection;
    use std::io::Cursor;
    #[test]
    fn closed_initial_and_stage_and_terminal_eof() {
        let value = ReservationEvaluation::Rejected(ReservationRejection::NotFound);
        let mut data = Vec::new();
        write_initial(&mut data, FixtureScope::A, &Frame::Replay(value.clone())).unwrap();
        write_candidate(&mut data, FixtureScope::A, &Frame::Stage(value.clone())).unwrap();
        write_decision(&mut data, Decision::Commit).unwrap();
        let mut input = Cursor::new(data);
        assert_eq!(
            read_initial(&mut input, FixtureScope::A),
            Ok(Frame::Replay(value.clone()))
        );
        assert_eq!(
            read_candidate(&mut input, FixtureScope::A),
            Ok(Some(value.clone()))
        );
        assert_eq!(read_decision(&mut input), Ok(Decision::Commit));
        let mut data = Vec::new();
        write_staged(&mut data, FixtureScope::A, &value).unwrap();
        assert_eq!(
            read_staged(&mut Cursor::new(data), FixtureScope::A),
            Ok(Frame::Stage(value))
        );
        let mut data = Vec::new();
        write_resolution(&mut data, Resolution::Committed).unwrap();
        data.push(0);
        assert!(read_resolution(&mut Cursor::new(data)).is_err());
    }
    #[test]
    fn reject_oversized_and_wrong_phase() {
        let mut bytes = b"ABSRI001".to_vec();
        bytes.extend([2, 255, 255]);
        assert!(read_initial(&mut Cursor::new(bytes), FixtureScope::A).is_err());
        let mut data = Vec::new();
        write_initial(&mut data, FixtureScope::A, &Frame::Conflict).unwrap();
        assert!(read_candidate(&mut Cursor::new(data), FixtureScope::A).is_err());
    }
}
