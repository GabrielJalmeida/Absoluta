//! Internal owned model preview. No evaluator, public wire format, HTTP or grants.

use std::fmt;

use crate::RuntimeLimits;
use crate::backend_compound::{DataBudget, DataError, DataKind, DataValue, checkpoint};
use crate::backend_control::InvocationControl;
use crate::model_schema::ModelSchema;

pub struct NamedField {
    pub name: String,
    pub value: DataValue,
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
#[derive(Clone)]
pub struct ModelValue<'schema> {
    schema: &'schema ModelSchema,
    values: Vec<DataValue>,
}

impl fmt::Debug for ModelValue<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ModelValue")
            .field("schema_id", &self.schema.id())
            .field("field_count", &self.values.len())
            .finish_non_exhaustive()
    }
}

impl<'schema> ModelValue<'schema> {
    pub fn construct_named(
        schema: &'schema ModelSchema,
        fields: Vec<NamedField>,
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
            let kind = DataKind::from_type(schema.fields()[position].ty())
                .ok_or(DataError::InvalidRuntimeValue)?;
            budget.value(position, &field.value, kind, control)?;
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
        Ok(Self { schema, values })
    }

    /// Revalidate a model against the invocation's shared budget. Construction
    /// may have used a different budget, so its earlier validation is not a
    /// substitute for charging all data at this boundary.
    pub(crate) fn validate_in(
        &self,
        index: usize,
        budget: &mut DataBudget,
        control: &InvocationControl,
    ) -> Result<(), DataError> {
        checkpoint(control)?;
        if self.values.len() != self.schema.fields().len() {
            return Err(DataError::InvalidRuntimeValue);
        }
        for (field, value) in self.schema.fields().iter().zip(&self.values) {
            let kind = DataKind::from_type(field.ty()).ok_or(DataError::InvalidRuntimeValue)?;
            budget.value(index, value, kind, control)?;
        }
        checkpoint(control)
    }

    /// Internal conversion of already checked, owned runtime fields. The
    /// caller validates against the complete domain return budget.
    pub(crate) fn from_ordered(schema: &'schema ModelSchema, values: Vec<DataValue>) -> Self {
        Self { schema, values }
    }

    pub(crate) fn into_ordered(self) -> Vec<DataValue> {
        self.values
    }

    pub fn schema(&self) -> &'schema ModelSchema {
        self.schema
    }

    /// Even equal schema descriptions from another program are not identical.
    pub fn belongs_to(&self, schema: &ModelSchema) -> bool {
        std::ptr::eq(self.schema, schema)
    }

    pub fn field(&self, name: &str) -> Option<&DataValue> {
        let index = self
            .schema
            .fields()
            .iter()
            .position(|field| field.name() == name)?;
        self.values.get(index)
    }
}
