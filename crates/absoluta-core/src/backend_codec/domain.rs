//! Experimental typed JSON domain contract. No listener or effect grants.
//! Decode against the checked descriptor without building a generic JSON DOM.

use super::compound::{CompoundCodecError, bytes, list, scalar, write_scalar};
use super::{
    BoundedWriter, CodecError, CodecLimits, Cursor, MAX_ARGUMENTS, MAX_REQUEST_BYTES,
    MAX_RESPONSE_BYTES, checkpoint,
};
use crate::backend_compound::{DataBudget, DataError, DataKind, DataValue};
use crate::backend_contract::ScalarKind;
use crate::backend_control::InvocationControl;
use crate::backend_domain::{
    AtomKind, AtomValue, DomainContract, DomainError, DomainKind, DomainReturn, DomainValue,
    ModelKind,
};
use crate::backend_model::{FieldValue, ModelValue, ModelValueError, NamedField};
use crate::model_schema::{MAX_MODEL_DEPTH, ModelRegistry};
use crate::types::NominalWrapper;
use crate::{RuntimeLimits, Type};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DomainCodecError {
    Scalar(CodecError),
    Compound(CompoundCodecError),
    Data(DataError),
    Domain(DomainError),
    Model(ModelValueError),
    ExpectedObject { index: usize },
    ExpectedArray { index: usize },
    UnknownField { index: usize },
    DuplicateField { index: usize, field: usize },
    MissingField { index: usize, field: usize },
    WrongVariant { index: usize },
}

impl From<CodecError> for DomainCodecError {
    fn from(error: CodecError) -> Self {
        Self::Scalar(error)
    }
}
impl From<CompoundCodecError> for DomainCodecError {
    fn from(error: CompoundCodecError) -> Self {
        Self::Compound(error)
    }
}
impl From<DataError> for DomainCodecError {
    fn from(error: DataError) -> Self {
        Self::Data(error)
    }
}
impl From<DomainError> for DomainCodecError {
    fn from(error: DomainError) -> Self {
        Self::Domain(error)
    }
}
impl From<ModelValueError> for DomainCodecError {
    fn from(error: ModelValueError) -> Self {
        Self::Model(error)
    }
}

struct Decoder<'body, 'control> {
    cursor: Cursor<'body>,
    runtime: RuntimeLimits,
    budget: DataBudget,
    control: &'control InvocationControl,
}

impl Decoder<'_, '_> {
    fn whitespace(&mut self) -> Result<(), DomainCodecError> {
        self.cursor.skip_ws(self.control)?;
        checkpoint(self.control)?;
        Ok(())
    }

    fn expect(&mut self, byte: u8) -> Result<(), DomainCodecError> {
        self.cursor.expect(byte, self.control)?;
        self.whitespace()
    }

    fn data(&mut self, index: usize, kind: DataKind) -> Result<DataValue, DomainCodecError> {
        match kind {
            DataKind::Scalar(kind) => Ok(DataValue::Scalar(scalar(
                &mut self.cursor,
                index,
                kind,
                &mut self.budget,
                self.control,
            )?)),
            DataKind::List(kind) => Ok(list(
                &mut self.cursor,
                index,
                kind,
                &mut self.budget,
                self.control,
            )?),
        }
    }

    fn key(&mut self, index: usize) -> Result<String, DomainCodecError> {
        if self.cursor.peek() != Some(b'"') {
            return Err(CodecError::InvalidJson.into());
        }
        let token = self.cursor.token(index, ScalarKind::Text, self.control)?;
        let key = serde_json::from_slice::<String>(token).map_err(|_| CodecError::InvalidJson)?;
        self.whitespace()?;
        self.expect(b':')?;
        Ok(key)
    }

    fn model<'a>(
        &mut self,
        index: usize,
        kind: ModelKind<'a>,
    ) -> Result<ModelValue<'a>, DomainCodecError> {
        if self.cursor.peek() != Some(b'{') {
            return Err(DomainCodecError::ExpectedObject { index });
        }
        self.expect(b'{')?;
        let schema = kind.schema();
        let mut seen = vec![false; schema.fields().len()];
        let mut fields = Vec::new();
        fields
            .try_reserve_exact(seen.len())
            .map_err(|_| CodecError::Allocation)?;
        if self.cursor.peek() != Some(b'}') {
            loop {
                checkpoint(self.control)?;
                let name = self.key(index)?;
                let position = schema
                    .fields()
                    .iter()
                    .position(|field| field.name() == name)
                    .ok_or(DomainCodecError::UnknownField { index })?;
                if seen[position] {
                    return Err(DomainCodecError::DuplicateField {
                        index,
                        field: position,
                    });
                }
                let value =
                    self.field(index, schema.fields()[position].ty(), kind.registry(), 1)?;
                seen[position] = true;
                fields.push(NamedField { name, value });
                self.whitespace()?;
                if self.cursor.peek() == Some(b'}') {
                    break;
                }
                self.expect(b',')?;
            }
        }
        self.expect(b'}')?;
        if let Some(field) = seen.iter().position(|value| !value) {
            return Err(DomainCodecError::MissingField { index, field });
        }
        Ok(ModelValue::construct_named_in(
            schema,
            kind.registry(),
            fields,
            self.runtime,
            self.control,
        )?)
    }

    fn field<'a>(
        &mut self,
        index: usize,
        ty: Type,
        registry: Option<&'a ModelRegistry>,
        depth: usize,
    ) -> Result<FieldValue<'a>, DomainCodecError> {
        checkpoint(self.control)?;
        if depth > MAX_MODEL_DEPTH {
            return Err(DataError::InvalidRuntimeValue.into());
        }
        self.whitespace()?;
        if let Some(kind) = DataKind::from_type(ty) {
            return Ok(FieldValue::Data(self.data(index, kind)?));
        }
        match ty {
            Type::Model(id) => {
                let registry = registry.ok_or(DataError::InvalidRuntimeValue)?;
                let schema = registry.get(id).ok_or(DataError::InvalidRuntimeValue)?;
                Ok(FieldValue::Model(Box::new(
                    self.model(index, ModelKind::in_registry(schema, registry))?,
                )))
            }
            Type::ModelList(id) => {
                let registry = registry.ok_or(DataError::InvalidRuntimeValue)?;
                let schema = registry.get(id).ok_or(DataError::InvalidRuntimeValue)?;
                if self.cursor.peek() != Some(b'[') {
                    return Err(DomainCodecError::ExpectedArray { index });
                }
                self.expect(b'[')?;
                let mut items = Vec::new();
                if self.cursor.peek() != Some(b']') {
                    loop {
                        checkpoint(self.control)?;
                        self.budget.check_list_size(index, items.len() + 1)?;
                        self.budget.list_items(index, 1)?;
                        let item = self.model(index, ModelKind::in_registry(schema, registry))?;
                        items.try_reserve(1).map_err(|_| CodecError::Allocation)?;
                        items.push(item);
                        self.whitespace()?;
                        if self.cursor.peek() == Some(b']') {
                            break;
                        }
                        self.expect(b',')?;
                    }
                }
                self.expect(b']')?;
                Ok(FieldValue::ModelList {
                    element: schema,
                    items,
                })
            }
            _ => {
                let Some(NominalWrapper::Optional(payload)) = ty.nominal_wrapper() else {
                    return Err(DataError::InvalidRuntimeValue.into());
                };
                if self.cursor.peek() == Some(b'n') {
                    let token = self.cursor.token(index, ScalarKind::Bool, self.control)?;
                    if token != b"null" {
                        return Err(CodecError::InvalidJson.into());
                    }
                    return Ok(FieldValue::Optional(None));
                }
                Ok(FieldValue::Optional(Some(Box::new(self.field(
                    index,
                    payload.ty(),
                    registry,
                    depth,
                )?))))
            }
        }
    }

    fn atom<'a>(
        &mut self,
        index: usize,
        kind: AtomKind<'a>,
    ) -> Result<AtomValue<'a>, DomainCodecError> {
        self.whitespace()?;
        match kind {
            AtomKind::Data(kind) => Ok(AtomValue::Data(self.data(index, kind)?)),
            AtomKind::Model(kind) => Ok(AtomValue::Model(self.model(index, kind)?)),
            AtomKind::ModelList(element) => {
                if self.cursor.peek() != Some(b'[') {
                    return Err(DomainCodecError::ExpectedArray { index });
                }
                self.expect(b'[')?;
                let mut items = Vec::new();
                if self.cursor.peek() != Some(b']') {
                    loop {
                        checkpoint(self.control)?;
                        self.budget.check_list_size(index, items.len() + 1)?;
                        self.budget.list_items(index, 1)?;
                        let item = self.model(index, element)?;
                        items.try_reserve(1).map_err(|_| CodecError::Allocation)?;
                        items.push(item);
                        self.whitespace()?;
                        if self.cursor.peek() == Some(b']') {
                            break;
                        }
                        self.expect(b',')?;
                    }
                }
                self.expect(b']')?;
                Ok(AtomValue::ModelList { element, items })
            }
        }
    }

    fn value<'a>(
        &mut self,
        index: usize,
        kind: DomainKind<'a>,
    ) -> Result<DomainValue<'a>, DomainCodecError> {
        self.whitespace()?;
        match kind {
            DomainKind::Atom(kind) => Ok(DomainValue::Atom(self.atom(index, kind)?)),
            DomainKind::Optional(element) => {
                let value = if self.cursor.peek() == Some(b'n') {
                    let token = self.cursor.token(index, ScalarKind::Bool, self.control)?;
                    if token != b"null" {
                        return Err(CodecError::InvalidJson.into());
                    }
                    None
                } else {
                    Some(self.atom(index, element)?)
                };
                Ok(DomainValue::Optional { element, value })
            }
            DomainKind::Result { success, failure } => {
                if self.cursor.peek() != Some(b'{') {
                    return Err(DomainCodecError::ExpectedObject { index });
                }
                self.expect(b'{')?;
                let variant = self.key(index)?;
                let outcome = match variant.as_str() {
                    "ok" => Ok(self.atom(index, success)?),
                    "fail" => Err(self.atom(index, failure)?),
                    _ => return Err(DomainCodecError::WrongVariant { index }),
                };
                self.whitespace()?;
                self.expect(b'}')?;
                Ok(DomainValue::Result {
                    success,
                    failure,
                    outcome,
                })
            }
        }
    }
}

/// Positional arguments. Byte and arity caps precede any allocation;
/// cumulative list/text budgets are charged as individual values are decoded.
pub fn decode_arguments<'a>(
    contract: &DomainContract<'a>,
    body: &[u8],
    codec: CodecLimits,
    runtime: RuntimeLimits,
    control: &InvocationControl,
) -> Result<Vec<DomainValue<'a>>, DomainCodecError> {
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
    let mut decoder = Decoder {
        cursor: Cursor {
            bytes: body,
            pos: 0,
        },
        runtime,
        budget: DataBudget::new(runtime),
        control,
    };
    decoder.whitespace()?;
    decoder.expect(b'[')?;
    let mut arguments = Vec::new();
    arguments
        .try_reserve_exact(expected.len())
        .map_err(|_| CodecError::Allocation)?;
    for (index, &kind) in expected.iter().enumerate() {
        if decoder.cursor.peek() == Some(b']') {
            return Err(CodecError::MissingArgument { index }.into());
        }
        if index != 0 {
            decoder.expect(b',')?;
        }
        arguments.push(decoder.value(index, kind)?);
        decoder.whitespace()?;
    }
    if decoder.cursor.peek() != Some(b']') {
        return Err(CodecError::ExtraArgument {
            expected: expected.len(),
        }
        .into());
    }
    decoder.expect(b']')?;
    if decoder.cursor.pos != body.len() {
        return Err(CodecError::InvalidJson.into());
    }
    contract.validate_arguments(&arguments, runtime, control)?;
    checkpoint(control)?;
    Ok(arguments)
}

fn write_data(writer: &mut BoundedWriter<'_>, value: &DataValue) -> Result<(), DomainCodecError> {
    match value {
        DataValue::Scalar(value) => write_scalar(writer, value)?,
        DataValue::List { items, .. } => {
            bytes(writer, b"[")?;
            for (index, item) in items.iter().enumerate() {
                checkpoint(writer.control)?;
                if index != 0 {
                    bytes(writer, b",")?;
                }
                write_scalar(writer, item)?;
            }
            bytes(writer, b"]")?;
        }
    }
    Ok(())
}

fn write_field(
    writer: &mut BoundedWriter<'_>,
    value: &FieldValue<'_>,
) -> Result<(), DomainCodecError> {
    checkpoint(writer.control)?;
    match value {
        FieldValue::Data(data) => write_data(writer, data),
        FieldValue::Model(model) => write_model(writer, model),
        FieldValue::ModelList { items, .. } => {
            bytes(writer, b"[")?;
            for (index, item) in items.iter().enumerate() {
                checkpoint(writer.control)?;
                if index != 0 {
                    bytes(writer, b",")?;
                }
                write_model(writer, item)?;
            }
            bytes(writer, b"]")?;
            Ok(())
        }
        FieldValue::Optional(None) => Ok(bytes(writer, b"null")?),
        FieldValue::Optional(Some(payload)) => write_field(writer, payload),
    }
}

fn write_model(
    writer: &mut BoundedWriter<'_>,
    value: &ModelValue<'_>,
) -> Result<(), DomainCodecError> {
    bytes(writer, b"{")?;
    for (index, field) in value.schema().fields().iter().enumerate() {
        checkpoint(writer.control)?;
        if index != 0 {
            bytes(writer, b",")?;
        }
        serde_json::to_writer(&mut *writer, field.name())
            .map_err(|_| writer.failure.unwrap_or(CodecError::Encoding))?;
        bytes(writer, b":")?;
        let field_value = value
            .field(field.name())
            .ok_or(DataError::InvalidRuntimeValue)?;
        write_field(writer, field_value)?;
    }
    bytes(writer, b"}")?;
    Ok(())
}

fn write_atom(
    writer: &mut BoundedWriter<'_>,
    value: &AtomValue<'_>,
) -> Result<(), DomainCodecError> {
    checkpoint(writer.control)?;
    match value {
        AtomValue::Data(value) => write_data(writer, value)?,
        AtomValue::Model(value) => write_model(writer, value)?,
        AtomValue::ModelList { items, .. } => {
            bytes(writer, b"[")?;
            for (index, item) in items.iter().enumerate() {
                checkpoint(writer.control)?;
                if index != 0 {
                    bytes(writer, b",")?;
                }
                write_model(writer, item)?;
            }
            bytes(writer, b"]")?;
        }
    }
    Ok(())
}

/// All payloads are validated before encoding into a private bounded buffer.
/// No prefix is returned if validation, serialization or cancellation fails.
pub fn encode_return(
    contract: &DomainContract<'_>,
    value: &DomainReturn<'_>,
    codec: CodecLimits,
    runtime: RuntimeLimits,
    control: &InvocationControl,
) -> Result<Vec<u8>, DomainCodecError> {
    checkpoint(control)?;
    contract.validate_return(value, runtime, control)?;
    let mut writer = BoundedWriter {
        bytes: Vec::new(),
        limit: codec.max_response_bytes.min(MAX_RESPONSE_BYTES),
        control,
        failure: None,
    };
    match value {
        DomainReturn::Unit | DomainReturn::Value(DomainValue::Optional { value: None, .. }) => {
            bytes(&mut writer, b"null")?
        }
        DomainReturn::Value(
            DomainValue::Atom(value)
            | DomainValue::Optional {
                value: Some(value), ..
            },
        ) => write_atom(&mut writer, value)?,
        DomainReturn::Value(DomainValue::Result { outcome, .. }) => {
            let (variant, value): (&[u8], _) = match outcome {
                Ok(value) => (b"{\"ok\":", value),
                Err(value) => (b"{\"fail\":", value),
            };
            bytes(&mut writer, variant)?;
            write_atom(&mut writer, value)?;
            bytes(&mut writer, b"}")?;
        }
    }
    checkpoint(control)?;
    Ok(writer.bytes)
}
