//! Internal owned model preview. No evaluator, public wire format, HTTP or grants.

use std::fmt;

use crate::RuntimeLimits;
use crate::Type;
use crate::backend_compound::{DataBudget, DataError, DataKind, DataValue, checkpoint};
use crate::backend_control::InvocationControl;
use crate::model_schema::{MAX_MODEL_DEPTH, ModelRegistry, ModelSchema};
use crate::types::NominalWrapper;

/// Recursive owned field value for the finite composite domain approved in
/// F6d.6c. Optional payloads are themselves finite field values; there is no
/// nested optional/list or recursive model type in the checked schema.
#[derive(Clone)]
pub enum FieldValue<'schema> {
    Data(DataValue),
    Model(Box<ModelValue<'schema>>),
    ModelList {
        element: &'schema ModelSchema,
        items: Vec<ModelValue<'schema>>,
    },
    Optional(Option<Box<FieldValue<'schema>>>),
}

impl fmt::Debug for FieldValue<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Data(value) => formatter.debug_tuple("Data").field(value).finish(),
            Self::Model(model) => formatter.debug_tuple("Model").field(model).finish(),
            Self::ModelList { element, items } => formatter
                .debug_struct("ModelList")
                .field("schema_id", &element.id())
                .field("item_count", &items.len())
                .finish_non_exhaustive(),
            Self::Optional(value) => formatter.debug_tuple("Optional").field(value).finish(),
        }
    }
}

impl PartialEq for FieldValue<'_> {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Data(a), Self::Data(b)) => a == b,
            (Self::Model(a), Self::Model(b)) => a == b,
            (
                Self::ModelList {
                    element: a_element,
                    items: a_items,
                },
                Self::ModelList {
                    element: b_element,
                    items: b_items,
                },
            ) => std::ptr::eq(*a_element, *b_element) && a_items == b_items,
            (Self::Optional(a), Self::Optional(b)) => a == b,
            _ => false,
        }
    }
}
impl Eq for FieldValue<'_> {}

pub struct NamedField<'schema> {
    pub name: String,
    pub value: FieldValue<'schema>,
}

/// Only schema indices and existing sanitized budget/type errors escape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelValueError {
    TooManyFields { limit: usize },
    UnknownField { index: usize },
    DuplicateField { field: usize },
    MissingField { field: usize },
    Data(DataError),
}

impl From<DataError> for ModelValueError {
    fn from(error: DataError) -> Self {
        Self::Data(error)
    }
}

/// Values borrow their originating checked schema and expose no mutable fields.
/// The registry, when present, proves nested nominal identity by pointer, not
/// by a structurally equal schema from another program.
#[derive(Clone)]
pub struct ModelValue<'schema> {
    schema: &'schema ModelSchema,
    registry: Option<&'schema ModelRegistry>,
    values: Vec<FieldValue<'schema>>,
}

impl PartialEq for ModelValue<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.schema, other.schema) && self.values == other.values
    }
}
impl Eq for ModelValue<'_> {}

impl fmt::Debug for ModelValue<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ModelValue")
            .field("schema_id", &self.schema.id())
            .field("field_count", &self.values.len())
            .finish_non_exhaustive()
    }
}

fn validate_field_value(
    index: usize,
    value: &FieldValue<'_>,
    ty: Type,
    registry: Option<&ModelRegistry>,
    budget: &mut DataBudget,
    control: &InvocationControl,
    depth: usize,
) -> Result<(), DataError> {
    checkpoint(control)?;
    if depth > MAX_MODEL_DEPTH {
        return Err(DataError::InvalidRuntimeValue);
    }
    match (ty, value) {
        (_, FieldValue::Data(data)) => {
            let kind = DataKind::from_type(ty).ok_or(DataError::InvalidRuntimeValue)?;
            budget.value(index, data, kind, control)
        }
        (Type::Model(id), FieldValue::Model(model)) => {
            let expected = registry
                .and_then(|registry| registry.get(id))
                .ok_or(DataError::InvalidRuntimeValue)?;
            if !model.belongs_to(expected) {
                return Err(DataError::InvalidRuntimeValue);
            }
            model.validate_in_depth(index, budget, control, depth)
        }
        (Type::ModelList(id), FieldValue::ModelList { element, items }) => {
            let expected = registry
                .and_then(|registry| registry.get(id))
                .ok_or(DataError::InvalidRuntimeValue)?;
            if !std::ptr::eq(*element, expected) {
                return Err(DataError::InvalidRuntimeValue);
            }
            budget.check_list_size(index, items.len())?;
            budget.list_items(index, items.len())?;
            for item in items {
                checkpoint(control)?;
                if !item.belongs_to(expected) {
                    return Err(DataError::InvalidRuntimeValue);
                }
                item.validate_in_depth(index, budget, control, depth)?;
            }
            Ok(())
        }
        (_, FieldValue::Optional(payload)) => {
            let Some(NominalWrapper::Optional(payload_kind)) = ty.nominal_wrapper() else {
                return Err(DataError::InvalidRuntimeValue);
            };
            match payload {
                None => Ok(()),
                Some(payload) => validate_field_value(
                    index,
                    payload,
                    payload_kind.ty(),
                    registry,
                    budget,
                    control,
                    depth,
                ),
            }
        }
        _ => Err(DataError::InvalidRuntimeValue),
    }
}

impl<'schema> ModelValue<'schema> {
    pub fn construct_named(
        schema: &'schema ModelSchema,
        fields: Vec<NamedField<'schema>>,
        limits: RuntimeLimits,
        control: &InvocationControl,
    ) -> Result<Self, ModelValueError> {
        Self::construct_named_in(schema, None, fields, limits, control)
    }

    pub fn construct_named_in(
        schema: &'schema ModelSchema,
        registry: Option<&'schema ModelRegistry>,
        fields: Vec<NamedField<'schema>>,
        limits: RuntimeLimits,
        control: &InvocationControl,
    ) -> Result<Self, ModelValueError> {
        checkpoint(control)?;
        if fields.len() > schema.fields().len() {
            return Err(ModelValueError::TooManyFields {
                limit: schema.fields().len(),
            });
        }
        let mut ordered = Vec::new();
        ordered
            .try_reserve_exact(schema.fields().len())
            .map_err(|_| DataError::Allocation)?;
        ordered.resize_with(schema.fields().len(), || None);
        let mut budget = DataBudget::new(limits);
        for (index, field) in fields.into_iter().enumerate() {
            checkpoint(control)?;
            let position = schema
                .fields()
                .iter()
                .position(|declared| declared.name() == field.name)
                .ok_or(ModelValueError::UnknownField { index })?;
            if ordered[position].is_some() {
                return Err(ModelValueError::DuplicateField { field: position });
            }
            validate_field_value(
                position,
                &field.value,
                schema.fields()[position].ty(),
                registry,
                &mut budget,
                control,
                1,
            )?;
            ordered[position] = Some(field.value);
        }
        let mut values = Vec::new();
        values
            .try_reserve_exact(ordered.len())
            .map_err(|_| DataError::Allocation)?;
        for (field, value) in ordered.into_iter().enumerate() {
            checkpoint(control)?;
            values.push(value.ok_or(ModelValueError::MissingField { field })?);
        }
        checkpoint(control)?;
        Ok(Self {
            schema,
            registry,
            values,
        })
    }

    pub(crate) fn validate_in(
        &self,
        index: usize,
        budget: &mut DataBudget,
        control: &InvocationControl,
    ) -> Result<(), DataError> {
        self.validate_in_depth(index, budget, control, 1)
    }

    fn validate_in_depth(
        &self,
        index: usize,
        budget: &mut DataBudget,
        control: &InvocationControl,
        depth: usize,
    ) -> Result<(), DataError> {
        checkpoint(control)?;
        if depth > MAX_MODEL_DEPTH || self.values.len() != self.schema.fields().len() {
            return Err(DataError::InvalidRuntimeValue);
        }
        for (field, value) in self.schema.fields().iter().zip(&self.values) {
            validate_field_value(
                index,
                value,
                field.ty(),
                self.registry,
                budget,
                control,
                depth + 1,
            )?;
        }
        checkpoint(control)
    }

    pub(crate) fn from_ordered_in(
        schema: &'schema ModelSchema,
        registry: Option<&'schema ModelRegistry>,
        values: Vec<FieldValue<'schema>>,
    ) -> Self {
        Self {
            schema,
            registry,
            values,
        }
    }

    pub(crate) fn into_ordered(self) -> Vec<FieldValue<'schema>> {
        self.values
    }

    pub fn schema(&self) -> &'schema ModelSchema {
        self.schema
    }

    pub fn registry(&self) -> Option<&'schema ModelRegistry> {
        self.registry
    }

    /// Even equal schema descriptions from another program are not identical.
    pub fn belongs_to(&self, schema: &ModelSchema) -> bool {
        std::ptr::eq(self.schema, schema)
    }

    pub fn field(&self, name: &str) -> Option<&FieldValue<'schema>> {
        let index = self
            .schema
            .fields()
            .iter()
            .position(|field| field.name() == name)?;
        self.values.get(index)
    }

    pub fn data_field(&self, name: &str) -> Option<&DataValue> {
        match self.field(name) {
            Some(FieldValue::Data(value)) => Some(value),
            _ => None,
        }
    }
}
