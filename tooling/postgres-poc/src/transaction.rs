//! Isolated, host-only transaction primitive for the disposable Produto fixture.
//! No HTTP, IPC write command, arbitrary SQL or language effect is exposed.
//! The caller is trusted Rust. The eventual worker must own the connection
//! and original monotonic deadline across the complete transaction.
use crate::schema::{SchemaError, begin_application_write, verify_application_transaction};
use crate::snapshot::{ProductRow, SnapshotError, SnapshotLimits, query_snapshot};
use absoluta_postgres_port::FixtureScope;
use absoluta_postgres_port::snapshot::MAX_ROWS;
use postgres::{Client, Transaction, error::SqlState};
use std::collections::BTreeSet;

const LOCK_SCOPE: &str = include_str!("../queries/lock_product_scope.sql");
const DELETE_SNAPSHOT: &str = include_str!("../queries/delete_product_snapshot.sql");
const INSERT_PRODUCT: &str = include_str!("../queries/insert_product.sql");

/// Sanitized failure categories, without SQL, credentials or product data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AbortReason {
    ExplicitRollback,
    Schema(SchemaError),
    ScopeBusy,
    Read(SnapshotError),
    Candidate(SnapshotError),
    WriteFailed,
    ReadbackMismatch,
    Unavailable,
}

/// The database acknowledgement, not merely the intended result. In
/// particular a failed COMMIT acknowledgement is never a confirmed rollback.
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransactionOutcome {
    /// No business mutation was attempted. Session cleanup is not guaranteed.
    NotExecuted(AbortReason),
    RollbackConfirmed(AbortReason),
    /// No COMMIT was requested; explicit rollback could not be confirmed.
    RollbackUnconfirmed(AbortReason),
    CommitConfirmed,
    /// COMMIT was requested but the driver did not confirm it.
    CommitUnknown,
}

impl TransactionOutcome {
    /// A supervisor must discard this session and reconcile unknown commits.
    /// It must not retry a mutation based on an uncertain result.
    pub fn must_discard_connection(self) -> bool {
        matches!(
            self,
            Self::NotExecuted(_) | Self::RollbackUnconfirmed(_) | Self::CommitUnknown
        )
    }
}

fn abort(tx: Transaction<'_>, reason: AbortReason) -> TransactionOutcome {
    match tx.rollback() {
        Ok(()) => TransactionOutcome::RollbackConfirmed(reason),
        Err(_) => TransactionOutcome::RollbackUnconfirmed(reason),
    }
}

fn lock_scope(tx: &mut Transaction<'_>, scope: FixtureScope) -> Result<(), AbortReason> {
    let row = tx.query_opt(LOCK_SCOPE, &[&scope.id()]).map_err(|error| {
        if error.code() == Some(&SqlState::LOCK_NOT_AVAILABLE) {
            AbortReason::ScopeBusy
        } else {
            AbortReason::Unavailable
        }
    })?;
    let Some(row) = row else {
        return Err(AbortReason::Schema(SchemaError::Rejected));
    };
    if row
        .try_get::<_, i64>(0)
        .map_err(|_| AbortReason::Unavailable)?
        != scope.id()
    {
        return Err(AbortReason::Schema(SchemaError::Rejected));
    }
    Ok(())
}

/// Borrow the DTO; do not copy names or allocate a second snapshot. Validate
/// everything, including aggregate text and order, before the first DML.
fn validate_candidate(rows: &[ProductRow], limits: SnapshotLimits) -> Result<(), SnapshotError> {
    if rows.len() > limits.rows() as usize {
        return Err(SnapshotError::RowLimit);
    }
    let mut ids = BTreeSet::new();
    let mut previous = None;
    let mut total = 0_usize;
    for row in rows {
        if row.id <= 0
            || row.quantity < 0
            || !(0..MAX_ROWS as i64).contains(&row.ordinal)
            || previous.is_some_and(|ordinal| ordinal >= row.ordinal)
            || !ids.insert(row.id)
            || row.name.is_empty()
        {
            return Err(SnapshotError::InvalidData);
        }
        if row.name.len() > limits.name_bytes() as usize {
            return Err(SnapshotError::NameLimit);
        }
        total = total
            .checked_add(row.name.len())
            .ok_or(SnapshotError::TotalTextLimit)?;
        if total > limits.total_bytes() as usize {
            return Err(SnapshotError::TotalTextLimit);
        }
        previous = Some(row.ordinal);
    }
    Ok(())
}

fn stage_rows(
    tx: &mut Transaction<'_>,
    scope: FixtureScope,
    limits: SnapshotLimits,
    current_count: usize,
    candidate: &[ProductRow],
) -> Result<Vec<ProductRow>, AbortReason> {
    validate_candidate(candidate, limits).map_err(AbortReason::Candidate)?;
    // Prepare both controlled statements before changing anything. Always bind
    // the owner scope, even when it is already locked by this transaction.
    let delete = tx
        .prepare(DELETE_SNAPSHOT)
        .map_err(|_| AbortReason::WriteFailed)?;
    let insert = tx
        .prepare(INSERT_PRODUCT)
        .map_err(|_| AbortReason::WriteFailed)?;
    let deleted = tx
        .execute(&delete, &[&scope.id()])
        .map_err(|_| AbortReason::WriteFailed)?;
    if deleted != current_count as u64 {
        return Err(AbortReason::ReadbackMismatch);
    }
    for row in candidate {
        let changed = tx
            .execute(
                &insert,
                &[
                    &scope.id(),
                    &row.id,
                    &row.ordinal,
                    &row.name.as_bytes(),
                    &row.quantity,
                ],
            )
            .map_err(|_| AbortReason::WriteFailed)?;
        if changed != 1 {
            return Err(AbortReason::ReadbackMismatch);
        }
    }
    let readback = query_snapshot(tx, scope, limits).map_err(AbortReason::Read)?;
    if readback.as_slice() != candidate {
        return Err(AbortReason::ReadbackMismatch);
    }
    Ok(readback)
}

/// Locks one fixed scope before reading, retains the checked snapshot and
/// excludes concurrent cooperating writers until explicit resolution.
/// Dropping is only driver best-effort rollback, never a confirmed outcome.
#[must_use]
pub struct ProductTransaction<'db> {
    tx: Transaction<'db>,
    scope: FixtureScope,
    limits: SnapshotLimits,
    snapshot: Vec<ProductRow>,
}

impl<'db> ProductTransaction<'db> {
    pub fn begin(
        db: &'db mut Client,
        scope: FixtureScope,
        limits: SnapshotLimits,
    ) -> Result<Self, TransactionOutcome> {
        let mut tx = begin_application_write(db)
            .map_err(|error| TransactionOutcome::NotExecuted(AbortReason::Schema(error)))?;
        let result = (|| {
            // Local fixture: ask PostgreSQL for a synchronous commit response.
            // This is not a replication, fsync configuration or crash proof.
            tx.batch_execute("SET LOCAL synchronous_commit=on")
                .map_err(|_| AbortReason::Unavailable)?;
            verify_application_transaction(&mut tx, scope).map_err(AbortReason::Schema)?;
            lock_scope(&mut tx, scope)?;
            query_snapshot(&mut tx, scope, limits).map_err(AbortReason::Read)
        })();
        match result {
            Ok(snapshot) => Ok(Self {
                tx,
                scope,
                limits,
                snapshot,
            }),
            Err(reason) => Err(abort(tx, reason)),
        }
    }

    pub fn snapshot(&self) -> &[ProductRow] {
        &self.snapshot
    }

    /// A complete candidate replaces the old ordered snapshot atomically.
    /// No commit capability until the read-your-writes check succeeds.
    /// Any validation or SQL failure attempts explicit rollback.
    pub fn stage(
        mut self,
        candidate: &[ProductRow],
    ) -> Result<StagedProductTransaction<'db>, TransactionOutcome> {
        match stage_rows(
            &mut self.tx,
            self.scope,
            self.limits,
            self.snapshot.len(),
            candidate,
        ) {
            Ok(snapshot) => Ok(StagedProductTransaction {
                tx: self.tx,
                snapshot,
            }),
            Err(reason) => Err(abort(self.tx, reason)),
        }
    }

    pub fn rollback(self) -> TransactionOutcome {
        abort(self.tx, AbortReason::ExplicitRollback)
    }
}

/// A staged and re-read snapshot, still private to its transaction. The
/// owner must make an explicit commit/rollback decision. No direct SQL access.
#[must_use]
pub struct StagedProductTransaction<'db> {
    tx: Transaction<'db>,
    snapshot: Vec<ProductRow>,
}

impl StagedProductTransaction<'_> {
    pub fn snapshot(&self) -> &[ProductRow] {
        &self.snapshot
    }

    pub fn rollback(self) -> TransactionOutcome {
        abort(self.tx, AbortReason::ExplicitRollback)
    }

    /// The successful acknowledgement is the only confirmed commit condition.
    /// Every error is conservatively uncertain, with no retry or rollback claim.
    pub fn commit(self) -> TransactionOutcome {
        match self.tx.commit() {
            Ok(()) => TransactionOutcome::CommitConfirmed,
            Err(_) => TransactionOutcome::CommitUnknown,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: i64, ordinal: i64, name: &str, quantity: i64) -> ProductRow {
        ProductRow {
            id,
            ordinal,
            name: name.to_owned(),
            quantity,
        }
    }

    #[test]
    fn candidate_checks_exact_limits_and_accepts_empty() {
        assert_eq!(
            validate_candidate(&[], SnapshotLimits::new(0, 0, 0)),
            Ok(())
        );
        let rows = [row(i64::MAX, 4, "é\0", i64::MAX), row(2, 9, "x", 0)];
        assert_eq!(
            validate_candidate(&rows, SnapshotLimits::new(2, 3, 4)),
            Ok(())
        );
        assert_eq!(
            validate_candidate(&rows, SnapshotLimits::new(1, 3, 4)),
            Err(SnapshotError::RowLimit)
        );
        assert_eq!(
            validate_candidate(&rows, SnapshotLimits::new(2, 2, 4)),
            Err(SnapshotError::NameLimit)
        );
        assert_eq!(
            validate_candidate(&rows, SnapshotLimits::new(2, 3, 3)),
            Err(SnapshotError::TotalTextLimit)
        );
    }

    #[test]
    fn candidate_rejects_invariants_before_any_write() {
        for rows in [
            vec![row(0, 0, "a", 0)],
            vec![row(1, 0, "a", -1)],
            vec![row(1, 1000, "a", 0)],
            vec![row(1, 0, "", 0)],
            vec![row(1, 0, "a", 0), row(1, 1, "b", 0)],
            vec![row(1, 0, "a", 0), row(2, 0, "b", 0)],
            vec![row(1, 9, "a", 0), row(2, 3, "b", 0)],
        ] {
            assert_eq!(
                validate_candidate(&rows, SnapshotLimits::default()),
                Err(SnapshotError::InvalidData)
            );
        }
    }

    #[test]
    fn outcome_separates_acknowledged_and_uncertain_resolution() {
        assert!(!TransactionOutcome::CommitConfirmed.must_discard_connection());
        assert!(
            !TransactionOutcome::RollbackConfirmed(AbortReason::ExplicitRollback)
                .must_discard_connection()
        );
        assert!(TransactionOutcome::CommitUnknown.must_discard_connection());
        assert!(
            TransactionOutcome::RollbackUnconfirmed(AbortReason::ExplicitRollback)
                .must_discard_connection()
        );
        assert!(
            TransactionOutcome::NotExecuted(AbortReason::Unavailable).must_discard_connection()
        );
    }
}
