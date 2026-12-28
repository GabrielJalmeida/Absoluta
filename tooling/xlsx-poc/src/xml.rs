//! XML event budgets and conservative package graph. Not a SpreadsheetML decoder.
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use quick_xml::Reader;
use quick_xml::escape::unescape;
use quick_xml::events::{BytesStart, Event};

use crate::{GuardError as E, Limits, is_sheet};

const PACKAGE_REL: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const OFFICE_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const SHEET_NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";

#[derive(Default)]
pub(super) struct Graph {
    defaults: BTreeSet<String>,
    overrides: BTreeSet<String>,
    root_links: BTreeMap<String, String>,
    book_links: BTreeMap<String, String>,
    sheet_ids: BTreeSet<String>,
    sheet_names: BTreeSet<String>,
    named_ids: BTreeMap<String, String>,
    numeric_sheet_ids: BTreeSet<u32>,
}

impl Graph {
    pub(super) fn finish(&self, names: &BTreeSet<&str>, sheets: usize) -> Result<(), E> {
        if !self.defaults.contains("rels") || !self.defaults.contains("xml") {
            return Err(E::InvalidManifest);
        }
        let payloads: BTreeSet<&str> = names
            .iter()
            .copied()
            .filter(|p| content_type(p).is_some())
            .collect();
        if self
            .overrides
            .iter()
            .map(String::as_str)
            .collect::<BTreeSet<_>>()
            != payloads
        {
            return Err(E::InvalidManifest);
        }
        let total_links = self.root_links.len() + self.book_links.len();
        let links: BTreeSet<&str> = self
            .root_links
            .values()
            .chain(self.book_links.values())
            .map(String::as_str)
            .collect();
        if links != payloads || total_links != links.len() {
            return Err(E::InvalidRelationship);
        }
        let linked_sheets: BTreeSet<&str> = self
            .book_links
            .iter()
            .filter(|(_, target)| is_sheet(target))
            .map(|(id, _)| id.as_str())
            .collect();
        if self.sheet_ids.len() != sheets
            || self
                .sheet_ids
                .iter()
                .map(String::as_str)
                .collect::<BTreeSet<_>>()
                != linked_sheets
        {
            return Err(E::InvalidRelationship);
        }
        Ok(())
    }

    pub(super) fn sheet_paths(&self) -> Result<BTreeMap<String, String>, E> {
        self.named_ids
            .iter()
            .map(|(name, id)| {
                let path = self.book_links.get(id).ok_or(E::InvalidRelationship)?;
                if !is_sheet(path) {
                    return Err(E::InvalidRelationship);
                }
                Ok((name.clone(), path.clone()))
            })
            .collect()
    }
}

fn content_type(part: &str) -> Option<&'static str> {
    match part {
        "xl/workbook.xml" => {
            Some("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml")
        }
        "xl/styles.xml" => {
            Some("application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml")
        }
        "xl/sharedStrings.xml" => {
            Some("application/vnd.openxmlformats-officedocument.spreadsheetml.sharedStrings+xml")
        }
        "xl/theme/theme1.xml" => Some("application/vnd.openxmlformats-officedocument.theme+xml"),
        "docProps/core.xml" => Some("application/vnd.openxmlformats-package.core-properties+xml"),
        "docProps/app.xml" => {
            Some("application/vnd.openxmlformats-officedocument.extended-properties+xml")
        }
        p if is_sheet(p) => {
            Some("application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml")
        }
        _ => None,
    }
}

fn root_spec(part: &str) -> (&'static str, &'static str) {
    match part {
        "[Content_Types].xml" => (
            "Types",
            "http://schemas.openxmlformats.org/package/2006/content-types",
        ),
        "_rels/.rels" | "xl/_rels/workbook.xml.rels" => ("Relationships", PACKAGE_REL),
        "xl/workbook.xml" => ("workbook", SHEET_NS),
        "xl/styles.xml" => ("styleSheet", SHEET_NS),
        "xl/sharedStrings.xml" => ("sst", SHEET_NS),
        "xl/theme/theme1.xml" => (
            "theme",
            "http://schemas.openxmlformats.org/drawingml/2006/main",
        ),
        "docProps/core.xml" => (
            "coreProperties",
            "http://schemas.openxmlformats.org/package/2006/metadata/core-properties",
        ),
        "docProps/app.xml" => (
            "Properties",
            "http://schemas.openxmlformats.org/officeDocument/2006/extended-properties",
        ),
        _ => ("worksheet", SHEET_NS),
    }
}

pub(super) fn valid_xml_char(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | '\u{20}'..='\u{d7ff}' | '\u{e000}'..='\u{fffd}' | '\u{10000}'..='\u{10ffff}')
}

// The input is already valid UTF-8. Surrogates and values above U+10FFFF
// are therefore impossible. XML 1.0 excludes precisely these ASCII control
// bytes and the two BMP noncharacters; other Unicode scalars remain valid.
// Scan bytes rather than decoding every scalar in long XML parts.
fn valid_xml_text(text: &str) -> bool {
    text.bytes()
        .all(|b| !matches!(b, 0..=8 | 11 | 12 | 14..=31))
        && !text.contains('\u{fffe}')
        && !text.contains('\u{ffff}')
}

// XML's five predefined entities have exactly these expansions. Avoid
// constructing a temporary "&name;" String for the common case; all numeric
// and unknown references retain quick-xml's original unescape path.
pub(super) fn decode_reference(reference: &str) -> Result<Cow<'static, str>, E> {
    let literal = match reference {
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" => "'",
        _ => {
            let encoded = format!("&{reference};");
            return unescape(&encoded)
                .map(|result| Cow::Owned(result.into_owned()))
                .map_err(|_| E::InvalidXml);
        }
    };
    Ok(Cow::Borrowed(literal))
}

pub(super) fn xml_space(text: &str) -> bool {
    text.bytes()
        .all(|b| matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
}

// The common XML element has at most four attributes. Their names and
// unescaped values can borrow the immutable input event. Large elements spill
// into a bounded ordered map; the existing 64-attribute limit still applies.
type Entry<'a> = (&'a str, Cow<'a, str>);

#[derive(Default)]
pub(super) struct Attributes<'a> {
    inline: [Option<Entry<'a>>; 4],
    extra: BTreeMap<&'a str, Cow<'a, str>>,
}

impl<'a> Attributes<'a> {
    pub(super) fn iter(&self) -> impl Iterator<Item = (&str, &str)> + '_ {
        self.inline
            .iter()
            .flatten()
            .map(|(key, value)| (*key, value.as_ref()))
            .chain(self.extra.iter().map(|(key, value)| (*key, value.as_ref())))
    }

    pub(super) fn get(&self, key: &str) -> Option<&str> {
        self.inline
            .iter()
            .flatten()
            .find_map(|(name, value)| (*name == key).then_some(value.as_ref()))
            .or_else(|| self.extra.get(key).map(Cow::as_ref))
    }

    pub(super) fn contains_key(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    pub(super) fn keys(&self) -> impl Iterator<Item = &str> + '_ {
        self.iter().map(|(key, _)| key)
    }

    pub(super) fn is_empty(&self) -> bool {
        self.inline[0].is_none()
    }

    fn insert(&mut self, key: &'a str, value: Cow<'a, str>) -> bool {
        if self.contains_key(key) {
            return false;
        }
        if let Some(slot) = self.inline.iter_mut().find(|slot| slot.is_none()) {
            *slot = Some((key, value));
        } else {
            self.extra.insert(key, value);
        }
        true
    }
}

// Exact narrow grammar for the overwhelmingly common worksheet elements.
// No entity, namespace, arbitrary key, duplicate, alternate quoting, extra
// whitespace, trailing input, Unicode or oversized value can enter this path.
// Any mismatch (including a potentially invalid suffix) delegates the entire
// original element to the unchanged full parser, never a partially parsed one.
type SimpleEntry<'a> = (&'static str, &'a str);
type SimpleAttributes<'a> = [Option<SimpleEntry<'a>>; 2];

fn simple_attributes<'a>(element: &'a BytesStart<'_>) -> Option<SimpleAttributes<'a>> {
    let raw = element.attributes_raw();
    if raw.is_empty() {
        return Some([None, None]);
    }
    // A fixed ceiling much smaller than the normal lexical limits. Larger
    // tags use the full parser, so the supported language does not narrow.
    if raw.len() > 64 {
        return None;
    }
    let qname = element.name();
    let name = qname.as_ref();
    if !matches!(name, "row" | "c") {
        return None;
    }
    let (coordinate, rest) = raw.strip_prefix(" r=\"")?.split_once('"')?;
    if coordinate.is_empty() || coordinate.len() > 15 {
        return None;
    }
    let valid_coordinate = if name == "row" {
        coordinate.bytes().all(|b| b.is_ascii_digit())
    } else {
        coordinate.bytes().all(|b| b.is_ascii_alphanumeric())
    };
    if !valid_coordinate {
        return None;
    }
    let first = Some(("r", coordinate));
    if rest.is_empty() {
        return Some([first, None]);
    }
    // Each alternative has a distinct fixed key and exactly one value.
    // These checks are lexical only. The decoder still validates coordinates,
    // row widths, style indices, type names, and all semantic constraints.
    let (key, tail) = if name == "row" {
        ("spans", rest.strip_prefix(" spans=\"")?)
    } else if let Some(tail) = rest.strip_prefix(" t=\"") {
        ("t", tail)
    } else {
        ("s", rest.strip_prefix(" s=\"")?)
    };
    let value = tail.strip_suffix('"')?;
    if value.is_empty() || value.len() > 20 {
        return None;
    }
    let valid_value = match key {
        "spans" => value.bytes().all(|b| b.is_ascii_digit() || b == b':'),
        "t" => value.bytes().all(|b| b.is_ascii_alphabetic()),
        _ => value.bytes().all(|b| b.is_ascii_digit()),
    };
    if !valid_value {
        return None;
    }
    // strip_suffix + the ASCII allowlist prove the closing quote is final
    // and unique in this value. No unescape or Unicode conversion is needed.
    Some([first, Some((key, value))])
}

// Centralize every lexical attribute check. Uniqueness is explicitly enabled
// in quick-xml even for the guard visitor that does not retain values.
fn visit_attributes<'a>(
    element: &'a BytesStart<'_>,
    mut visit: impl FnMut(&'a str, Cow<'a, str>) -> Result<(), E>,
) -> Result<(), E> {
    let mut iter = element.attributes();
    iter.with_checks(true);
    for (index, attr) in iter.enumerate() {
        if index >= 64 {
            return Err(E::XmlAttributes);
        }
        let attr = attr.map_err(|_| E::InvalidXml)?;
        let key = attr.key.into_inner();
        if key.len() > 256 || attr.value.len() > 64 * 1024 || attr.value.contains('<') {
            return Err(E::XmlAttributes);
        }
        let decoded = match attr.value {
            Cow::Borrowed(raw) => unescape(raw).map_err(|_| E::InvalidXml)?,
            Cow::Owned(raw) => Cow::Owned(unescape(&raw).map_err(|_| E::InvalidXml)?.into_owned()),
        };
        if !decoded.chars().all(valid_xml_char) {
            return Err(E::InvalidXml);
        }
        visit(key, decoded)?;
    }
    Ok(())
}

pub(super) fn attributes<'a>(element: &'a BytesStart<'_>) -> Result<Attributes<'a>, E> {
    let mut map = Attributes::default();
    if let Some(simple) = simple_attributes(element) {
        for (slot, entry) in map.inline.iter_mut().zip(simple) {
            *slot = entry.map(|(key, value)| (key, Cow::Borrowed(value)));
        }
        return Ok(map);
    }
    visit_attributes(element, |key, decoded| {
        if !map.insert(key, decoded) {
            return Err(E::InvalidXml);
        }
        Ok(())
    })?;
    Ok(map)
}

fn unsupported_attribute(key: &str) -> bool {
    key == "xml:base" || key.ends_with(":TargetMode")
}

// For a non-metadata child the guard only needs this flag. Still decode and
// validate *every* attribute, including the last one; report lexical errors
// before formula/unsupported checks, exactly as the retained-map path does.
fn guard_attributes(element: &BytesStart<'_>) -> Result<bool, E> {
    // The complete literal grammar above admits only known non-namespace
    // keys and bounded ASCII values; every other case is fully validated.
    if simple_attributes(element).is_some() {
        return Ok(false);
    }
    let mut unsupported = false;
    visit_attributes(element, |key, _| {
        unsupported |= unsupported_attribute(key);
        Ok(())
    })?;
    Ok(unsupported)
}

fn get<'a>(attrs: &'a Attributes<'_>, key: &str) -> Result<&'a str, E> {
    attrs.get(key).ok_or(E::InvalidRelationship)
}

fn process_manifest(
    local: &str,
    attrs: &Attributes<'_>,
    names: &BTreeSet<&str>,
    graph: &mut Graph,
) -> Result<(), E> {
    match local {
        "Default" => {
            let extension = get(attrs, "Extension").map_err(|_| E::InvalidManifest)?;
            let ty = get(attrs, "ContentType").map_err(|_| E::InvalidManifest)?;
            if !matches!(
                (extension, ty),
                (
                    "rels",
                    "application/vnd.openxmlformats-package.relationships+xml"
                ) | ("xml", "application/xml")
            ) || !graph.defaults.insert(extension.to_owned())
            {
                return Err(E::InvalidManifest);
            }
        }
        "Override" => {
            let p = get(attrs, "PartName")
                .map_err(|_| E::InvalidManifest)?
                .strip_prefix('/')
                .ok_or(E::InvalidManifest)?;
            let ty = get(attrs, "ContentType").map_err(|_| E::InvalidManifest)?;
            if !names.contains(p)
                || content_type(p) != Some(ty)
                || !graph.overrides.insert(p.to_owned())
            {
                return Err(E::InvalidManifest);
            }
        }
        _ => return Err(E::InvalidManifest),
    }
    Ok(())
}

fn relationship(
    part: &str,
    attrs: &Attributes<'_>,
    names: &BTreeSet<&str>,
    graph: &mut Graph,
) -> Result<(), E> {
    if attrs.get("TargetMode").is_some_and(|s| s != "Internal") {
        return Err(E::InvalidRelationship);
    }
    let raw = get(attrs, "Target")?;
    // Only exact internal package paths; no URI, escapes, traversal or OS paths.
    // A leading slash means package-root relative, not an OS path.
    let root = part == "_rels/.rels";
    let target = if let Some(p) = raw.strip_prefix('/') {
        p.to_owned()
    } else if root {
        raw.to_owned()
    } else {
        format!("xl/{raw}")
    };
    if !names.contains(target.as_str()) {
        return Err(E::InvalidRelationship);
    }
    let actual_type = get(attrs, "Type")?;
    let expected_type = match (root, target.as_str()) {
        (true, "xl/workbook.xml") => format!("{OFFICE_REL}/officeDocument"),
        (true, "docProps/core.xml") => format!("{PACKAGE_REL}/metadata/core-properties"),
        (true, "docProps/app.xml") => format!("{OFFICE_REL}/extended-properties"),
        (false, "xl/styles.xml") => format!("{OFFICE_REL}/styles"),
        (false, "xl/sharedStrings.xml") => format!("{OFFICE_REL}/sharedStrings"),
        (false, "xl/theme/theme1.xml") => format!("{OFFICE_REL}/theme"),
        (false, p) if is_sheet(p) => format!("{OFFICE_REL}/worksheet"),
        _ => return Err(E::InvalidRelationship),
    };
    if actual_type != expected_type {
        return Err(E::InvalidRelationship);
    }
    let id = get(attrs, "Id")?;
    if id.is_empty()
        || id.len() > 128
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
    {
        return Err(E::InvalidRelationship);
    }
    let links = if root {
        &mut graph.root_links
    } else {
        &mut graph.book_links
    };
    // Maximum number of accepted links is bounded by the already known legal parts.
    if links.len() >= names.len()
        || links.values().any(|v| v == &target)
        || links.insert(id.to_owned(), target).is_some()
    {
        return Err(E::InvalidRelationship);
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PartKind {
    Manifest,
    Relationships,
    Workbook,
    Other,
}

impl PartKind {
    fn of(part: &str) -> Self {
        if part == "[Content_Types].xml" {
            Self::Manifest
        } else if part.ends_with(".rels") {
            Self::Relationships
        } else if part == "xl/workbook.xml" {
            Self::Workbook
        } else {
            Self::Other
        }
    }

    fn forbids_text(self) -> bool {
        matches!(self, Self::Manifest | Self::Relationships)
    }
}

struct Scan<'a> {
    part: &'a str,
    kind: PartKind,
    names: &'a BTreeSet<&'a str>,
    graph: &'a mut Graph,
    limits: Limits,
    // Only the immediate workbook "sheets" parent is queried.
    stack: Vec<bool>,
    root_seen: bool,
    workbook_r_bound: bool,
}

impl Scan<'_> {
    fn start(&mut self, el: &BytesStart<'_>, empty: bool) -> Result<(), E> {
        if self.stack.len() >= self.limits.depth {
            return Err(E::XmlDepth);
        }
        let qname = el.name();
        let name = qname.as_ref();
        if name.is_empty() || name.len() > 256 {
            return Err(E::InvalidXml);
        }
        let local_name = el.local_name();
        let local = local_name.as_ref();
        let metadata = self.kind != PartKind::Other;
        let (attrs, unsupported) = if metadata || self.stack.is_empty() {
            let attrs = attributes(el)?;
            let unsupported = attrs.keys().any(unsupported_attribute);
            (Some(attrs), unsupported)
        } else {
            (None, guard_attributes(el)?)
        };
        // Conservative rejection based on local names, even outside the selected sheet.
        if matches!(
            local,
            "f" | "formula" | "formula1" | "formula2" | "definedName"
        ) {
            return Err(E::Formula);
        }
        if matches!(
            local,
            "externalReference"
                | "externalLink"
                | "externalBook"
                | "hyperlink"
                | "oleObject"
                | "connection"
                | "AlternateContent"
        ) {
            return Err(E::UnsupportedXml);
        }
        if unsupported {
            return Err(E::UnsupportedXml);
        }
        let Some(attrs) = attrs else {
            // Only ordinary non-root children use the streamed path.
            if !empty {
                self.stack.push(local == "sheets");
            }
            return Ok(());
        };
        // For these security-sensitive metadata parts only the unprefixed
        // SpreadsheetML/OPC subset is supported. No default namespace rebinding.
        if metadata
            && (name.contains(':') || (!self.stack.is_empty() && attrs.contains_key("xmlns")))
        {
            return Err(E::UnsupportedXml);
        }
        if self.kind == PartKind::Workbook
            && attrs.get("xmlns:r").is_some_and(|ns| ns != OFFICE_REL)
        {
            return Err(E::UnsupportedXml);
        }
        if self.stack.is_empty() {
            if self.root_seen {
                return Err(E::InvalidXml);
            }
            let (expected, namespace) = root_spec(self.part);
            let binding = name.split_once(':').map_or_else(
                || "xmlns".to_owned(),
                |(prefix, _)| format!("xmlns:{prefix}"),
            );
            if local != expected || attrs.get(&binding) != Some(namespace) {
                return Err(E::UnsupportedXml);
            }
            self.root_seen = true;
            if self.kind == PartKind::Workbook {
                self.workbook_r_bound = attrs.get("xmlns:r").is_some_and(|ns| ns == OFFICE_REL);
            }
        } else if self.kind == PartKind::Manifest {
            if self.stack.len() != 1 || !empty {
                return Err(E::InvalidManifest);
            }
            process_manifest(local, &attrs, self.names, self.graph)?;
        } else if self.kind == PartKind::Relationships {
            if self.stack.len() != 1 || local != "Relationship" || !empty {
                return Err(E::InvalidRelationship);
            }
            relationship(self.part, &attrs, self.names, self.graph)?;
        } else if self.kind == PartKind::Workbook && local == "sheet" {
            if self.stack.len() != 2 || self.stack.last().copied() != Some(true) || !empty {
                return Err(E::InvalidRelationship);
            }
            if self.graph.sheet_ids.len() >= self.limits.sheets {
                return Err(E::SheetCount);
            }
            if !self.workbook_r_bound && attrs.get("xmlns:r") != Some(OFFICE_REL) {
                return Err(E::InvalidRelationship);
            }
            let id = get(&attrs, "r:id")?;
            let sheet_name = get(&attrs, "name")?;
            let raw_sheet_id = get(&attrs, "sheetId")?;
            let numeric_id = raw_sheet_id
                .parse::<u32>()
                .map_err(|_| E::InvalidRelationship)?;
            if numeric_id == 0
                || numeric_id.to_string() != raw_sheet_id
                || !self.graph.numeric_sheet_ids.insert(numeric_id)
            {
                return Err(E::InvalidRelationship);
            }
            if sheet_name.is_empty()
                || sheet_name.chars().count() > 31
                || sheet_name.chars().any(|c| {
                    c.is_control() || matches!(c, '[' | ']' | ':' | '*' | '?' | '/' | '\\')
                })
                || sheet_name.as_bytes().windows(7).any(|w| {
                    w[0] == b'_'
                        && matches!(w[1], b'x' | b'X')
                        && w[2..6].iter().all(u8::is_ascii_hexdigit)
                        && w[6] == b'_'
                })
                || id.len() > 128
                || !self.graph.sheet_ids.insert(id.to_owned())
                || !self.graph.sheet_names.insert(sheet_name.to_lowercase())
            {
                return Err(E::InvalidRelationship);
            }
            self.graph
                .named_ids
                .insert(sheet_name.to_owned(), id.to_owned());
        }
        if !empty {
            self.stack.push(local == "sheets");
        }
        Ok(())
    }
}

pub(super) fn inspect_part(
    part: &str,
    data: &[u8],
    names: &BTreeSet<&str>,
    graph: &mut Graph,
    events: &mut usize,
    limits: Limits,
) -> Result<(), E> {
    let xml = std::str::from_utf8(data).map_err(|_| E::InvalidXml)?;
    let xml = xml.strip_prefix('\u{feff}').unwrap_or(xml);
    if !valid_xml_text(xml) {
        return Err(E::InvalidXml);
    }
    // Explicit narrow UTF-8 / XML 1.0 declaration subset; no encoding-dependent interpretation.
    let has_decl = xml.starts_with("<?xml ");
    if has_decl {
        let end = xml.find("?>").ok_or(E::InvalidXml)?;
        if !matches!(
            &xml[..end + 2],
            "<?xml version=\"1.0\"?>"
                | "<?xml version='1.0'?>"
                | "<?xml version=\"1.0\" encoding=\"UTF-8\"?>"
                | "<?xml version=\"1.0\" encoding=\"utf-8\"?>"
                | "<?xml version='1.0' encoding='UTF-8'?>"
                | "<?xml version='1.0' encoding='utf-8'?>"
                | "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>"
                | "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?>"
                | "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>"
                | "<?xml version='1.0' encoding='UTF-8' standalone='no'?>"
        ) {
            return Err(E::UnsupportedXml);
        }
    }
    let mut reader = Reader::from_str(xml);
    reader.config_mut().check_comments = true;
    reader.config_mut().check_end_names = true;
    let mut scan = Scan {
        part,
        kind: PartKind::of(part),
        names,
        graph,
        limits,
        stack: Vec::new(),
        root_seen: false,
        workbook_r_bound: false,
    };
    let mut first = true;
    loop {
        let event = reader.read_event().map_err(|_| E::InvalidXml)?;
        if matches!(event, Event::Eof) {
            return if scan.root_seen && scan.stack.is_empty() {
                Ok(())
            } else {
                Err(E::InvalidXml)
            };
        }
        if *events >= limits.events {
            return Err(E::XmlEvents);
        }
        *events += 1;
        match event {
            Event::Start(e) => scan.start(&e, false)?,
            Event::Empty(e) => scan.start(&e, true)?,
            Event::End(_) => {
                scan.stack.pop().ok_or(E::InvalidXml)?;
            }
            Event::DocType(_) | Event::PI(_) => return Err(E::UnsupportedXml),
            Event::Decl(_) if first && has_decl => {}
            Event::Decl(_) => return Err(E::InvalidXml),
            Event::Text(e) => {
                // quick-xml 0.43 emits character references separately.
                if (scan.stack.is_empty() || scan.kind.forbids_text()) && !xml_space(e.as_ref()) {
                    return Err(E::InvalidXml);
                }
                if e.contains("]]>") {
                    return Err(E::InvalidXml);
                }
            }
            Event::GeneralRef(e) => {
                if scan.stack.is_empty() || scan.kind.forbids_text() {
                    return Err(E::InvalidXml);
                }
                let reference: &str = e.as_ref();
                if reference.len() > 32 {
                    return Err(E::InvalidXml);
                }
                let decoded = decode_reference(reference)?;
                if !decoded.chars().all(valid_xml_char) {
                    return Err(E::InvalidXml);
                }
            }
            Event::CData(_) => return Err(E::UnsupportedXml),
            Event::Comment(_) => {}
            Event::Eof => unreachable!(),
        }
        first = false;
    }
}

#[cfg(test)]
mod allocation_tests {
    use super::*;
    use std::fmt::Write as _;

    fn legacy_attributes(element: &BytesStart<'_>) -> Result<BTreeMap<String, String>, E> {
        let mut map = BTreeMap::new();
        for (index, attr) in element.attributes().enumerate() {
            if index >= 64 {
                return Err(E::XmlAttributes);
            }
            let attr = attr.map_err(|_| E::InvalidXml)?;
            let key = attr.key.as_ref();
            if key.len() > 256 || attr.value.len() > 64 * 1024 || attr.value.contains('<') {
                return Err(E::XmlAttributes);
            }
            let decoded = unescape(attr.value.as_ref()).map_err(|_| E::InvalidXml)?;
            if !decoded.chars().all(valid_xml_char) {
                return Err(E::InvalidXml);
            }
            if map.insert(key.to_owned(), decoded.into_owned()).is_some() {
                return Err(E::InvalidXml);
            }
        }
        Ok(map)
    }

    fn compare(source: &str) {
        let content = source
            .strip_prefix('<')
            .and_then(|s| s.strip_suffix("/>"))
            .unwrap();
        let el = BytesStart::from_content(content, 1);
        compare_element(&el);
    }

    fn compare_element(el: &BytesStart<'_>) {
        let reference = legacy_attributes(el);
        let optimized = attributes(el).map(|map| {
            map.iter()
                .map(|(k, v)| (k.to_owned(), v.to_owned()))
                .collect::<BTreeMap<_, _>>()
        });
        assert_eq!(optimized, reference, "attributes differ");
        let expected_guard = reference.map(|map| {
            map.keys().any(|key| {
                key == "xml:base"
                    || key.rsplit(':').next() == Some("TargetMode") && key != "TargetMode"
            })
        });
        assert_eq!(
            guard_attributes(el),
            expected_guard,
            "guard attributes differ"
        );
    }

    #[test]
    fn reference_fast_path_matches_quick_xml_and_borrows_predefined_values() {
        for reference in [
            "amp", "lt", "gt", "quot", "apos", "#65", "#x41", "#x1F600", "#0", "#xFFFF", "#xD800",
            "#x110000", "#-1", "#x", "#", "", "AMP", "unknown", "amp;lt", "amp;tail", "amp; &lt",
            "&#65",
        ] {
            let encoded = format!("&{reference};");
            let expected = unescape(&encoded)
                .map(Cow::into_owned)
                .map_err(|_| E::InvalidXml);
            let actual = decode_reference(reference).map(Cow::into_owned);
            assert_eq!(actual, expected, "reference {reference:?}");
        }
        for reference in ["amp", "lt", "gt", "quot", "apos"] {
            assert!(matches!(decode_reference(reference), Ok(Cow::Borrowed(_))));
        }
    }

    #[test]
    fn byte_validation_matches_original_for_every_unicode_scalar() {
        for n in 0..=0x10ffff {
            if let Some(c) = char::from_u32(n) {
                let mut buf = [0_u8; 4];
                assert_eq!(
                    valid_xml_text(c.encode_utf8(&mut buf)),
                    valid_xml_char(c),
                    "U+{n:04X}"
                );
            }
        }
        for raw in [
            "",
            "abc",
            "João & Ana 😀",
            "\t\r\n",
            "a\u{fffe}b",
            "a\u{ffff}b",
            "a\0b",
            "a\u{b}b",
            "a\u{c}b",
            "a\u{7f}b",
            "a\u{10ffff}b",
        ] {
            assert_eq!(valid_xml_text(raw), raw.chars().all(valid_xml_char));
        }
    }

    #[test]
    fn streamed_guard_preserves_errors_and_flags() {
        for source in [
            "<e xml:base='target'/>",
            "<e p:TargetMode='Internal'/>",
            "<e TargetMode='Internal'/>",
            "<e p:q:TargetMode='Internal'/>",
            "<e p:OtherTargetMode='Internal'/>",
            "<e p:targetmode='Internal'/>",
            "<e xml:base='target' malformed='&unknown;'/>",
            "<e p:TargetMode='Internal' dup='1' dup='2'/>",
            "<e a='&#xFFFE;'/>",
            "<e a='&#xFFFF;'/>",
            "<e a='&#x10FFFF;'/>",
            "<e a='1' b='2' c='3' d='4' e='5' f='6' a='7'/>",
        ] {
            compare(source);
        }
        let mut source = String::from("<e");
        for index in 0..64 {
            write!(&mut source, " a{index}='x'").unwrap();
        }
        source.push_str(" a0='duplicate'/>");
        compare(&source);
    }

    #[test]
    fn nonmetadata_children_keep_guard_error_precedence_and_depth() {
        let inspect = |children: &str| {
            let xml = format!("<worksheet xmlns=\"{SHEET_NS}\">{children}</worksheet>");
            let mut events = 0;
            let mut graph = Graph::default();
            inspect_part(
                "xl/worksheets/sheet1.xml",
                xml.as_bytes(),
                &BTreeSet::new(),
                &mut graph,
                &mut events,
                crate::LIMITS,
            )
            .map(|()| events)
        };
        assert_eq!(inspect("<row r='1'><c r='A1'/></row>"), Ok(5));
        assert_eq!(inspect("<row xml:base='target'/>"), Err(E::UnsupportedXml));
        assert_eq!(
            inspect("<row p:TargetMode='Internal'/>"),
            Err(E::UnsupportedXml)
        );
        assert_eq!(inspect("<f xml:base='target'/>"), Err(E::Formula));
        assert_eq!(
            inspect("<f xml:base='target' a='&unknown;'/>"),
            Err(E::InvalidXml)
        );
        assert_eq!(
            inspect("<row xml:base='target' a='1' a='2'/>"),
            Err(E::InvalidXml)
        );
        assert_eq!(inspect("<row><c><f/></c></row>"), Err(E::Formula));
        assert_eq!(inspect("<row><c></row>"), Err(E::InvalidXml));
        assert_eq!(
            inspect(&format!(
                "{}{}",
                "<row>".repeat(crate::MAX_DEPTH),
                "</row>".repeat(crate::MAX_DEPTH)
            )),
            Err(E::XmlDepth)
        );
    }

    #[test]
    fn inline_and_spill_match_legacy_attributes() {
        for count in 0..=65 {
            let mut source = String::from("<e");
            for index in 0..count {
                write!(&mut source, " a{index}=\"v&amp;{index}\"").unwrap();
            }
            source.push_str("/>");
            compare(&source);
        }
    }

    #[test]
    fn borrowed_and_escaped_values_match_legacy_attributes() {
        for source in [
            "<e r='A10000' t='s'/>",
            "<e z='João &amp; Ana' a='&#xD;' b='&quot; &apos;' c='&#65;'/>",
            "<e xmlns:r='http://example.test' xml:space='preserve'/>",
            "<e a='1' a='2'/>",
            "<e a='&unknown;'/>",
            "<e a='&#0;'/>",
            "<e a='<'/>",
        ] {
            compare(source);
        }
        compare(&format!("<e {}='x'/>", "a".repeat(257)));
        compare(&format!("<e a='{}'/>", "x".repeat(64 * 1024)));
        compare(&format!("<e a='{}'/>", "x".repeat(64 * 1024 + 1)));
    }

    #[test]
    fn ordinary_attributes_do_not_allocate_owned_values_or_spill() {
        let mut reader = Reader::from_str("<e r='A1' t='s'/>");
        let Event::Empty(el) = reader.read_event().unwrap() else {
            panic!("expected empty element");
        };
        let attrs = attributes(&el).unwrap();
        assert!(attrs.extra.is_empty());
        assert!(
            attrs
                .inline
                .iter()
                .flatten()
                .all(|(_, value)| matches!(value, Cow::Borrowed(_)))
        );
        assert_eq!(attrs.get("r"), Some("A1"));
        assert_eq!(attrs.get("t"), Some("s"));
        assert_eq!(attrs.get("missing"), None);
    }

    #[test]
    fn common_literal_attributes_match_full_parser_and_borrow() {
        for (name, raw) in [
            ("v", ""),
            ("row", " r=\"1\""),
            ("row", " r=\"10001\" spans=\"1:4\""),
            ("c", " r=\"A1\""),
            ("c", " r=\"D10001\" t=\"b\""),
            ("c", " r=\"B12\" t=\"inlineStr\""),
            ("c", " r=\"A10\" s=\"123\""),
            ("c", " r=\"C123\" t=\"s\""),
        ] {
            let content = format!("{name}{raw}");
            let el = BytesStart::from_content(content.as_str(), name.len());
            assert!(simple_attributes(&el).is_some(), "{content}");
            compare_element(&el);
            let attrs = attributes(&el).unwrap();
            assert!(attrs.extra.is_empty());
            assert!(
                attrs
                    .inline
                    .iter()
                    .flatten()
                    .all(|(_, value)| matches!(value, Cow::Borrowed(_)))
            );
        }
    }

    #[test]
    fn ambiguous_or_suspicious_attributes_fall_back_in_full() {
        for (name, raw) in [
            ("other", " r=\"A1\""),
            ("x:c", " r=\"A1\""),
            ("row", " r='1'"),
            ("c", " t=\"s\" r=\"A1\""),
            ("c", " r=\"A1\" t=\"s\" s=\"0\""),
            ("c", " r=\"A1\" "),
            ("c", "  r=\"A1\""),
            ("row", "\tr=\"1\""),
            ("c", " r =\"A1\""),
            ("c", " r=\"A1\"r=\"A2\""),
            ("c", " r=\"A1\" r=\"A2\""),
            ("c", " r=\"A1\" t=\"s\" t=\"b\""),
            ("c", " r=\"A1\" xml:base=\"target\""),
            ("c", " r=\"A1\" p:TargetMode=\"External\""),
            ("c", " r=\"A1\" xmlns=\"other\""),
            ("c", " r=\"A1\" t=\"s\" junk"),
            ("c", " r=\"&#65;1\""),
            ("c", " r=\"A1\" t=\"&unknown;\""),
            ("c", " r=\"A1\" t=\"s\" a=\"&#0;\""),
            ("c", " r=\"A1\" t=\"<\""),
            ("c", " r=\"A1\" t=\"é\""),
            ("c", " r=\"A1\" t=\"s\n\""),
            ("c", " r=\"A1"),
            ("c", " r=\"A1\" t=\"s"),
            ("c", " r=\"\""),
        ] {
            let content = format!("{name}{raw}");
            let el = BytesStart::from_content(content.as_str(), name.len());
            assert!(simple_attributes(&el).is_none(), "{content}");
            compare_element(&el);
        }
        for raw in [
            format!(" r=\"{}\"", "A".repeat(65_537)),
            format!(" r=\"A1\" t=\"{}\"", "a".repeat(21)),
        ] {
            let content = format!("c{raw}");
            let el = BytesStart::from_content(content.as_str(), 1);
            assert!(simple_attributes(&el).is_none());
            compare_element(&el);
        }
    }

    #[test]
    fn literal_grammar_differential_mutations() {
        // Exercise one substitution, deletion and insertion at every byte
        // boundary of the common ASCII forms, including delimiters and suffix.
        for (name, raw) in [
            ("c", " r=\"A10001\" t=\"s\""),
            ("c", " r=\"D1\" s=\"12\""),
            ("row", " r=\"10001\" spans=\"1:4\""),
            ("c", " r=\"C1\""),
        ] {
            let check = |candidate: &[u8]| {
                let text = std::str::from_utf8(candidate).unwrap();
                let content = format!("{name}{text}");
                let el = BytesStart::from_content(content.as_str(), name.len());
                compare_element(&el);
            };
            for index in 0..=raw.len() {
                if index < raw.len() {
                    let mut deletion = raw.as_bytes().to_vec();
                    deletion.remove(index);
                    check(&deletion);
                }
                for byte in 0_u8..=127 {
                    let mut insertion = raw.as_bytes().to_vec();
                    insertion.insert(index, byte);
                    check(&insertion);
                    if index < raw.len() {
                        let mut substitution = raw.as_bytes().to_vec();
                        substitution[index] = byte;
                        check(&substitution);
                    }
                }
            }
        }
    }

    #[test]
    fn fast_prefix_never_hides_later_guard_errors() {
        let inspect = |children: &str| {
            let text = format!(
                "<worksheet xmlns=\"{SHEET_NS}\"><row r=\"1\" spans=\"1:4\"><c r=\"A1\" t=\"s\"><v>0</v></c>{children}</row></worksheet>"
            );
            let mut graph = Graph::default();
            let mut events = 0;
            inspect_part(
                "xl/worksheets/sheet1.xml",
                text.as_bytes(),
                &BTreeSet::new(),
                &mut graph,
                &mut events,
                crate::LIMITS,
            )
            .map(|()| events)
        };
        assert_eq!(inspect(""), Ok(9));
        assert_eq!(
            inspect("<c r=\"B1\" t=\"b\" xml:base=\"x\"/>"),
            Err(E::UnsupportedXml)
        );
        assert_eq!(inspect("<c r=\"B1\" t=\"b\" t=\"s\"/>"), Err(E::InvalidXml));
        assert_eq!(
            inspect("<c r=\"B1\" t=\"b\" x=\"&unknown;\"/>"),
            Err(E::InvalidXml)
        );
        assert_eq!(inspect("<c r=\"B1\"><f/></c>"), Err(E::Formula));
    }
}
