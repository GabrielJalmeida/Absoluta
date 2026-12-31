//! E4.3a experimental bounded scalar JSON fixture codec.
//!
//! Not a public wire contract, HTTP parser, loader, effect grant or memory
//! sandbox. A trusted caller supplies the already-checked scalar contract,
//! materialized body and control. Only a flat positional array is admitted.

pub mod compound;
pub mod domain;

use std::io::{self, Write};

use crate::backend_contract::{ReturnKind, ScalarContract, ScalarKind, ScalarReturn, ScalarValue};
use crate::backend_control::{ControlExit, InvocationControl};
use crate::{FiniteFloat, RuntimeLimits};

const MAX_REQUEST_BYTES: usize = 64 * 1024;
const MAX_RESPONSE_BYTES: usize = 256 * 1024;
const MAX_ARGUMENTS: usize = 64;
const POLL_INTERVAL: usize = 1024;

/// Experimental ceilings, independently lowerable by the trusted caller.
/// Larger requested limits never increase the built-in fixture ceilings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CodecLimits {
    pub max_request_bytes: usize,
    pub max_response_bytes: usize,
    pub max_arguments: usize,
}

impl Default for CodecLimits {
    fn default() -> Self {
        Self {
            max_request_bytes: MAX_REQUEST_BYTES,
            max_response_bytes: MAX_RESPONSE_BYTES,
            max_arguments: MAX_ARGUMENTS,
        }
    }
}

/// Redacted errors: never retain a parser error message or request bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodecError {
    Control(ControlExit),
    RequestLimit {
        limit: usize,
    },
    ResponseLimit {
        limit: usize,
    },
    ParameterLimit {
        limit: usize,
    },
    InvalidJson,
    MissingArgument {
        index: usize,
    },
    ExtraArgument {
        expected: usize,
    },
    ArgumentType {
        index: usize,
        expected: ScalarKind,
    },
    IntegerRange {
        index: usize,
    },
    FloatRange {
        index: usize,
    },
    ArgumentTextLimit {
        index: usize,
        limit: usize,
    },
    TotalArgumentTextLimit {
        index: usize,
        limit: usize,
    },
    ReturnType {
        expected: ReturnKind,
        actual: ReturnKind,
    },
    ReturnTextLimit {
        limit: usize,
    },
    Allocation,
    Encoding,
}

fn checkpoint(control: &InvocationControl) -> Result<(), CodecError> {
    control
        .reason()
        .map_or(Ok(()), |exit| Err(CodecError::Control(exit)))
}

struct Cursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn advance(&mut self, control: &InvocationControl) -> Result<(), CodecError> {
        self.pos += 1;
        if self.pos.is_multiple_of(POLL_INTERVAL) {
            checkpoint(control)?;
        }
        Ok(())
    }

    fn skip_ws(&mut self, control: &InvocationControl) -> Result<(), CodecError> {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.advance(control)?;
        }
        Ok(())
    }

    fn expect(&mut self, byte: u8, control: &InvocationControl) -> Result<(), CodecError> {
        if self.peek() != Some(byte) {
            return Err(CodecError::InvalidJson);
        }
        self.advance(control)
    }

    // Isolate one scalar token, not a general JSON parser. serde_json
    // subsequently validates the complete token (including escape syntax).
    // Reject nested containers on sight instead of recursively parsing them.
    fn token(
        &mut self,
        index: usize,
        expected: ScalarKind,
        control: &InvocationControl,
    ) -> Result<&'a [u8], CodecError> {
        let start = self.pos;
        match self.peek() {
            Some(b'[' | b'{') => return Err(CodecError::ArgumentType { index, expected }),
            Some(b']' | b'}' | b',') | None => return Err(CodecError::InvalidJson),
            Some(b'"') => {
                self.advance(control)?;
                loop {
                    match self.peek() {
                        Some(b'"') => {
                            self.advance(control)?;
                            break;
                        }
                        Some(b'\\') => {
                            self.advance(control)?;
                            if self.peek().is_none() {
                                return Err(CodecError::InvalidJson);
                            }
                            self.advance(control)?;
                        }
                        Some(_) => self.advance(control)?,
                        None => return Err(CodecError::InvalidJson),
                    }
                }
            }
            Some(_) => {
                while let Some(byte) = self.peek() {
                    if matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | b',' | b']' | b'}') {
                        break;
                    }
                    self.advance(control)?;
                }
            }
        }
        Ok(&self.bytes[start..self.pos])
    }
}

fn parse_scalar(
    token: &[u8],
    index: usize,
    expected: ScalarKind,
) -> Result<ScalarValue, CodecError> {
    let mismatch = CodecError::ArgumentType { index, expected };
    match token.first().copied() {
        Some(b'"') if expected == ScalarKind::Text => {
            let text =
                serde_json::from_slice::<String>(token).map_err(|_| CodecError::InvalidJson)?;
            Ok(ScalarValue::Text(text))
        }
        Some(b't' | b'f') if expected == ScalarKind::Bool => {
            let value =
                serde_json::from_slice::<bool>(token).map_err(|_| CodecError::InvalidJson)?;
            Ok(ScalarValue::Bool(value))
        }
        Some(b'-' | b'0'..=b'9') => {
            // RawValue validates JSON lexical syntax without converting
            // large integer tokens to f64 or constructing a JSON DOM.
            // The token is known not to start with a container.
            serde_json::from_slice::<&serde_json::value::RawValue>(token)
                .map_err(|_| CodecError::InvalidJson)?;
            let text = std::str::from_utf8(token).map_err(|_| CodecError::InvalidJson)?;
            let float_token = token.iter().any(|&b| matches!(b, b'.' | b'e' | b'E'));
            match (expected, float_token) {
                (ScalarKind::Int, false) => text
                    .parse::<i64>()
                    .map(ScalarValue::Int)
                    .map_err(|_| CodecError::IntegerRange { index }),
                (ScalarKind::Float, true) => text
                    .parse::<f64>()
                    .ok()
                    .and_then(FiniteFloat::new)
                    .map(ScalarValue::Float)
                    .ok_or(CodecError::FloatRange { index }),
                _ => Err(mismatch),
            }
        }
        _ => Err(mismatch),
    }
}

/// Decode a complete borrowed JSON fixture into owned scalar arguments.
/// Body length is checked before parsing; decoded text is bounded per
/// argument and cumulatively before retention. The caller must bound body
/// acquisition separately. JSON string decoding may use bounded scratch
/// space before the decoded-text check; this is not an allocator budget.
pub fn decode_arguments(
    contract: &ScalarContract,
    body: &[u8],
    codec: CodecLimits,
    runtime: RuntimeLimits,
    control: &InvocationControl,
) -> Result<Vec<ScalarValue>, CodecError> {
    checkpoint(control)?;
    let body_limit = codec.max_request_bytes.min(MAX_REQUEST_BYTES);
    if body.len() > body_limit {
        return Err(CodecError::RequestLimit { limit: body_limit });
    }
    let parameter_limit = codec.max_arguments.min(MAX_ARGUMENTS);
    let expected = contract.parameters();
    if expected.len() > parameter_limit {
        return Err(CodecError::ParameterLimit {
            limit: parameter_limit,
        });
    }

    let mut cursor = Cursor {
        bytes: body,
        pos: 0,
    };
    cursor.skip_ws(control)?;
    cursor.expect(b'[', control)?;
    let mut arguments = Vec::new();
    arguments
        .try_reserve_exact(expected.len())
        .map_err(|_| CodecError::Allocation)?;
    let mut text_remaining = runtime.max_total_text_bytes;
    for (index, &kind) in expected.iter().enumerate() {
        checkpoint(control)?;
        cursor.skip_ws(control)?;
        if cursor.peek() == Some(b']') {
            return Err(CodecError::MissingArgument { index });
        }
        if index != 0 {
            cursor.expect(b',', control)?;
            cursor.skip_ws(control)?;
        }
        let token = cursor.token(index, kind, control)?;
        let value = parse_scalar(token, index, kind)?;
        checkpoint(control)?;
        if let ScalarValue::Text(text) = &value {
            if text.len() > runtime.max_text_bytes {
                return Err(CodecError::ArgumentTextLimit {
                    index,
                    limit: runtime.max_text_bytes,
                });
            }
            text_remaining = text_remaining.checked_sub(text.len()).ok_or(
                CodecError::TotalArgumentTextLimit {
                    index,
                    limit: runtime.max_total_text_bytes,
                },
            )?;
        }
        arguments.push(value);
    }
    cursor.skip_ws(control)?;
    if cursor.peek() == Some(b',') {
        cursor.advance(control)?;
        cursor.skip_ws(control)?;
        if matches!(cursor.peek(), None | Some(b']')) {
            return Err(CodecError::InvalidJson);
        }
        return Err(CodecError::ExtraArgument {
            expected: expected.len(),
        });
    }
    if expected.is_empty() && cursor.peek().is_some_and(|b| b != b']') {
        return Err(CodecError::ExtraArgument { expected: 0 });
    }
    cursor.expect(b']', control)?;
    cursor.skip_ws(control)?;
    if cursor.pos != body.len() {
        return Err(CodecError::InvalidJson);
    }
    checkpoint(control)?;
    Ok(arguments)
}

struct BoundedWriter<'a> {
    bytes: Vec<u8>,
    limit: usize,
    control: &'a InvocationControl,
    failure: Option<CodecError>,
}

impl BoundedWriter<'_> {
    fn fail(&mut self, failure: CodecError) -> io::Error {
        self.failure = Some(failure);
        io::Error::other("fixture output rejected")
    }
}

impl Write for BoundedWriter<'_> {
    fn write(&mut self, chunk: &[u8]) -> io::Result<usize> {
        if self.failure.is_some() {
            return Err(io::Error::other("fixture output rejected"));
        }
        if let Err(error) = checkpoint(self.control) {
            return Err(self.fail(error));
        }
        if chunk.len() > self.limit - self.bytes.len() {
            return Err(self.fail(CodecError::ResponseLimit { limit: self.limit }));
        }
        if self.bytes.try_reserve(chunk.len()).is_err() {
            return Err(self.fail(CodecError::Allocation));
        }
        self.bytes.extend_from_slice(chunk);
        Ok(chunk.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        if self.failure.is_some() {
            return Err(io::Error::other("fixture output rejected"));
        }
        checkpoint(self.control).map_err(|error| self.fail(error))
    }
}

/// Encode only a contract-compatible scalar result (or Unit as JSON null).
/// Serialized bytes, including escaping/quotes, have an independent cap.
/// The complete buffer is returned only on success; no partial response
/// can escape through this API. Not a physical heap or network quota.
pub fn encode_return(
    contract: &ScalarContract,
    value: &ScalarReturn,
    codec: CodecLimits,
    runtime: RuntimeLimits,
    control: &InvocationControl,
) -> Result<Vec<u8>, CodecError> {
    checkpoint(control)?;
    let actual = match value {
        ScalarReturn::Unit => ReturnKind::Unit,
        ScalarReturn::Scalar(value) => ReturnKind::Scalar(value.kind()),
    };
    if actual != contract.return_kind() {
        return Err(CodecError::ReturnType {
            expected: contract.return_kind(),
            actual,
        });
    }
    let response_limit = codec.max_response_bytes.min(MAX_RESPONSE_BYTES);
    if let ScalarReturn::Scalar(ScalarValue::Text(text)) = value {
        let limit = runtime.max_text_bytes.min(runtime.max_total_text_bytes);
        if text.len() > limit {
            return Err(CodecError::ReturnTextLimit { limit });
        }
        // Quotes alone add two bytes. Reject impossibly large text before
        // handing it to the serializer (escaping can expand it further).
        if response_limit < 2 || text.len() > response_limit - 2 {
            return Err(CodecError::ResponseLimit {
                limit: response_limit,
            });
        }
    }
    let mut writer = BoundedWriter {
        bytes: Vec::new(),
        limit: response_limit,
        control,
        failure: None,
    };
    let encoded = match value {
        ScalarReturn::Unit => serde_json::to_writer(&mut writer, &()),
        ScalarReturn::Scalar(ScalarValue::Int(n)) => serde_json::to_writer(&mut writer, n),
        ScalarReturn::Scalar(ScalarValue::Float(n)) => serde_json::to_writer(&mut writer, &n.get()),
        ScalarReturn::Scalar(ScalarValue::Text(text)) => serde_json::to_writer(&mut writer, text),
        ScalarReturn::Scalar(ScalarValue::Bool(value)) => serde_json::to_writer(&mut writer, value),
    };
    encoded.map_err(|_| writer.failure.unwrap_or(CodecError::Encoding))?;
    checkpoint(control)?;
    Ok(writer.bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend_control::CancellationToken;
    use std::time::{Duration, Instant};

    #[test]
    fn writer_refuses_whole_chunk_and_latches_cancel_at_write_boundary() {
        let token = CancellationToken::new();
        let control =
            InvocationControl::new(token.clone(), Instant::now() + Duration::from_secs(60));
        let mut writer = BoundedWriter {
            bytes: Vec::new(),
            limit: 4,
            control: &control,
            failure: None,
        };
        assert_eq!(writer.write(b"ab").unwrap(), 2);
        assert!(writer.write(b"cde").is_err());
        assert_eq!(writer.failure, Some(CodecError::ResponseLimit { limit: 4 }));
        assert!(writer.write(b"cd").is_err());
        assert_eq!(writer.bytes, b"ab");

        let mut writer = BoundedWriter {
            bytes: Vec::new(),
            limit: 4,
            control: &control,
            failure: None,
        };
        assert_eq!(writer.write(b"ab").unwrap(), 2);
        token.cancel();
        assert!(writer.write(b"cd").is_err());
        assert_eq!(
            writer.failure,
            Some(CodecError::Control(ControlExit::Cancelled))
        );
        assert_eq!(writer.bytes, b"ab");
    }

    #[test]
    fn scanner_observes_control_at_chunk_boundary() {
        let token = CancellationToken::new();
        let control =
            InvocationControl::new(token.clone(), Instant::now() + Duration::from_secs(60));
        let bytes = [b' '; POLL_INTERVAL];
        let mut cursor = Cursor {
            bytes: &bytes,
            pos: POLL_INTERVAL - 2,
        };
        token.cancel();
        assert_eq!(cursor.advance(&control), Ok(()));
        assert_eq!(
            cursor.advance(&control),
            Err(CodecError::Control(ControlExit::Cancelled))
        );
    }
}
