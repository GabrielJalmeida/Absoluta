//! Decode only the byte slice established by the strict ZIP32 envelope.
//! A valid checksum of the output alone does not prove the compressed stream
//! ended at the declared boundary. Require both conditions, without a second
//! decompression or an unbounded read.
use std::io::Cursor;

use flate2::{Decompress, FlushDecompress, Status};

use crate::{GuardError as E, Limits, Part, read_bounded};

pub(super) fn remaining(part: &Part<'_>, written: usize, expanded: usize, limits: Limits) -> usize {
    limits
        .part
        .saturating_sub(written)
        .min(limits.expanded.saturating_sub(expanded))
        .min(part.size.saturating_sub(written))
}

pub(super) fn append(
    part: &Part<'_>,
    output: &mut Vec<u8>,
    expanded: &mut usize,
    limits: Limits,
    chunk: &[u8],
) -> Result<(), E> {
    if chunk.len() > limits.part.saturating_sub(output.len()) {
        return Err(E::PartLimit);
    }
    if chunk.len() > limits.expanded.saturating_sub(*expanded) {
        return Err(E::ExpandedLimit);
    }
    if chunk.len() > part.size.saturating_sub(output.len()) {
        return Err(E::InvalidZip);
    }
    *expanded += chunk.len();
    output.extend_from_slice(chunk);
    Ok(())
}

pub(super) fn read_part(
    part: &Part<'_>,
    expanded: &mut usize,
    limits: Limits,
) -> Result<Vec<u8>, E> {
    // These checks also bound capacity if called by an internal test.
    if part.size > limits.part {
        return Err(E::PartLimit);
    }
    if part.size > limits.expanded.saturating_sub(*expanded) {
        return Err(E::ExpandedLimit);
    }
    let data = match part.method {
        0 => read_bounded(&mut Cursor::new(part.compressed), part, expanded, limits)?,
        8 => inflate(part, expanded, limits)?,
        _ => return Err(E::UnsupportedZip),
    };
    if crc32fast::hash(&data) != part.crc {
        return Err(E::InvalidZip);
    }
    Ok(data)
}

fn inflate(part: &Part<'_>, expanded: &mut usize, limits: Limits) -> Result<Vec<u8>, E> {
    let mut decoder = Decompress::new(false); // raw DEFLATE (not a zlib/gzip wrapper)
    let mut output = Vec::with_capacity(part.size);
    let mut cursor = 0;
    let mut buffer = [0_u8; 8192];

    loop {
        let before_in = decoder.total_in();
        let before_out = decoder.total_out();
        let room = remaining(part, output.len(), *expanded, limits);
        let amount = buffer.len().min(room.saturating_add(1));
        let input = &part.compressed[cursor..];
        let status = decoder
            .decompress(input, &mut buffer[..amount], FlushDecompress::None)
            .map_err(|_| E::InvalidZip)?;
        let consumed = usize::try_from(
            decoder
                .total_in()
                .checked_sub(before_in)
                .ok_or(E::InvalidZip)?,
        )
        .map_err(|_| E::InvalidZip)?;
        let produced = usize::try_from(
            decoder
                .total_out()
                .checked_sub(before_out)
                .ok_or(E::InvalidZip)?,
        )
        .map_err(|_| E::InvalidZip)?;
        if consumed > input.len() || produced > amount {
            return Err(E::InvalidZip);
        }
        cursor += consumed;
        append(part, &mut output, expanded, limits, &buffer[..produced])?;

        if status == Status::StreamEnd {
            // Reject hidden extra bytes, concatenated streams and mismatched sizes.
            if cursor != part.compressed.len() || output.len() != part.size {
                return Err(E::InvalidZip);
            }
            return Ok(output);
        }

        // With a nonempty output buffer and all remaining input supplied,
        // zero progress must fail, never retry indefinitely on a truncated stream.
        if consumed == 0 && produced == 0 {
            return Err(E::InvalidZip);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::LIMITS;

    // Final raw DEFLATE stored block, exactly one payload. Only small controlled
    // buffers are used; no high expansion fixture is needed.
    fn block(data: &[u8], final_block: bool) -> Vec<u8> {
        let len = u16::try_from(data.len()).unwrap();
        let mut bytes = vec![u8::from(final_block)];
        bytes.extend_from_slice(&len.to_le_bytes());
        bytes.extend_from_slice(&(!len).to_le_bytes());
        bytes.extend_from_slice(data);
        bytes
    }

    fn part<'a>(compressed: &'a [u8], expected: &[u8]) -> Part<'a> {
        Part {
            name: "xl/workbook.xml",
            size: expected.len(),
            method: 8,
            crc: crc32fast::hash(expected),
            compressed,
        }
    }

    #[test]
    fn requires_stream_end_even_when_size_and_crc_would_match() {
        let payload = b"1234";
        let nonfinal = block(payload, false);
        assert_eq!(
            read_part(&part(&nonfinal, payload), &mut 0, LIMITS),
            Err(E::InvalidZip)
        );
        let final_block = block(payload, true);
        assert_eq!(
            read_part(&part(&final_block, payload), &mut 0, LIMITS)
                .unwrap()
                .as_slice(),
            payload
        );
    }

    #[test]
    fn refuses_suffix_and_concatenated_stream() {
        let payload = b"1234";
        let exact = block(payload, true);
        for suffix in [vec![0], block(b"", true), block(b"tail", true)] {
            let mut input = exact.clone();
            input.extend(suffix);
            assert_eq!(
                read_part(&part(&input, payload), &mut 0, LIMITS),
                Err(E::InvalidZip)
            );
        }
    }

    #[test]
    fn reads_across_output_chunks_and_charges_exact_bytes() {
        let data = vec![b'a'; 16_385];
        let exact = block(&data, true);
        let mut expanded = 0;
        let got = read_part(&part(&exact, &data), &mut expanded, LIMITS).unwrap();
        assert_eq!(got, data);
        assert_eq!(expanded, data.len());
    }

    #[test]
    fn rejects_bad_crc_and_understated_output() {
        let payload = b"1234";
        let exact = block(payload, true);
        let mut wrong_crc = part(&exact, payload);
        wrong_crc.crc ^= 1;
        assert_eq!(read_part(&wrong_crc, &mut 0, LIMITS), Err(E::InvalidZip));
        assert_eq!(
            read_part(&part(&exact, b"123"), &mut 0, LIMITS),
            Err(E::InvalidZip)
        );
    }

    #[test]
    fn accepts_empty_stream_but_requires_complete_framing() {
        let exact = block(b"", true);
        assert!(
            read_part(&part(&exact, b""), &mut 0, LIMITS)
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            read_part(&part(&[], b""), &mut 0, LIMITS),
            Err(E::InvalidZip)
        );
    }
}
