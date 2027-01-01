//! Trusted Rust-only reservation transaction for the disposable fixture.
//! No .abs invocation, IPC, user-supplied SQL, HTTP or production capability.
//! The caller must cooperate with the stock row lock; grants alone are not
//! aggregate integrity or principal isolation.
use crate::reservation_schema;
use crate::schema::{self, SchemaError};
use absoluta_postgres_port::FixtureScope;
use postgres::{Client, Transaction, error::SqlState};

const MAX_HOLDS: usize = 32;
const PRODUCT: i64 = 1;
const LOCK_STOCK: &str = "SELECT product_id,total FROM abs_probe_reservation.stock WHERE scope_id=$1 AND product_id=1 FOR UPDATE";
const READ_STOCK: &str =
    "SELECT product_id,total FROM abs_probe_reservation.stock WHERE scope_id=$1 AND product_id=1";
const READ_HOLDS: &str = "SELECT id,ordinal,quantity,active FROM abs_probe_reservation.hold WHERE scope_id=$1 AND product_id=1 ORDER BY ordinal LIMIT 33";
const APPEND: &str = "INSERT INTO abs_probe_reservation.hold(scope_id,product_id,id,ordinal,quantity,active) VALUES($1,1,$2,$3,$4,true)";
const CANCEL: &str = "UPDATE abs_probe_reservation.hold SET active=false WHERE scope_id=$1 AND product_id=1 AND id=$2 AND active=true";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hold {
    pub id: i64,
    pub ordinal: i64,
    pub quantity: i64,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReservationSnapshot {
    pub scope: FixtureScope,
    pub product_id: i64,
    pub total: i64,
    pub holds: Vec<Hold>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvalidSnapshot {
    Structure,
    Capacity,
    InsufficientStock,
    Transition,
}

impl ReservationSnapshot {
    /// Subtract only positive active quantities, rejecting before underflow.
    /// Cancelled records retain identity and consume the fixture row budget.
    pub fn available(&self) -> Result<i64, InvalidSnapshot> {
        if self.product_id != PRODUCT || self.total < 0 {
            return Err(InvalidSnapshot::Structure);
        }
        if self.holds.len() > MAX_HOLDS {
            return Err(InvalidSnapshot::Capacity);
        }
        let mut remaining = self.total;
        for (i, hold) in self.holds.iter().enumerate() {
            if hold.id <= 0
                || hold.quantity <= 0
                || hold.ordinal != i as i64
                || self.holds[..i].iter().any(|old| old.id == hold.id)
            {
                return Err(InvalidSnapshot::Structure);
            }
            if hold.active {
                if hold.quantity > remaining {
                    return Err(InvalidSnapshot::InsufficientStock);
                }
                remaining -= hold.quantity;
            }
        }
        Ok(remaining)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Transition<'a> {
    Append(&'a Hold),
    Cancel(i64),
}

fn checked_transition<'a>(
    old: &ReservationSnapshot,
    candidate: &'a ReservationSnapshot,
) -> Result<Transition<'a>, InvalidSnapshot> {
    old.available()?;
    candidate.available()?;
    if old.scope != candidate.scope
        || old.product_id != candidate.product_id
        || old.total != candidate.total
    {
        return Err(InvalidSnapshot::Transition);
    }
    if candidate.holds.len() == old.holds.len() + 1 && candidate.holds.starts_with(&old.holds) {
        let hold = &candidate.holds[old.holds.len()];
        if hold.active {
            return Ok(Transition::Append(hold));
        }
        return Err(InvalidSnapshot::Transition);
    }
    if candidate.holds.len() != old.holds.len() {
        return Err(InvalidSnapshot::Transition);
    }
    let mut cancelled = None;
    for (before, after) in old.holds.iter().zip(&candidate.holds) {
        if before == after {
            continue;
        }
        if before.id != after.id
            || before.ordinal != after.ordinal
            || before.quantity != after.quantity
            || !before.active
            || after.active
            || cancelled.is_some()
        {
            return Err(InvalidSnapshot::Transition);
        }
        cancelled = Some(before.id);
    }
    cancelled
        .map(Transition::Cancel)
        .ok_or(InvalidSnapshot::Transition)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReservationAbort {
    ExplicitRollback,
    Schema(SchemaError),
    StockBusy,
    InvalidStored(InvalidSnapshot),
    InvalidCandidate(InvalidSnapshot),
    Unavailable,
    WriteFailed,
    ReadbackMismatch,
}

#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReservationOutcome {
    NotExecuted(ReservationAbort),
    RollbackConfirmed(ReservationAbort),
    RollbackUnconfirmed(ReservationAbort),
    CommitConfirmed,
    CommitUnknown,
}

impl ReservationOutcome {
    pub fn must_discard_connection(self) -> bool {
        matches!(
            self,
            Self::NotExecuted(_) | Self::RollbackUnconfirmed(_) | Self::CommitUnknown
        )
    }
}

fn abort(tx: Transaction<'_>, reason: ReservationAbort) -> ReservationOutcome {
    match tx.rollback() {
        Ok(()) => ReservationOutcome::RollbackConfirmed(reason),
        Err(_) => ReservationOutcome::RollbackUnconfirmed(reason),
    }
}

fn stock(
    tx: &mut Transaction<'_>,
    scope: FixtureScope,
    lock: bool,
) -> Result<(i64, i64), ReservationAbort> {
    let stmt = if lock { LOCK_STOCK } else { READ_STOCK };
    let row = tx.query_opt(stmt, &[&scope.id()]).map_err(|error| {
        if lock && error.code() == Some(&SqlState::LOCK_NOT_AVAILABLE) {
            ReservationAbort::StockBusy
        } else {
            ReservationAbort::Unavailable
        }
    })?;
    let row = row.ok_or(ReservationAbort::Schema(SchemaError::Rejected))?;
    Ok((
        row.try_get(0).map_err(|_| ReservationAbort::Unavailable)?,
        row.try_get(1).map_err(|_| ReservationAbort::Unavailable)?,
    ))
}

fn read_holds(
    tx: &mut Transaction<'_>,
    scope: FixtureScope,
    (product_id, total): (i64, i64),
) -> Result<ReservationSnapshot, ReservationAbort> {
    // LIMIT 33 detects overflow before mapping and bounds driver allocation.
    let rows = tx
        .query(READ_HOLDS, &[&scope.id()])
        .map_err(|_| ReservationAbort::Unavailable)?;
    if rows.len() > MAX_HOLDS {
        return Err(ReservationAbort::InvalidStored(InvalidSnapshot::Capacity));
    }
    let holds = rows
        .iter()
        .map(|row| {
            Ok(Hold {
                id: row.try_get(0)?,
                ordinal: row.try_get(1)?,
                quantity: row.try_get(2)?,
                active: row.try_get(3)?,
            })
        })
        .collect::<Result<Vec<_>, postgres::Error>>()
        .map_err(|_| ReservationAbort::Unavailable)?;
    let snapshot = ReservationSnapshot {
        scope,
        product_id,
        total,
        holds,
    };
    snapshot
        .available()
        .map_err(ReservationAbort::InvalidStored)?;
    Ok(snapshot)
}

fn stage_transition(
    tx: &mut Transaction<'_>,
    old: &ReservationSnapshot,
    candidate: &ReservationSnapshot,
) -> Result<ReservationSnapshot, ReservationAbort> {
    let transition =
        checked_transition(old, candidate).map_err(ReservationAbort::InvalidCandidate)?;
    let scope = old.scope;
    let affected = match transition {
        Transition::Append(hold) => tx.execute(
            APPEND,
            &[&scope.id(), &hold.id, &hold.ordinal, &hold.quantity],
        ),
        Transition::Cancel(id) => tx.execute(CANCEL, &[&scope.id(), &id]),
    }
    .map_err(|_| ReservationAbort::WriteFailed)?;
    if affected != 1 {
        return Err(ReservationAbort::ReadbackMismatch);
    }
    let physical = stock(tx, scope, false)?;
    let snapshot = read_holds(tx, scope, physical)?;
    if &snapshot != candidate {
        return Err(ReservationAbort::ReadbackMismatch);
    }
    Ok(snapshot)
}

/// Exclusive transaction borrow until explicit resolution. A drop does not
/// acknowledge rollback; a caller that loses the handle discards the session.
#[must_use]
pub struct ReservationTransaction<'db> {
    tx: Transaction<'db>,
    snapshot: ReservationSnapshot,
}

impl<'db> ReservationTransaction<'db> {
    pub fn begin(db: &'db mut Client, scope: FixtureScope) -> Result<Self, ReservationOutcome> {
        let mut tx = schema::begin_application_write(db)
            .map_err(|error| ReservationOutcome::NotExecuted(ReservationAbort::Schema(error)))?;
        let result = (|| {
            tx.batch_execute("SET LOCAL synchronous_commit=on")
                .map_err(|_| ReservationAbort::Unavailable)?;
            reservation_schema::verify_transaction(&mut tx, scope)
                .map_err(ReservationAbort::Schema)?;
            // READ COMMITTED; the first business snapshot occurs after lock.
            let physical = stock(&mut tx, scope, true)?;
            read_holds(&mut tx, scope, physical)
        })();
        match result {
            Ok(snapshot) => Ok(Self { tx, snapshot }),
            Err(reason) => Err(abort(tx, reason)),
        }
    }

    pub fn snapshot(&self) -> &ReservationSnapshot {
        &self.snapshot
    }

    /// Only append one active hold or cancel one active hold. Reject all other
    /// edits before DML, then read back exact scope/total/order/identity/state.
    pub fn stage(
        mut self,
        candidate: &ReservationSnapshot,
    ) -> Result<StagedReservationTransaction<'db>, ReservationOutcome> {
        match stage_transition(&mut self.tx, &self.snapshot, candidate) {
            Ok(snapshot) => Ok(StagedReservationTransaction {
                tx: self.tx,
                snapshot,
            }),
            Err(reason) => Err(abort(self.tx, reason)),
        }
    }

    pub fn rollback(self) -> ReservationOutcome {
        abort(self.tx, ReservationAbort::ExplicitRollback)
    }
}

#[must_use]
pub struct StagedReservationTransaction<'db> {
    tx: Transaction<'db>,
    snapshot: ReservationSnapshot,
}

impl StagedReservationTransaction<'_> {
    pub fn snapshot(&self) -> &ReservationSnapshot {
        &self.snapshot
    }

    pub fn rollback(self) -> ReservationOutcome {
        abort(self.tx, ReservationAbort::ExplicitRollback)
    }

    /// No retry or inferred rollback after COMMIT acknowledgement failure.
    pub fn commit(self) -> ReservationOutcome {
        match self.tx.commit() {
            Ok(()) => ReservationOutcome::CommitConfirmed,
            Err(_) => ReservationOutcome::CommitUnknown,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hold(id: i64, ordinal: i64, quantity: i64, active: bool) -> Hold {
        Hold {
            id,
            ordinal,
            quantity,
            active,
        }
    }
    fn snapshot(total: i64, holds: Vec<Hold>) -> ReservationSnapshot {
        ReservationSnapshot {
            scope: FixtureScope::A,
            product_id: 1,
            total,
            holds,
        }
    }

    #[test]
    fn bounded_checked_subtraction_at_i64_extremes() {
        let valid = snapshot(
            i64::MAX,
            vec![hold(1, 0, i64::MAX, false), hold(2, 1, i64::MAX, true)],
        );
        assert_eq!(valid.available(), Ok(0));
        let mut oversold = valid.clone();
        oversold.holds.push(hold(3, 2, 1, true));
        assert_eq!(
            oversold.available(),
            Err(InvalidSnapshot::InsufficientStock)
        );
        let mut cancelled = valid;
        cancelled.holds[1].active = false;
        assert_eq!(cancelled.available(), Ok(i64::MAX));
        assert_eq!(snapshot(0, vec![]).available(), Ok(0));
        assert_eq!(
            snapshot(-1, vec![]).available(),
            Err(InvalidSnapshot::Structure)
        );
    }

    #[test]
    fn rejects_duplicate_noncontiguous_and_out_of_bounds_ledger() {
        for invalid in [
            vec![hold(0, 0, 1, true)],
            vec![hold(1, 0, 0, false)],
            vec![hold(1, 0, -1, false)],
            vec![hold(1, 1, 1, true)],
            vec![hold(1, 0, 1, false), hold(1, 1, 1, true)],
            vec![hold(1, 0, 1, false), hold(2, 0, 1, true)],
        ] {
            assert_eq!(
                snapshot(10, invalid).available(),
                Err(InvalidSnapshot::Structure)
            );
        }
        let mut full = snapshot(0, (0..32).map(|i| hold(i + 1, i, 1, false)).collect());
        assert_eq!(full.available(), Ok(0));
        full.holds.push(hold(33, 32, 1, false));
        assert_eq!(full.available(), Err(InvalidSnapshot::Capacity));
    }

    #[test]
    fn only_single_append_or_active_to_cancelled_transition() {
        let old = snapshot(10, vec![hold(1, 0, 3, true), hold(2, 1, 2, false)]);
        let mut appended = old.clone();
        appended.holds.push(hold(3, 2, 7, true));
        assert_eq!(
            checked_transition(&old, &appended),
            Ok(Transition::Append(&appended.holds[2]))
        );
        let mut cancelled = old.clone();
        cancelled.holds[0].active = false;
        assert_eq!(
            checked_transition(&old, &cancelled),
            Ok(Transition::Cancel(1))
        );
        let invalid = [
            old.clone(),
            snapshot(10, vec![hold(2, 0, 2, false), hold(1, 1, 3, true)]),
            snapshot(10, vec![hold(1, 0, 3, true)]),
            snapshot(10, vec![hold(1, 0, 2, true), hold(2, 1, 2, false)]),
            snapshot(10, vec![hold(1, 0, 3, true), hold(2, 1, 2, true)]),
            snapshot(
                10,
                vec![
                    hold(1, 0, 3, true),
                    hold(2, 1, 2, false),
                    hold(3, 2, 1, false),
                ],
            ),
            snapshot(11, old.holds.clone()),
        ];
        for candidate in invalid {
            assert_eq!(
                checked_transition(&old, &candidate),
                Err(InvalidSnapshot::Transition)
            );
        }
        let mut different_scope = cancelled;
        different_scope.scope = FixtureScope::B;
        assert_eq!(
            checked_transition(&old, &different_scope),
            Err(InvalidSnapshot::Transition)
        );
    }

    #[test]
    fn rejects_oversell_and_two_cancellations_before_dml() {
        let old = snapshot(10, vec![hold(1, 0, 4, true), hold(2, 1, 5, true)]);
        let mut oversold = old.clone();
        oversold.holds.push(hold(3, 2, 2, true));
        assert_eq!(
            checked_transition(&old, &oversold),
            Err(InvalidSnapshot::InsufficientStock)
        );
        let mut two = old.clone();
        two.holds[0].active = false;
        two.holds[1].active = false;
        assert_eq!(
            checked_transition(&old, &two),
            Err(InvalidSnapshot::Transition)
        );
    }

    #[test]
    fn connection_discard_distinguishes_commit_uncertainty() {
        assert!(!ReservationOutcome::CommitConfirmed.must_discard_connection());
        assert!(
            !ReservationOutcome::RollbackConfirmed(ReservationAbort::ExplicitRollback)
                .must_discard_connection()
        );
        assert!(
            ReservationOutcome::RollbackUnconfirmed(ReservationAbort::ExplicitRollback)
                .must_discard_connection()
        );
        assert!(
            ReservationOutcome::NotExecuted(ReservationAbort::Unavailable)
                .must_discard_connection()
        );
        assert!(ReservationOutcome::CommitUnknown.must_discard_connection());
    }
}
