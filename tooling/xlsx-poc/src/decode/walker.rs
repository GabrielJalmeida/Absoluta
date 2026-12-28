//! A second bounded interpretation of the same guarded XML bytes.
//! Relevant SpreadsheetML elements must be unprefixed in the exact root
//! namespace, with no default-namespace reinterpretation below the root.
use quick_xml::Reader;
use quick_xml::events::Event;

use super::{DecodeError as E, DecodeErrorKind as K};
use crate::{MAX_DEPTH, MAX_EVENTS, xml};

pub(super) type Attrs<'a> = xml::Attributes<'a>;
const NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const REL_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

pub(super) enum Signal<'a> {
    Enter(&'a Attrs<'a>),
    Text(&'a str),
    Exit,
}

pub(super) fn path_is(path: &[String], expected: &[&str]) -> bool {
    path.len() == expected.len() && path.iter().map(String::as_str).eq(expected.iter().copied())
}

pub(super) fn walk(
    data: &[u8],
    root: &str,
    events: &mut usize,
    mut visit: impl FnMut(&[String], Signal<'_>) -> Result<(), E>,
) -> Result<(), E> {
    let input = std::str::from_utf8(data).map_err(|_| E::plain(K::XmlProfile))?;
    let input = input.strip_prefix('\u{feff}').unwrap_or(input);
    let mut reader = Reader::from_str(input);
    reader.config_mut().check_end_names = true;
    // Reuse one name buffer per depth rather than allocating a String
    // on every Start/Empty element. Only the live prefix is observable.
    let mut path = Vec::<String>::new();
    let mut depth = 0_usize;
    let mut root_seen = false;
    loop {
        let event = reader.read_event().map_err(|_| E::plain(K::XmlProfile))?;
        if matches!(event, Event::Eof) {
            return if depth == 0 && root_seen {
                Ok(())
            } else {
                Err(E::plain(K::XmlProfile))
            };
        }
        if *events >= MAX_EVENTS {
            return Err(E::plain(K::Guard(crate::GuardError::XmlEvents)));
        }
        *events += 1;
        let empty = matches!(&event, Event::Empty(_));
        match event {
            Event::Start(el) | Event::Empty(el) => {
                let qname = el.name();
                let name = qname.as_ref();
                if name.is_empty()
                    || name.contains(':')
                    || depth >= MAX_DEPTH
                    || !name
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
                {
                    return Err(E::plain(K::XmlProfile));
                }
                let attrs = xml::attributes(&el).map_err(E::guard)?;
                if depth == 0 {
                    if root_seen || name != root || attrs.get("xmlns") != Some(NS) {
                        return Err(E::plain(K::XmlProfile));
                    }
                    root_seen = true;
                } else if attrs.contains_key("xmlns") {
                    return Err(E::plain(K::XmlProfile));
                }
                for (key, value) in attrs.iter() {
                    if key.contains(':')
                        && !matches!(
                            (key, value),
                            ("xmlns:r", REL_NS) | ("xml:space", "preserve" | "default")
                        )
                    {
                        return Err(E::plain(K::XmlProfile));
                    }
                }
                if depth == path.len() {
                    path.push(name.to_owned());
                } else if path[depth] != name {
                    // Rows/cells repeat the same name at the same depth.
                    // Preserve names exactly; avoid rewriting unchanged buffers.
                    path[depth].clear();
                    path[depth].push_str(name);
                }
                depth += 1;
                visit(&path[..depth], Signal::Enter(&attrs))?;
                if empty {
                    visit(&path[..depth], Signal::Exit)?;
                    depth -= 1;
                }
            }
            Event::End(_) => {
                visit(&path[..depth], Signal::Exit)?;
                depth = depth
                    .checked_sub(1)
                    .ok_or_else(|| E::plain(K::XmlProfile))?;
            }
            Event::Text(text) => {
                let text: &str = text.as_ref();
                // XML 1.0 line-end normalization applies to literal text,
                // not to character references (handled in the next arm).
                if text.contains('\r') {
                    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
                    visit(&path[..depth], Signal::Text(&normalized))?;
                } else {
                    visit(&path[..depth], Signal::Text(text))?;
                }
            }
            Event::GeneralRef(reference) => {
                let reference: &str = reference.as_ref();
                let value =
                    xml::decode_reference(reference).map_err(|_| E::plain(K::XmlProfile))?;
                visit(&path[..depth], Signal::Text(value.as_ref()))?;
            }
            Event::Decl(_) | Event::Comment(_) => {}
            Event::CData(_) | Event::PI(_) | Event::DocType(_) => {
                return Err(E::plain(K::XmlProfile));
            }
            Event::Eof => unreachable!(),
        }
    }
}

pub(super) fn unsigned(value: &str) -> Option<usize> {
    if value.is_empty() || value.len() > 10 || value.len() > 1 && value.starts_with('0') {
        return None;
    }
    // At most ten decimal digits fit u64 on every target. Preserve the
    // original usize range check even on a 32-bit host.
    let mut result = 0_u64;
    for byte in value.bytes() {
        if !byte.is_ascii_digit() {
            return None;
        }
        result = result * 10 + u64::from(byte - b'0');
    }
    usize::try_from(result).ok()
}

pub(super) fn attr_index(attrs: &Attrs<'_>, name: &str) -> Option<usize> {
    unsigned(attrs.get(name)?)
}

pub(super) fn only_attrs(attrs: &Attrs<'_>, allowed: &[&str]) -> bool {
    attrs.keys().all(|k| allowed.contains(&k))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsigned_index_single_pass_matches_previous_parser() {
        let previous = |value: &str| -> Option<usize> {
            if value.is_empty()
                || value.len() > 10
                || value.len() > 1 && value.starts_with('0')
                || !value.bytes().all(|b| b.is_ascii_digit())
            {
                return None;
            }
            value.parse().ok()
        };
        for value in 0..=10_001 {
            for raw in [value.to_string(), format!("0{value}"), format!("-{value}")] {
                assert_eq!(unsigned(&raw), previous(&raw));
            }
        }
        for raw in [
            "",
            "0",
            "00",
            "01",
            "-0",
            "+1",
            " 1",
            "1 ",
            "1.0",
            "1e1",
            "1a",
            "１２",
            "4294967295",
            "4294967296",
            "9999999999",
            "10000000000",
        ] {
            assert_eq!(unsigned(raw), previous(raw), "index {raw:?}");
        }
    }

    #[test]
    fn reused_path_buffers_preserve_live_names_and_empty_events() {
        let data = format!(
            "<worksheet xmlns=\"{NS}\"><sheetData><row r='1'><c r='A1'><v>7</v></c><c r='B1'/></row><row r='2'/></sheetData><pageMargins/></worksheet>"
        );
        let mut visited = Vec::new();
        let mut events = 0;
        walk(data.as_bytes(), "worksheet", &mut events, |path, signal| {
            let path = path.join("/");
            match signal {
                Signal::Enter(_) => visited.push(format!("+{path}")),
                Signal::Exit => visited.push(format!("-{path}")),
                Signal::Text(text) => visited.push(format!("={path}:{text}")),
            }
            Ok(())
        })
        .unwrap();
        assert_eq!(
            visited,
            [
                "+worksheet",
                "+worksheet/sheetData",
                "+worksheet/sheetData/row",
                "+worksheet/sheetData/row/c",
                "+worksheet/sheetData/row/c/v",
                "=worksheet/sheetData/row/c/v:7",
                "-worksheet/sheetData/row/c/v",
                "-worksheet/sheetData/row/c",
                "+worksheet/sheetData/row/c",
                "-worksheet/sheetData/row/c",
                "-worksheet/sheetData/row",
                "+worksheet/sheetData/row",
                "-worksheet/sheetData/row",
                "-worksheet/sheetData",
                "+worksheet/pageMargins",
                "-worksheet/pageMargins",
                "-worksheet",
            ]
        );
    }
}
