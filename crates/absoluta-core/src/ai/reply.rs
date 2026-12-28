//! Strict, bounded structured replies. No model-controlled diagnostics.

use serde::Deserializer;
use serde::de::{self, MapAccess, Visitor};
use std::fmt;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Reply {
    Category(usize),
    Abstain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ReplyError {
    Malformed,
    OutOfDomain,
}

enum Raw {
    Category(String),
    Abstain,
}

struct StrictReply;

impl<'de> Visitor<'de> for StrictReply {
    type Value = Raw;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a single classification field")
    }

    fn visit_map<M: MapAccess<'de>>(self, mut fields: M) -> Result<Raw, M::Error> {
        let result = match fields.next_key::<String>()?.as_deref() {
            Some("category") => Raw::Category(fields.next_value::<String>()?),
            Some("abstain") if fields.next_value::<bool>()? => Raw::Abstain,
            _ => return Err(de::Error::custom("invalid classification field")),
        };
        // A second key is forbidden, even if it is a duplicate of the first.
        if fields.next_key::<String>()?.is_some() {
            return Err(de::Error::custom("extra classification field"));
        }
        Ok(result)
    }
}

/// Caller has already applied the per-response and cumulative byte ceilings.
pub(super) fn decode(bytes: &[u8], allowed: &[String]) -> Result<Reply, ReplyError> {
    let text = std::str::from_utf8(bytes).map_err(|_| ReplyError::Malformed)?;
    let mut decoder = serde_json::Deserializer::from_str(text);
    let raw = decoder
        .deserialize_map(StrictReply)
        .map_err(|_| ReplyError::Malformed)?;
    decoder.end().map_err(|_| ReplyError::Malformed)?;
    match raw {
        Raw::Category(value) => allowed
            .iter()
            .position(|c| c == &value)
            .map(Reply::Category)
            .ok_or(ReplyError::OutOfDomain),
        Raw::Abstain => Ok(Reply::Abstain),
    }
}
