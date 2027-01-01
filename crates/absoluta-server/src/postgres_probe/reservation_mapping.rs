//! Host-only nominal mapping for the existing pure reservation fixture.
//! No I/O, publication, HTTP route, retry, SQL or worker capability.
use super::MappingError;
use absoluta_core::backend_compound::{DataKind, DataValue};
use absoluta_core::backend_contract::{ScalarKind, ScalarValue};
use absoluta_core::backend_control::{CancellationToken, ControlExit, InvocationControl};
use absoluta_core::backend_domain::{
    AtomKind, AtomValue, DomainContract, DomainKind, DomainReturn, DomainReturnKind, DomainValue,
    ModelKind,
};
use absoluta_core::backend_model::{FieldValue, ModelValue, NamedField};
use absoluta_core::backend_project::ModuleProject;
use absoluta_core::{RuntimeLimits, ScalarType, Type};
use absoluta_postgres_port::FixtureScope;
use absoluta_postgres_port::reservation::{Hold, MAX_HOLDS, ReservationSnapshot};
use std::time::Instant;

const MODULE: &str = "reservas";
const NUMBER: AtomKind<'static> = AtomKind::Data(DataKind::Scalar(ScalarKind::Int));
const TEXT: AtomKind<'static> = AtomKind::Data(DataKind::Scalar(ScalarKind::Text));

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReservationCommand {
    Reserve { id: i64, quantity: i64 },
    Cancel { id: i64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReservationRejection {
    InvalidCommand,
    Duplicate,
    Capacity,
    InsufficientStock,
    AlreadyCancelled,
    NotFound,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReservationEvaluation {
    Candidate(ReservationSnapshot),
    Rejected(ReservationRejection),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReservationEvaluationError {
    Mapping(MappingError),
    InvalidStored,
    InvalidCandidate,
    Invocation,
}

impl From<MappingError> for ReservationEvaluationError {
    fn from(value: MappingError) -> Self {
        Self::Mapping(value)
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

fn same_kind(left: ModelKind<'_>, right: ModelKind<'_>) -> bool {
    left == right
        && left
            .registry()
            .zip(right.registry())
            .is_some_and(|(a, b)| std::ptr::eq(a, b))
}

fn exact_model(
    kind: ModelKind<'_>,
    name: &str,
    expected: &[(&str, Type)],
) -> Result<(), MappingError> {
    let schema = kind.schema();
    let registry = kind.registry().ok_or(MappingError::IncompatibleSchema)?;
    if !registry
        .get(schema.id())
        .is_some_and(|actual| std::ptr::eq(actual, schema))
        || schema.name() != name
        || schema.fields().len() != expected.len()
        || !schema
            .fields()
            .iter()
            .zip(expected)
            .all(|(actual, (name, ty))| actual.name() == *name && actual.ty() == *ty)
    {
        return Err(MappingError::IncompatibleSchema);
    }
    Ok(())
}

fn int_field(name: &str, value: i64) -> NamedField<'_> {
    NamedField {
        name: name.to_owned(),
        value: FieldValue::Data(DataValue::Scalar(ScalarValue::Int(value))),
    }
}

fn int_argument(value: i64) -> DomainValue<'static> {
    DomainValue::Atom(AtomValue::Data(DataValue::Scalar(ScalarValue::Int(value))))
}

fn int_value(item: &ModelValue<'_>, field: &str) -> Result<i64, MappingError> {
    match item.data_field(field) {
        Some(DataValue::Scalar(ScalarValue::Int(value))) => Ok(*value),
        _ => Err(MappingError::InvalidData),
    }
}

fn nominal(item: &ModelValue<'_>, kind: ModelKind<'_>) -> Result<(), MappingError> {
    if !item.belongs_to(kind.schema())
        || !item
            .registry()
            .zip(kind.registry())
            .is_some_and(|(a, b)| std::ptr::eq(a, b))
    {
        return Err(MappingError::IncompatibleSchema);
    }
    Ok(())
}

fn command_matches(
    old: &ReservationSnapshot,
    next: &ReservationSnapshot,
    command: ReservationCommand,
) -> bool {
    if old.scope != next.scope || old.product_id != next.product_id || old.total != next.total {
        return false;
    }
    match command {
        ReservationCommand::Reserve { id, quantity } => {
            next.holds.len() == old.holds.len() + 1
                && next.holds.starts_with(&old.holds)
                && next
                    .holds
                    .last()
                    .is_some_and(|h| h.id == id && h.quantity == quantity && h.active)
        }
        ReservationCommand::Cancel { id } => {
            let mut changed = false;
            if old.holds.len() != next.holds.len() {
                return false;
            }
            for (before, after) in old.holds.iter().zip(&next.holds) {
                if before == after {
                    continue;
                }
                if changed
                    || before.id != id
                    || after.id != id
                    || before.ordinal != after.ordinal
                    || before.quantity != after.quantity
                    || !before.active
                    || after.active
                {
                    return false;
                }
                changed = true;
            }
            changed
        }
    }
}

/// Binds the exact model/registry from a trusted, already checked project.
/// Accepts only the closed reserve/cancel exports; no caller-selected root.
pub struct ReservationEvaluator<'a> {
    project: &'a ModuleProject,
    state: ModelKind<'a>,
    hold: ModelKind<'a>,
}

impl<'a> ReservationEvaluator<'a> {
    pub fn new(project: &'a ModuleProject) -> Result<Self, MappingError> {
        let contract = project
            .export_domain_contract(MODULE, MODULE, "reservar")
            .map_err(|_| MappingError::IncompatibleSchema)?;
        let [DomainKind::Atom(AtomKind::Model(state)), a, b] = contract.parameters() else {
            return Err(MappingError::IncompatibleSchema);
        };
        let state = *state;
        if *a != DomainKind::Atom(NUMBER) || *b != DomainKind::Atom(NUMBER) {
            return Err(MappingError::IncompatibleSchema);
        }
        let registry = state.registry().ok_or(MappingError::IncompatibleSchema)?;
        let fields = state.schema().fields();
        let [_, _, list] = fields else {
            return Err(MappingError::IncompatibleSchema);
        };
        let Type::ModelList(hold_id) = list.ty() else {
            return Err(MappingError::IncompatibleSchema);
        };
        let hold = ModelKind::in_registry(
            registry
                .get(hold_id)
                .ok_or(MappingError::IncompatibleSchema)?,
            registry,
        );
        let int = Type::from_scalar(ScalarType::Int);
        let bool_type = Type::from_scalar(ScalarType::Bool);
        exact_model(
            state,
            "reservas.EstadoEstoque",
            &[
                ("produto_id", int),
                ("quantidade_total", int),
                ("reservas", Type::ModelList(hold_id)),
            ],
        )?;
        exact_model(
            hold,
            "reservas.Reserva",
            &[("id", int), ("quantidade", int), ("ativa", bool_type)],
        )?;
        let cancel = project
            .export_domain_contract(MODULE, MODULE, "cancelar")
            .map_err(|_| MappingError::IncompatibleSchema)?;
        let [DomainKind::Atom(AtomKind::Model(cancel_state)), cancel_id] = cancel.parameters()
        else {
            return Err(MappingError::IncompatibleSchema);
        };
        if !same_kind(state, *cancel_state) || *cancel_id != DomainKind::Atom(NUMBER) {
            return Err(MappingError::IncompatibleSchema);
        }
        for actual in [contract.return_kind(), cancel.return_kind()] {
            let DomainReturnKind::Value(DomainKind::Result {
                success: AtomKind::Model(return_state),
                failure,
            }) = actual
            else {
                return Err(MappingError::IncompatibleSchema);
            };
            if !same_kind(state, return_state) || failure != TEXT {
                return Err(MappingError::IncompatibleSchema);
            }
        }
        Ok(Self {
            project,
            state,
            hold,
        })
    }

    fn decode(
        &self,
        snapshot: &ReservationSnapshot,
        runtime: RuntimeLimits,
        control: &InvocationControl,
        token: &CancellationToken,
        deadline: Instant,
    ) -> Result<DomainValue<'a>, ReservationEvaluationError> {
        checkpoint(token, deadline)?;
        snapshot
            .available()
            .map_err(|_| ReservationEvaluationError::InvalidStored)?;
        if snapshot.holds.len() > runtime.max_list_items.min(runtime.max_total_list_items) {
            return Err(MappingError::RowLimit.into());
        }
        let mut items = Vec::new();
        items
            .try_reserve_exact(snapshot.holds.len())
            .map_err(|_| MappingError::Allocation)?;
        for hold in &snapshot.holds {
            checkpoint(token, deadline)?;
            items.push(
                ModelValue::construct_named_in(
                    self.hold.schema(),
                    self.hold.registry(),
                    vec![
                        int_field("id", hold.id),
                        int_field("quantidade", hold.quantity),
                        NamedField {
                            name: "ativa".to_owned(),
                            value: FieldValue::Data(DataValue::Scalar(ScalarValue::Bool(
                                hold.active,
                            ))),
                        },
                    ],
                    runtime,
                    control,
                )
                .map_err(MappingError::from)?,
            );
        }
        let value = ModelValue::construct_named_in(
            self.state.schema(),
            self.state.registry(),
            vec![
                int_field("produto_id", snapshot.product_id),
                int_field("quantidade_total", snapshot.total),
                NamedField {
                    name: "reservas".to_owned(),
                    value: FieldValue::ModelList {
                        element: self.hold.schema(),
                        items,
                    },
                },
            ],
            runtime,
            control,
        )
        .map_err(MappingError::from)?;
        let domain = DomainValue::Atom(AtomValue::Model(value));
        DomainContract::new(
            vec![DomainKind::Atom(AtomKind::Model(self.state))],
            DomainReturnKind::Unit,
        )
        .validate_arguments(std::slice::from_ref(&domain), runtime, control)
        .map_err(MappingError::from)?;
        checkpoint(token, deadline)?;
        Ok(domain)
    }

    fn encode(
        &self,
        item: &ModelValue<'_>,
        scope: FixtureScope,
        token: &CancellationToken,
        deadline: Instant,
    ) -> Result<ReservationSnapshot, ReservationEvaluationError> {
        checkpoint(token, deadline)?;
        nominal(item, self.state)?;
        let Some(FieldValue::ModelList { element, items }) = item.field("reservas") else {
            return Err(MappingError::InvalidData.into());
        };
        if !std::ptr::eq(*element, self.hold.schema()) {
            return Err(MappingError::IncompatibleSchema.into());
        }
        if items.len() > MAX_HOLDS {
            return Err(MappingError::RowLimit.into());
        }
        let mut holds = Vec::new();
        holds
            .try_reserve_exact(items.len())
            .map_err(|_| MappingError::Allocation)?;
        for (ordinal, hold) in items.iter().enumerate() {
            checkpoint(token, deadline)?;
            nominal(hold, self.hold)?;
            let Some(DataValue::Scalar(ScalarValue::Bool(active))) = hold.data_field("ativa")
            else {
                return Err(MappingError::InvalidData.into());
            };
            holds.push(Hold {
                id: int_value(hold, "id")?,
                ordinal: ordinal as i64,
                quantity: int_value(hold, "quantidade")?,
                active: *active,
            });
        }
        let snapshot = ReservationSnapshot {
            scope,
            product_id: int_value(item, "produto_id")?,
            total: int_value(item, "quantidade_total")?,
            holds,
        };
        snapshot
            .available()
            .map_err(|_| ReservationEvaluationError::InvalidCandidate)?;
        checkpoint(token, deadline)?;
        Ok(snapshot)
    }

    /// Evaluate a candidate with the existing pure checked fixture. Never
    /// publish it. The scope and ordinal are storage metadata, not .abs fields.
    pub fn evaluate(
        &self,
        old: &ReservationSnapshot,
        command: ReservationCommand,
        runtime: RuntimeLimits,
        token: &CancellationToken,
        deadline: Instant,
    ) -> Result<ReservationEvaluation, ReservationEvaluationError> {
        let control = InvocationControl::new(token.clone(), deadline);
        let input = self.decode(old, runtime, &control, token, deadline)?;
        let (root, args) = match command {
            ReservationCommand::Reserve { id, quantity } => (
                "reservar",
                vec![input, int_argument(id), int_argument(quantity)],
            ),
            ReservationCommand::Cancel { id } => ("cancelar", vec![input, int_argument(id)]),
        };
        let report = self
            .project
            .invoke_domain_export(MODULE, MODULE, root, args, runtime, &control);
        checkpoint(token, deadline)?;
        let returned = report
            .map_err(|_| ReservationEvaluationError::Invocation)?
            .outcome
            .map_err(|_| ReservationEvaluationError::Invocation)?;
        // Revalidate returned shape and runtime limits independently of the
        // interpreter; do not accept arbitrary failure text or other models.
        DomainContract::new(
            vec![],
            DomainReturnKind::Value(DomainKind::Result {
                success: AtomKind::Model(self.state),
                failure: TEXT,
            }),
        )
        .validate_return(&returned, runtime, &control)
        .map_err(MappingError::from)?;
        let DomainReturn::Value(DomainValue::Result {
            success: AtomKind::Model(state),
            failure,
            outcome,
        }) = returned
        else {
            return Err(MappingError::IncompatibleSchema.into());
        };
        if !same_kind(state, self.state) || failure != TEXT {
            return Err(MappingError::IncompatibleSchema.into());
        }
        let result = match outcome {
            Ok(AtomValue::Model(value)) => {
                let candidate = self.encode(&value, old.scope, token, deadline)?;
                if !command_matches(old, &candidate, command) {
                    return Err(ReservationEvaluationError::InvalidCandidate);
                }
                ReservationEvaluation::Candidate(candidate)
            }
            Err(AtomValue::Data(DataValue::Scalar(ScalarValue::Text(reason)))) => {
                let rejection = match reason.as_str() {
                    "reserva invalida" => ReservationRejection::InvalidCommand,
                    "reserva duplicada" => ReservationRejection::Duplicate,
                    "limite da fixture" => ReservationRejection::Capacity,
                    "Sem estoque" => ReservationRejection::InsufficientStock,
                    "reserva ja cancelada" => ReservationRejection::AlreadyCancelled,
                    "reserva nao encontrada" => ReservationRejection::NotFound,
                    _ => return Err(ReservationEvaluationError::InvalidCandidate),
                };
                ReservationEvaluation::Rejected(rejection)
            }
            _ => return Err(MappingError::IncompatibleSchema.into()),
        };
        checkpoint(token, deadline)?;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    const SOURCE: &str = include_str!("../../fixtures/stock_reservation_poc.abs");
    // This module is at src/postgres_probe/reservation_mapping.rs; the fixture
    // path is relative to this source file and no user source is loaded.

    fn project(source: &str) -> ModuleProject {
        ModuleProject::load_with(
            MODULE,
            &["reservar", "cancelar", "disponivel"],
            |name, max| {
                (name == "reservas.abs" && source.len() <= max).then(|| source.as_bytes().to_vec())
            },
        )
        .unwrap()
    }

    fn hold(id: i64, ordinal: i64, quantity: i64, active: bool) -> Hold {
        Hold {
            id,
            ordinal,
            quantity,
            active,
        }
    }

    fn snapshot(scope: FixtureScope, total: i64, holds: Vec<Hold>) -> ReservationSnapshot {
        ReservationSnapshot {
            scope,
            product_id: 1,
            total,
            holds,
        }
    }

    fn eval(
        evaluator: &ReservationEvaluator<'_>,
        state: &ReservationSnapshot,
        command: ReservationCommand,
    ) -> Result<ReservationEvaluation, ReservationEvaluationError> {
        evaluator.evaluate(
            state,
            command,
            RuntimeLimits::default(),
            &CancellationToken::new(),
            Instant::now() + Duration::from_secs(5),
        )
    }

    #[test]
    fn mapped_checked_reserve_cancel_keeps_scope_order_and_total() {
        let project = project(SOURCE);
        let evaluator = ReservationEvaluator::new(&project).unwrap();
        let initial = snapshot(FixtureScope::B, i64::MAX, vec![hold(1, 0, i64::MAX, false)]);
        let ReservationEvaluation::Candidate(active) = eval(
            &evaluator,
            &initial,
            ReservationCommand::Reserve {
                id: 2,
                quantity: i64::MAX,
            },
        )
        .unwrap() else {
            panic!("candidate required");
        };
        assert_eq!(
            active,
            snapshot(
                FixtureScope::B,
                i64::MAX,
                vec![hold(1, 0, i64::MAX, false), hold(2, 1, i64::MAX, true)]
            )
        );
        assert_eq!(active.available(), Ok(0));
        assert_eq!(
            eval(
                &evaluator,
                &active,
                ReservationCommand::Reserve { id: 3, quantity: 1 }
            ),
            Ok(ReservationEvaluation::Rejected(
                ReservationRejection::InsufficientStock
            ))
        );
        let ReservationEvaluation::Candidate(cancelled) =
            eval(&evaluator, &active, ReservationCommand::Cancel { id: 2 }).unwrap()
        else {
            panic!("candidate required");
        };
        assert_eq!(
            cancelled,
            snapshot(
                FixtureScope::B,
                i64::MAX,
                vec![hold(1, 0, i64::MAX, false), hold(2, 1, i64::MAX, false)]
            )
        );
        assert_eq!(cancelled.available(), Ok(i64::MAX));
        assert_eq!(initial.holds.len(), 1);
        assert!(active.holds[1].active);
    }

    #[test]
    fn domain_rejections_remain_closed_and_never_yield_candidate() {
        let project = project(SOURCE);
        let evaluator = ReservationEvaluator::new(&project).unwrap();
        let active = snapshot(
            FixtureScope::A,
            10,
            vec![hold(1, 0, 3, true), hold(2, 1, 1, false)],
        );
        for (command, reason) in [
            (
                ReservationCommand::Reserve { id: 0, quantity: 1 },
                ReservationRejection::InvalidCommand,
            ),
            (
                ReservationCommand::Reserve { id: 3, quantity: 0 },
                ReservationRejection::InvalidCommand,
            ),
            (
                ReservationCommand::Reserve { id: 2, quantity: 1 },
                ReservationRejection::Duplicate,
            ),
            (
                ReservationCommand::Cancel { id: 2 },
                ReservationRejection::AlreadyCancelled,
            ),
            (
                ReservationCommand::Cancel { id: 3 },
                ReservationRejection::NotFound,
            ),
            (
                ReservationCommand::Reserve { id: 3, quantity: 8 },
                ReservationRejection::InsufficientStock,
            ),
        ] {
            assert_eq!(
                eval(&evaluator, &active, command),
                Ok(ReservationEvaluation::Rejected(reason))
            );
        }
        let full = snapshot(
            FixtureScope::A,
            10,
            (0..32).map(|i| hold(i + 1, i, 1, false)).collect(),
        );
        assert_eq!(
            eval(
                &evaluator,
                &full,
                ReservationCommand::Reserve {
                    id: 33,
                    quantity: 1
                }
            ),
            Ok(ReservationEvaluation::Rejected(
                ReservationRejection::Capacity
            ))
        );
    }

    #[test]
    fn malformed_stored_state_rejected_before_invocation() {
        let project = project(SOURCE);
        let evaluator = ReservationEvaluator::new(&project).unwrap();
        for invalid in [
            snapshot(FixtureScope::A, 10, vec![hold(1, 1, 2, true)]),
            snapshot(
                FixtureScope::A,
                10,
                vec![hold(1, 0, 2, false), hold(1, 1, 2, true)],
            ),
            snapshot(FixtureScope::B, 10, vec![hold(1, 0, 11, true)]),
            snapshot(FixtureScope::A, -1, vec![]),
            snapshot(
                FixtureScope::A,
                10,
                (0..33).map(|i| hold(i + 1, i, 1, false)).collect(),
            ),
        ] {
            assert_eq!(
                eval(&evaluator, &invalid, ReservationCommand::Cancel { id: 1 }),
                Err(ReservationEvaluationError::InvalidStored)
            );
        }
    }

    #[test]
    fn exact_nominal_manifest_and_registry_reject_foreign_values() {
        let first = project(SOURCE);
        let second = project(SOURCE);
        let left = ReservationEvaluator::new(&first).unwrap();
        let right = ReservationEvaluator::new(&second).unwrap();
        let token = CancellationToken::new();
        let deadline = Instant::now() + Duration::from_secs(5);
        let control = InvocationControl::new(token.clone(), deadline);
        let value = left
            .decode(
                &snapshot(FixtureScope::A, 10, vec![hold(1, 0, 1, true)]),
                RuntimeLimits::default(),
                &control,
                &token,
                deadline,
            )
            .unwrap();
        let DomainValue::Atom(AtomValue::Model(value)) = value else {
            panic!("model required");
        };
        assert_eq!(
            right.encode(&value, FixtureScope::A, &token, deadline),
            Err(ReservationEvaluationError::Mapping(
                MappingError::IncompatibleSchema
            ))
        );
        // Structurally identical nested model with the wrong nominal name.
        let altered = SOURCE.replace("Reserva", "ReservaNova");
        assert_ne!(altered, SOURCE);
        let altered = project(&altered);
        assert_eq!(
            ReservationEvaluator::new(&altered).err(),
            Some(MappingError::IncompatibleSchema)
        );
    }

    #[test]
    fn mismatched_command_success_is_not_a_candidate() {
        let altered = SOURCE.replace("        id: id", "        id: 999");
        assert_ne!(altered, SOURCE);
        let altered_project = project(&altered);
        let evaluator = ReservationEvaluator::new(&altered_project).unwrap();
        let state = snapshot(FixtureScope::A, 10, vec![]);
        assert_eq!(
            eval(
                &evaluator,
                &state,
                ReservationCommand::Reserve { id: 1, quantity: 1 }
            ),
            Err(ReservationEvaluationError::InvalidCandidate)
        );
        let altered_failure = SOURCE.replace("Sem estoque", "unknown failure");
        let other = project(&altered_failure);
        let other = ReservationEvaluator::new(&other).unwrap();
        let no_stock = snapshot(FixtureScope::A, 0, vec![]);
        assert_eq!(
            eval(
                &other,
                &no_stock,
                ReservationCommand::Reserve { id: 1, quantity: 1 }
            ),
            Err(ReservationEvaluationError::InvalidCandidate)
        );
    }

    #[test]
    fn original_runtime_bounds_and_control_apply() {
        let project = project(SOURCE);
        let evaluator = ReservationEvaluator::new(&project).unwrap();
        let state = snapshot(FixtureScope::A, 10, vec![hold(1, 0, 2, true)]);
        let runtime = RuntimeLimits {
            max_list_items: 0,
            max_total_list_items: 0,
            ..RuntimeLimits::default()
        };
        let command = ReservationCommand::Cancel { id: 1 };
        let token = CancellationToken::new();
        assert_eq!(
            evaluator.evaluate(
                &state,
                command,
                runtime,
                &token,
                Instant::now() + Duration::from_secs(5)
            ),
            Err(ReservationEvaluationError::Mapping(MappingError::RowLimit))
        );
        assert_eq!(
            evaluator.evaluate(
                &state,
                command,
                RuntimeLimits::default(),
                &token,
                Instant::now()
            ),
            Err(ReservationEvaluationError::Mapping(MappingError::Control(
                ControlExit::DeadlineExceeded
            )))
        );
        token.cancel();
        assert_eq!(
            evaluator.evaluate(
                &state,
                command,
                RuntimeLimits::default(),
                &token,
                Instant::now() + Duration::from_secs(5)
            ),
            Err(ReservationEvaluationError::Mapping(MappingError::Control(
                ControlExit::Cancelled
            )))
        );
    }
}
