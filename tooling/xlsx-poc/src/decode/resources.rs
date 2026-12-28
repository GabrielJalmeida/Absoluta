//! Workbook-wide shared text and style resources. No allocation by XML counts.
use std::collections::BTreeSet;

use super::walker::{Signal, attr_index, only_attrs, path_is, unsigned, walk};
use super::{DecodeError as E, DecodeErrorKind as K, MAX_CELLS, MAX_FIELD_BYTES, checked_text};
use crate::xml::xml_space;

const MAX_STYLES: usize = 4096;

#[derive(Clone, Copy)]
pub(super) struct Style {
    pub numeric_general: bool,
}

#[derive(Clone, Copy)]
struct Xf {
    format: usize,
    base: usize,
    quoted: bool,
}

pub(super) fn styles(data: Option<&[u8]>, events: &mut usize) -> Result<Vec<Style>, E> {
    let Some(data) = data else {
        return Ok(vec![Style {
            numeric_general: true,
        }]);
    };
    let mut base = Vec::<Xf>::new();
    let mut cells = Vec::<Xf>::new();
    let mut base_count = None;
    let mut cell_count = None;
    let mut custom_formats = BTreeSet::<usize>::new();
    let mut custom_count = None;
    let mut seen_sections = BTreeSet::new();
    walk(data, "styleSheet", events, |p, signal| {
        match signal {
            Signal::Enter(attrs) => {
                if p.len() == 1 {
                    return Ok(());
                }
                let section = p[1].as_str();
                if p.len() == 2 {
                    if !seen_sections.insert(section.to_owned()) {
                        return Err(E::plain(K::Style));
                    }
                    if matches!(section, "cellStyleXfs" | "cellXfs" | "numFmts") {
                        let count = attr_index(attrs, "count").ok_or_else(|| E::plain(K::Style))?;
                        if count > MAX_STYLES || !only_attrs(attrs, &["count"]) {
                            return Err(E::plain(K::Style));
                        }
                        match section {
                            "cellStyleXfs" => base_count = Some(count),
                            "cellXfs" => cell_count = Some(count),
                            _ => custom_count = Some(count),
                        }
                    } else if !matches!(
                        section,
                        "fonts"
                            | "fills"
                            | "borders"
                            | "cellStyles"
                            | "tableStyles"
                            | "colors"
                            | "dxfs"
                    ) {
                        return Err(E::plain(K::Style));
                    }
                } else if matches!(section, "cellStyleXfs" | "cellXfs") {
                    if p.len() == 3 && p[2] == "xf" {
                        if !only_attrs(
                            attrs,
                            &[
                                "numFmtId",
                                "fontId",
                                "fillId",
                                "borderId",
                                "xfId",
                                "applyNumberFormat",
                                "applyFont",
                                "applyFill",
                                "applyBorder",
                                "applyAlignment",
                                "applyProtection",
                                "pivotButton",
                                "quotePrefix",
                            ],
                        ) {
                            return Err(E::plain(K::Style));
                        }
                        let fmt =
                            attr_index(attrs, "numFmtId").ok_or_else(|| E::plain(K::Style))?;
                        if section == "cellStyleXfs" && attrs.contains_key("xfId") {
                            return Err(E::plain(K::Style));
                        }
                        let parent = match attrs.get("xfId") {
                            Some(raw) => unsigned(raw).ok_or_else(|| E::plain(K::Style))?,
                            None => 0,
                        };
                        let quoted = match attrs.get("quotePrefix") {
                            Some("1" | "true") => true,
                            Some("0" | "false") | None => false,
                            _ => return Err(E::plain(K::Style)),
                        };
                        if attrs
                            .get("applyNumberFormat")
                            .is_some_and(|v| !matches!(v, "0" | "1" | "false" | "true"))
                        {
                            return Err(E::plain(K::Style));
                        }
                        let (values, declared) = if section == "cellXfs" {
                            (&mut cells, cell_count)
                        } else {
                            (&mut base, base_count)
                        };
                        if values.len() >= declared.unwrap_or(0) || values.len() >= MAX_STYLES {
                            return Err(E::plain(K::Style));
                        }
                        values.push(Xf {
                            format: fmt,
                            base: parent,
                            quoted,
                        });
                    } else if p.len() != 4
                        || p[2] != "xf"
                        || !matches!(p[3].as_str(), "alignment" | "protection")
                    {
                        return Err(E::plain(K::Style));
                    }
                } else if section == "numFmts" {
                    if p.len() != 3
                        || p[2] != "numFmt"
                        || !only_attrs(attrs, &["numFmtId", "formatCode"])
                    {
                        return Err(E::plain(K::Style));
                    }
                    let id = attr_index(attrs, "numFmtId").ok_or_else(|| E::plain(K::Style))?;
                    if id < 164
                        || attrs.get("formatCode").is_none_or(str::is_empty)
                        || custom_formats.len() >= custom_count.unwrap_or(0)
                        || !custom_formats.insert(id)
                    {
                        return Err(E::plain(K::Style));
                    }
                } else if matches!(
                    p.last().map(String::as_str),
                    Some("xf" | "numFmt" | "cellXfs" | "cellStyleXfs")
                ) {
                    return Err(E::plain(K::Style));
                }
            }
            Signal::Text(t) if !xml_space(t) => return Err(E::plain(K::Style)),
            _ => {}
        }
        Ok(())
    })?;
    if base_count != Some(base.len())
        || cell_count != Some(cells.len())
        || custom_count.unwrap_or(0) != custom_formats.len()
        || base.is_empty()
        || cells.is_empty()
    {
        return Err(E::plain(K::Style));
    }
    for xf in base.iter().chain(&cells) {
        if xf.format >= 164 && !custom_formats.contains(&xf.format) {
            return Err(E::plain(K::Style));
        }
    }
    cells
        .into_iter()
        .map(|cell| {
            let parent = base.get(cell.base).ok_or_else(|| E::plain(K::Style))?;
            Ok(Style {
                numeric_general: cell.format == 0
                    && parent.format == 0
                    && !cell.quoted
                    && !parent.quoted,
            })
        })
        .collect()
}

pub(super) fn shared_strings(
    data: Option<&[u8]>,
    events: &mut usize,
) -> Result<(Vec<String>, Option<usize>), E> {
    let Some(data) = data else {
        return Ok((Vec::new(), None));
    };
    let mut strings = Vec::new();
    let mut value = None::<String>;
    let mut explicit_text = false;
    let mut unique_count = None;
    let mut reference_count = None;
    walk(data, "sst", events, |p, signal| {
        match signal {
            Signal::Enter(attrs) => {
                if path_is(p, &["sst"]) {
                    if !only_attrs(attrs, &["xmlns", "count", "uniqueCount"]) {
                        return Err(E::plain(K::SharedString));
                    }
                    unique_count = attrs
                        .get("uniqueCount")
                        .map(|v| unsigned(v).ok_or_else(|| E::plain(K::SharedString)))
                        .transpose()?;
                    reference_count = attrs
                        .get("count")
                        .map(|v| unsigned(v).ok_or_else(|| E::plain(K::SharedString)))
                        .transpose()?;
                    if unique_count.is_some_and(|n| n > MAX_CELLS)
                        || reference_count.is_some_and(|n| n > MAX_CELLS)
                    {
                        return Err(E::plain(K::CellLimit));
                    }
                } else if path_is(p, &["sst", "si"]) && attrs.is_empty() {
                    explicit_text = false;
                    value = Some(String::new());
                } else if path_is(p, &["sst", "si", "t"])
                    && !explicit_text
                    && only_attrs(attrs, &["xml:space"])
                {
                    explicit_text = true;
                } else {
                    return Err(E::plain(K::SharedString));
                }
            }
            Signal::Text(text) => {
                if path_is(p, &["sst", "si", "t"]) {
                    let buffer = value.as_mut().ok_or_else(|| E::plain(K::SharedString))?;
                    if text.len() > MAX_FIELD_BYTES.saturating_sub(buffer.len()) {
                        return Err(E::plain(K::FieldLimit));
                    }
                    buffer.push_str(text);
                } else if !xml_space(text) {
                    return Err(E::plain(K::SharedString));
                }
            }
            Signal::Exit => {
                if path_is(p, &["sst", "si"]) {
                    if !explicit_text || strings.len() >= MAX_CELLS {
                        return Err(E::plain(K::SharedString));
                    }
                    let text = value.take().ok_or_else(|| E::plain(K::SharedString))?;
                    checked_text(&text)?;
                    strings.push(text);
                }
            }
        }
        Ok(())
    })?;
    if unique_count.is_some_and(|n| n != strings.len()) {
        return Err(E::plain(K::SharedString));
    }
    Ok((strings, reference_count))
}
