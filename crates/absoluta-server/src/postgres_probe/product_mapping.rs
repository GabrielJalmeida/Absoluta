//! Pure mapping between storage rows and the checked estoque.Produto model.
//! It never executes a query, dispatches a route, or publishes a snapshot.
use absoluta_core::backend_compound::{DataError, DataValue};
use absoluta_core::backend_contract::ScalarValue;
use absoluta_core::backend_control::{CancellationToken, ControlExit, InvocationControl};
use absoluta_core::backend_domain::{
    AtomKind, AtomValue, DomainContract, DomainError, DomainKind, DomainReturnKind, DomainValue,
    ModelKind,
};
use absoluta_core::backend_model::{FieldValue, ModelValue, ModelValueError, NamedField};
use absoluta_core::{RuntimeLimits, ScalarType, Type};
use absoluta_postgres_port::snapshot::{MAX_ROWS, ProductRow, SnapshotLimits};
use std::collections::BTreeSet;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MappingError {
    IncompatibleSchema,
    InvalidData,
    RowLimit,
    NameLimit,
    TotalTextLimit,
    Allocation,
    Control(ControlExit),
}

impl From<DataError> for MappingError {
    fn from(error: DataError) -> Self {
        match error {
            DataError::ListLimit { .. } | DataError::TotalListLimit { .. } => Self::RowLimit,
            DataError::TextLimit { .. } => Self::NameLimit,
            DataError::TotalTextLimit { .. } => Self::TotalTextLimit,
            DataError::Allocation => Self::Allocation,
            DataError::Control(exit) => Self::Control(exit),
            _ => Self::InvalidData,
        }
    }
}

impl From<ModelValueError> for MappingError {
    fn from(error: ModelValueError) -> Self {
        match error {
            ModelValueError::Data(error) => error.into(),
            _ => Self::InvalidData,
        }
    }
}

impl From<DomainError> for MappingError {
    fn from(error: DomainError) -> Self {
        match error {
            DomainError::Data(error) => error.into(),
            _ => Self::InvalidData,
        }
    }
}

fn checkpoint(token: &CancellationToken, deadline: Instant) -> Result<(), MappingError> {
    if token.is_cancelled() {
        Err(MappingError::Control(ControlExit::Cancelled))
    } else if Instant::now() >= deadline {
        Err(MappingError::Control(ControlExit::DeadlineExceeded))
    } else {
        Ok(())
    }
}

fn same_kind(a: ModelKind<'_>, b: ModelKind<'_>) -> bool {
    a == b
        && match (a.registry(), b.registry()) {
            (Some(a), Some(b)) => std::ptr::eq(a, b),
            _ => false,
        }
}

struct RowValidation {
    limits: SnapshotLimits,
    ids: BTreeSet<i64>,
    last_ordinal: Option<i64>,
    total: usize,
}

impl RowValidation {
    fn new(count: usize, limits: SnapshotLimits) -> Result<Self, MappingError> {
        if count > limits.rows() as usize {
            return Err(MappingError::RowLimit);
        }
        Ok(Self {
            limits,
            ids: BTreeSet::new(),
            last_ordinal: None,
            total: 0,
        })
    }

    fn check(
        &mut self,
        id: i64,
        ordinal: i64,
        name: &str,
        quantity: i64,
    ) -> Result<(), MappingError> {
        if id <= 0
            || quantity < 0
            || !(0..MAX_ROWS as i64).contains(&ordinal)
            || self.last_ordinal.is_some_and(|last| last >= ordinal)
            || self.ids.contains(&id)
            || name.is_empty()
        {
            return Err(MappingError::InvalidData);
        }
        if name.len() > self.limits.name_bytes() as usize {
            return Err(MappingError::NameLimit);
        }
        let total = self
            .total
            .checked_add(name.len())
            .ok_or(MappingError::TotalTextLimit)?;
        if total > self.limits.total_bytes() as usize {
            return Err(MappingError::TotalTextLimit);
        }
        self.total = total;
        self.ids.insert(id);
        self.last_ordinal = Some(ordinal);
        Ok(())
    }
}

fn field(name: &str, value: ScalarValue) -> NamedField<'_> {
    NamedField {
        name: name.to_owned(),
        value: FieldValue::Data(DataValue::Scalar(value)),
    }
}

fn fields<'a>(item: &'a ModelValue<'_>) -> Result<(i64, &'a str, i64), MappingError> {
    match (
        item.data_field("id"),
        item.data_field("nome"),
        item.data_field("quantidade"),
    ) {
        (
            Some(DataValue::Scalar(ScalarValue::Int(id))),
            Some(DataValue::Scalar(ScalarValue::Text(name))),
            Some(DataValue::Scalar(ScalarValue::Int(quantity))),
        ) => Ok((*id, name, *quantity)),
        _ => Err(MappingError::InvalidData),
    }
}

/// Bound to the exact checked model from the gateway. Never constructed from
/// a database-provided model name or a structurally equivalent foreign model.
#[derive(Debug, Clone, Copy)]
pub struct ProductMapper<'a> {
    kind: ModelKind<'a>,
}

impl<'a> ProductMapper<'a> {
    pub(crate) fn new(kind: ModelKind<'a>) -> Result<Self, MappingError> {
        let schema = kind.schema();
        let registry = kind.registry().ok_or(MappingError::IncompatibleSchema)?;
        let expected = [
            ("id", Type::from_scalar(ScalarType::Int)),
            ("nome", Type::from_scalar(ScalarType::Text)),
            ("quantidade", Type::from_scalar(ScalarType::Int)),
        ];
        if !registry
            .get(schema.id())
            .is_some_and(|actual| std::ptr::eq(actual, schema))
            || schema.name() != "estoque.Produto"
            || schema.fields().len() != expected.len()
            || !schema
                .fields()
                .iter()
                .zip(expected)
                .all(|(actual, (name, ty))| actual.name() == name && actual.ty() == ty)
        {
            return Err(MappingError::IncompatibleSchema);
        }
        Ok(Self { kind })
    }

    /// Translate the actual caller runtime budgets into fixture SQL limits.
    /// The total-list budget is enforced even when the per-list limit is larger.
    pub fn limits(runtime: RuntimeLimits) -> SnapshotLimits {
        SnapshotLimits::new(
            runtime.max_list_items.min(runtime.max_total_list_items),
            runtime.max_text_bytes,
            runtime.max_total_text_bytes,
        )
    }

    fn validate(
        self,
        value: &DomainValue<'_>,
        limits: RuntimeLimits,
        control: &InvocationControl,
    ) -> Result<(), MappingError> {
        let DomainValue::Atom(AtomValue::ModelList { element, items }) = value else {
            return Err(MappingError::IncompatibleSchema);
        };
        if !same_kind(self.kind, *element) {
            return Err(MappingError::IncompatibleSchema);
        }
        for item in items {
            if !item.belongs_to(self.kind.schema())
                || !item
                    .registry()
                    .zip(self.kind.registry())
                    .is_some_and(|(a, b)| std::ptr::eq(a, b))
            {
                return Err(MappingError::IncompatibleSchema);
            }
        }
        DomainContract::new(
            vec![DomainKind::Atom(AtomKind::ModelList(self.kind))],
            DomainReturnKind::Unit,
        )
        .validate_arguments(std::slice::from_ref(value), limits, control)?;
        Ok(())
    }

    /// Check storage invariants and all aggregate bounds before constructing
    /// checked models. The Core then revalidates the complete argument.
    pub fn decode_rows(
        self,
        rows: Vec<ProductRow>,
        runtime: RuntimeLimits,
        token: &CancellationToken,
        deadline: Instant,
    ) -> Result<DomainValue<'a>, MappingError> {
        checkpoint(token, deadline)?;
        let mut validation = RowValidation::new(rows.len(), Self::limits(runtime))?;
        for row in &rows {
            checkpoint(token, deadline)?;
            validation.check(row.id, row.ordinal, &row.name, row.quantity)?;
        }
        let control = InvocationControl::new(token.clone(), deadline);
        let mut items = Vec::new();
        items
            .try_reserve_exact(rows.len())
            .map_err(|_| MappingError::Allocation)?;
        for row in rows {
            checkpoint(token, deadline)?;
            let item = ModelValue::construct_named_in(
                self.kind.schema(),
                self.kind.registry(),
                vec![
                    field("id", ScalarValue::Int(row.id)),
                    field("nome", ScalarValue::Text(row.name)),
                    field("quantidade", ScalarValue::Int(row.quantity)),
                ],
                runtime,
                &control,
            )?;
            items.push(item);
        }
        let value = DomainValue::Atom(AtomValue::ModelList {
            element: self.kind,
            items,
        });
        self.validate(&value, runtime, &control)?;
        checkpoint(token, deadline)?;
        Ok(value)
    }

    /// Revalidate a checked list without allocating a storage snapshot.
    pub(crate) fn validate_product_list(
        self,
        value: &DomainValue<'_>,
        runtime: RuntimeLimits,
        token: &CancellationToken,
        deadline: Instant,
    ) -> Result<(), MappingError> {
        checkpoint(token, deadline)?;
        let DomainValue::Atom(AtomValue::ModelList { items, .. }) = value else {
            return Err(MappingError::IncompatibleSchema);
        };
        let mut validation = RowValidation::new(items.len(), Self::limits(runtime))?;
        let control = InvocationControl::new(token.clone(), deadline);
        self.validate(value, runtime, &control)?;
        for (ordinal, item) in items.iter().enumerate() {
            checkpoint(token, deadline)?;
            let (id, name, quantity) = fields(item)?;
            validation.check(id, ordinal as i64, name, quantity)?;
        }
        checkpoint(token, deadline)?;
        Ok(())
    }

    /// Prepare exact typed values for write binds; this does not write.
    /// Ordinals are list positions, not domain fields or public identities.
    pub fn encode_rows(
        self,
        value: &DomainValue<'_>,
        runtime: RuntimeLimits,
        token: &CancellationToken,
        deadline: Instant,
    ) -> Result<Vec<ProductRow>, MappingError> {
        self.validate_product_list(value, runtime, token, deadline)?;
        let DomainValue::Atom(AtomValue::ModelList { items, .. }) = value else {
            return Err(MappingError::IncompatibleSchema);
        };
        let mut rows = Vec::new();
        rows.try_reserve_exact(items.len())
            .map_err(|_| MappingError::Allocation)?;
        for (ordinal, item) in items.iter().enumerate() {
            checkpoint(token, deadline)?;
            let (id, name, quantity) = fields(item)?;
            let mut owned = String::new();
            owned
                .try_reserve_exact(name.len())
                .map_err(|_| MappingError::Allocation)?;
            owned.push_str(name);
            rows.push(ProductRow {
                id,
                ordinal: ordinal as i64,
                name: owned,
                quantity,
            });
        }
        checkpoint(token, deadline)?;
        Ok(rows)
    }
}
