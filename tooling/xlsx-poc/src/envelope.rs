//! A deliberately narrow ZIP32 framing check before handing bytes to the ZIP library.
//! It does not implement decompression or general ZIP decoding.
use std::collections::BTreeSet;

use crate::{GuardError as E, Limits, is_supported_part};

pub(super) struct Part<'a> {
    pub name: &'a str,
    pub size: usize,
    pub method: usize,
    pub crc: u32,
    pub compressed: &'a [u8],
}

fn field<const N: usize>(bytes: &[u8], at: usize) -> Result<[u8; N], E> {
    bytes
        .get(at..at.checked_add(N).ok_or(E::InvalidZip)?)
        .and_then(|s| s.try_into().ok())
        .ok_or(E::InvalidZip)
}
fn u16_at(bytes: &[u8], at: usize) -> Result<usize, E> {
    Ok(usize::from(u16::from_le_bytes(field(bytes, at)?)))
}
fn u32_at(bytes: &[u8], at: usize) -> Result<usize, E> {
    usize::try_from(u32::from_le_bytes(field(bytes, at)?)).map_err(|_| E::InvalidZip)
}

pub(super) fn read_envelope(bytes: &[u8], limits: Limits) -> Result<Vec<Part<'_>>, E> {
    if bytes.len() > limits.input {
        return Err(E::InputLimit);
    }
    // No archive comments, ZIP64, split disks, self-extractors or trailing bytes.
    let end = bytes.len().checked_sub(22).ok_or(E::InvalidZip)?;
    if field::<4>(bytes, end)? != *b"PK\x05\x06" || u16_at(bytes, end + 20)? != 0 {
        return Err(E::UnsupportedZip);
    }
    if u16_at(bytes, end + 4)? != 0 || u16_at(bytes, end + 6)? != 0 {
        return Err(E::UnsupportedZip);
    }
    let count = u16_at(bytes, end + 10)?;
    if count == 0 || count != u16_at(bytes, end + 8)? {
        return Err(E::InvalidZip);
    }
    if count > limits.parts {
        return Err(E::PartCount);
    }
    let central_start = u32_at(bytes, end + 16)?;
    let central_size = u32_at(bytes, end + 12)?;
    if central_start.checked_add(central_size) != Some(end) || central_size < count * 46 {
        return Err(E::InvalidZip);
    }
    let mut parts = Vec::with_capacity(count);
    let mut names = BTreeSet::new();
    let mut ranges = Vec::with_capacity(count);
    let mut at = central_start;
    let mut declared = 0_usize;

    for _ in 0..count {
        if at.checked_add(46).is_none_or(|n| n > end) || field::<4>(bytes, at)? != *b"PK\x01\x02" {
            return Err(E::InvalidZip);
        }
        let flags = u16_at(bytes, at + 8)?;
        let method = u16_at(bytes, at + 10)?;
        // Only UTF-8 name flag and Deflate compression hints. No crypto/descriptors.
        if flags & !0x0806 != 0 || !matches!(method, 0 | 8) || (method == 0 && flags & 6 != 0) {
            return Err(E::UnsupportedZip);
        }
        let size = u32_at(bytes, at + 24)?;
        let compressed = u32_at(bytes, at + 20)?;
        if size > limits.part {
            return Err(E::PartLimit);
        }
        declared = declared.checked_add(size).ok_or(E::ExpandedLimit)?;
        if declared > limits.expanded {
            return Err(E::ExpandedLimit);
        }
        if method == 0 && compressed != size {
            return Err(E::InvalidZip);
        }
        let name_len = u16_at(bytes, at + 28)?;
        // Extra fields, comments and disk offsets are excluded by this profile.
        if u16_at(bytes, at + 30)? != 0
            || u16_at(bytes, at + 32)? != 0
            || u16_at(bytes, at + 34)? != 0
        {
            return Err(E::UnsupportedZip);
        }
        let attrs = u32_at(bytes, at + 38)?;
        let kind = (attrs >> 16) & 0xf000;
        // No dirs, links, devices, privilege bits. Never uses these permissions.
        if !matches!(kind, 0 | 0x8000) || attrs & 0x10 != 0 || (attrs >> 16) & 0x0e00 != 0 {
            return Err(E::UnsupportedZip);
        }
        let next = at.checked_add(46 + name_len).ok_or(E::InvalidZip)?;
        if next > end {
            return Err(E::InvalidZip);
        }
        let raw_name = &bytes[at + 46..next];
        let name = std::str::from_utf8(raw_name).map_err(|_| E::UnsupportedPart)?;
        if !is_supported_part(name) {
            return Err(E::UnsupportedPart);
        }
        if !names.insert(name) {
            return Err(E::DuplicatePart);
        }

        let local = u32_at(bytes, at + 42)?;
        if local.checked_add(30).is_none_or(|n| n > central_start)
            || field::<4>(bytes, local)? != *b"PK\x03\x04"
            || u16_at(bytes, local + 6)? != flags
            || u16_at(bytes, local + 8)? != method
            || field::<12>(bytes, local + 14)? != field::<12>(bytes, at + 16)?
            || u16_at(bytes, local + 26)? != name_len
            || u16_at(bytes, local + 28)? != 0
        {
            return Err(E::InvalidZip);
        }
        let data_start = local.checked_add(30 + name_len).ok_or(E::InvalidZip)?;
        let data_end = data_start.checked_add(compressed).ok_or(E::InvalidZip)?;
        if data_end > central_start || bytes.get(local + 30..data_start) != Some(raw_name) {
            return Err(E::InvalidZip);
        }
        ranges.push((local, data_end));
        parts.push(Part {
            name,
            size,
            method,
            crc: u32::from_le_bytes(field(bytes, at + 16)?),
            compressed: &bytes[data_start..data_end],
        });
        at = next;
    }
    if at != end {
        return Err(E::InvalidZip);
    }
    ranges.sort_unstable();
    let mut previous_end = 0;
    for (start, finish) in ranges {
        if start != previous_end {
            return Err(E::InvalidZip);
        }
        previous_end = finish;
    }
    if previous_end != central_start {
        return Err(E::InvalidZip);
    }
    Ok(parts)
}
