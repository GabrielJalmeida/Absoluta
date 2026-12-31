//! Rust-only bounded JSON fixture for the compound descriptor.
//! Positional arguments, one level of homogeneous lists. No HTTP route
//! uses this codec. Reuse the scalar scanner, numeric rules and writer.

use super::{
    BoundedWriter, CodecError, CodecLimits, Cursor, MAX_ARGUMENTS, MAX_REQUEST_BYTES,
    MAX_RESPONSE_BYTES, checkpoint, parse_scalar,
};
use crate::RuntimeLimits;
use crate::backend_compound::{
    CompoundContract, DataBudget, DataError, DataKind, DataReturn, DataValue,
};
use crate::backend_contract::{ScalarKind, ScalarValue};
use crate::backend_control::InvocationControl;
use std::io::Write;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompoundCodecError {
    Scalar(CodecError),
    Data(DataError),
    ExpectedList { index: usize },
}

impl From<CodecError> for CompoundCodecError {
    fn from(error: CodecError) -> Self {
        Self::Scalar(error)
    }
}

impl From<DataError> for CompoundCodecError {
    fn from(error: DataError) -> Self {
        Self::Data(error)
    }
}

pub(super) fn scalar(
    cursor: &mut Cursor<'_>,
    index: usize,
    kind: ScalarKind,
    budget: &mut DataBudget,
    control: &InvocationControl,
) -> Result<ScalarValue, CompoundCodecError> {
    checkpoint(control)?;
    let token = cursor.token(index, kind, control)?;
    let value = parse_scalar(token, index, kind)?;
    checkpoint(control)?;
    budget.scalar(index, &value)?;
    Ok(value)
}

pub(super) fn list(
    cursor: &mut Cursor<'_>,
    index: usize,
    kind: ScalarKind,
    budget: &mut DataBudget,
    control: &InvocationControl,
) -> Result<DataValue, CompoundCodecError> {
    if cursor.peek() != Some(b'[') {
        return Err(CompoundCodecError::ExpectedList { index });
    }
    cursor.expect(b'[', control)?;
    cursor.skip_ws(control)?;
    let mut items = Vec::new();
    if cursor.peek() != Some(b']') {
        loop {
            checkpoint(control)?;
            budget.check_list_size(index, items.len() + 1)?;
            budget.list_items(index, 1)?;
            let value = scalar(cursor, index, kind, budget, control)?;
            items.try_reserve(1).map_err(|_| CodecError::Allocation)?;
            items.push(value);
            cursor.skip_ws(control)?;
            if cursor.peek() == Some(b']') {
                break;
            }
            cursor.expect(b',', control)?;
            cursor.skip_ws(control)?;
            if cursor.peek() == Some(b']') {
                return Err(CodecError::InvalidJson.into());
            }
        }
    }
    cursor.expect(b']', control)?;
    Ok(DataValue::List {
        element: kind,
        items,
    })
}

/// Reject malformed JSON, nested containers, coercions and excess data
/// before invocation. Check byte cap before scanning, item/text budgets
/// before retaining each decoded scalar. Only trusted callers supply body.
pub fn decode_arguments(
    contract: &CompoundContract,
    body: &[u8],
    codec: CodecLimits,
    runtime: RuntimeLimits,
    control: &InvocationControl,
) -> Result<Vec<DataValue>, CompoundCodecError> {
    checkpoint(control)?;
    let body_limit = codec.max_request_bytes.min(MAX_REQUEST_BYTES);
    if body.len() > body_limit {
        return Err(CodecError::RequestLimit { limit: body_limit }.into());
    }
    let expected = contract.parameters();
    let parameter_limit = codec.max_arguments.min(MAX_ARGUMENTS);
    if expected.len() > parameter_limit {
        return Err(CodecError::ParameterLimit {
            limit: parameter_limit,
        }
        .into());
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
    let mut budget = DataBudget::new(runtime);
    for (index, &kind) in expected.iter().enumerate() {
        checkpoint(control)?;
        cursor.skip_ws(control)?;
        if cursor.peek() == Some(b']') {
            return Err(CodecError::MissingArgument { index }.into());
        }
        if index != 0 {
            cursor.expect(b',', control)?;
            cursor.skip_ws(control)?;
        }
        let value = match kind {
            DataKind::Scalar(kind) => {
                DataValue::Scalar(scalar(&mut cursor, index, kind, &mut budget, control)?)
            }
            DataKind::List(kind) => list(&mut cursor, index, kind, &mut budget, control)?,
        };
        arguments.push(value);
    }
    cursor.skip_ws(control)?;
    if cursor.peek() == Some(b',') {
        cursor.advance(control)?;
        cursor.skip_ws(control)?;
        if matches!(cursor.peek(), None | Some(b']')) || expected.is_empty() {
            return Err(CodecError::InvalidJson.into());
        }
        return Err(CodecError::ExtraArgument {
            expected: expected.len(),
        }
        .into());
    }
    if expected.is_empty() && cursor.peek().is_some_and(|byte| byte != b']') {
        return Err(CodecError::ExtraArgument { expected: 0 }.into());
    }
    cursor.expect(b']', control)?;
    cursor.skip_ws(control)?;
    if cursor.pos != body.len() {
        return Err(CodecError::InvalidJson.into());
    }
    contract.validate_arguments(&arguments, runtime, control)?;
    checkpoint(control)?;
    Ok(arguments)
}

pub(super) fn write_scalar(
    writer: &mut BoundedWriter<'_>,
    value: &ScalarValue,
) -> Result<(), CodecError> {
    let result = match value {
        ScalarValue::Int(n) => serde_json::to_writer(&mut *writer, n),
        ScalarValue::Float(n) => serde_json::to_writer(&mut *writer, &n.get()),
        ScalarValue::Text(text) => serde_json::to_writer(&mut *writer, text),
        ScalarValue::Bool(value) => serde_json::to_writer(&mut *writer, value),
    };
    result.map_err(|_| writer.failure.unwrap_or(CodecError::Encoding))
}

pub(super) fn bytes(writer: &mut BoundedWriter<'_>, data: &[u8]) -> Result<(), CodecError> {
    writer
        .write_all(data)
        .map_err(|_| writer.failure.unwrap_or(CodecError::Encoding))
}

/// Validate the complete typed result and serialize into a bounded private
/// buffer. Do not return any partial bytes if an item or limit fails.
pub fn encode_return(
    contract: &CompoundContract,
    value: &DataReturn,
    codec: CodecLimits,
    runtime: RuntimeLimits,
    control: &InvocationControl,
) -> Result<Vec<u8>, CompoundCodecError> {
    checkpoint(control)?;
    contract.validate_return(value, runtime, control)?;
    let mut writer = BoundedWriter {
        bytes: Vec::new(),
        limit: codec.max_response_bytes.min(MAX_RESPONSE_BYTES),
        control,
        failure: None,
    };
    match value {
        DataReturn::Unit => bytes(&mut writer, b"null")?,
        DataReturn::Value(DataValue::Scalar(value)) => write_scalar(&mut writer, value)?,
        DataReturn::Value(DataValue::List { items, .. }) => {
            bytes(&mut writer, b"[")?;
            for (index, item) in items.iter().enumerate() {
                checkpoint(control)?;
                if index != 0 {
                    bytes(&mut writer, b",")?;
                }
                write_scalar(&mut writer, item)?;
            }
            bytes(&mut writer, b"]")?;
        }
    }
    checkpoint(control)?;
    Ok(writer.bytes)
}
