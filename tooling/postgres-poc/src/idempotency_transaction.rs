//! Durable receipt and stock change in one PostgreSQL transaction. Trusted
//! Rust fixture only: no driver use from .abs or user-controlled SQL.
use crate::{
    idempotency_schema, outbox_schema, reservation_schema,
    reservation_transaction::{self as reservation, ReservationAbort, ReservationOutcome},
    schema,
};
use absoluta_postgres_port::{
    FixtureScope,
    reservation::{InvalidSnapshot, ReservationSnapshot},
    reservation_receipt::{
        MAX_RECEIPTS, ReservationCommand, ReservationEvaluation, command_matches,
    },
};
use postgres::{Client, Transaction};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lookup {
    Missing,
    Replay(ReservationEvaluation),
    Conflict,
}

fn intent_kind(command: ReservationCommand) -> i64 {
    match command {
        ReservationCommand::Reserve { .. } => 1,
        ReservationCommand::Cancel { .. } => 2,
    }
}

fn check_intent(
    tx: &mut Transaction<'_>,
    scope: FixtureScope,
    key: i64,
    expected: Option<(i64, i64)>,
) -> Result<(), ReservationAbort> {
    let found = tx
        .query_opt(
            "SELECT ordinal,kind FROM abs_probe_outbox.intent WHERE scope_id=$1 AND request_key=$2",
            &[&scope.id(), &key],
        )
        .map_err(|_| ReservationAbort::Unavailable)?;
    let actual = match found {
        Some(row) => Some((
            row.try_get::<_, i64>(0)
                .map_err(|_| ReservationAbort::ReadbackMismatch)?,
            row.try_get::<_, i64>(1)
                .map_err(|_| ReservationAbort::ReadbackMismatch)?,
        )),
        None => None,
    };
    if actual != expected {
        return Err(ReservationAbort::ReadbackMismatch);
    }
    Ok(())
}

fn lookup(
    tx: &mut Transaction<'_>,
    scope: FixtureScope,
    key: i64,
    command: ReservationCommand,
) -> Result<Lookup, ReservationAbort> {
    let found=tx.query_opt("SELECT fingerprint,result,ordinal FROM abs_probe_idem.receipt WHERE scope_id=$1 AND request_key=$2",&[&scope.id(),&key]).map_err(|_|ReservationAbort::Unavailable)?;
    let Some(row) = found else {
        check_intent(tx, scope, key, None)?;
        return Ok(Lookup::Missing);
    };
    let fingerprint: Vec<u8> = row.try_get(0).map_err(|_| ReservationAbort::Unavailable)?;
    let result: Vec<u8> = row.try_get(1).map_err(|_| ReservationAbort::Unavailable)?;
    // Verify even a conflicting row; corruption must not be treated as absence.
    let recorded = ReservationCommand::from_fingerprint(&fingerprint)
        .map_err(|_| ReservationAbort::ReadbackMismatch)?;
    let outcome = ReservationEvaluation::decode_receipt(scope, &result)
        .map_err(|_| ReservationAbort::ReadbackMismatch)?;
    let ordinal: i64 = row
        .try_get(2)
        .map_err(|_| ReservationAbort::ReadbackMismatch)?;
    let expected = matches!(outcome, ReservationEvaluation::Candidate(_))
        .then_some((ordinal, intent_kind(recorded)));
    check_intent(tx, scope, key, expected)?;
    if recorded != command {
        return Ok(Lookup::Conflict);
    }
    Ok(Lookup::Replay(outcome))
}

fn ordinal(tx: &mut Transaction<'_>, scope: FixtureScope) -> Result<i64, ReservationAbort> {
    let row=tx.query_one("SELECT count(*),coalesce(max(ordinal),-1) FROM abs_probe_idem.receipt WHERE scope_id=$1",&[&scope.id()]).map_err(|_|ReservationAbort::Unavailable)?;
    let count: i64 = row.try_get(0).map_err(|_| ReservationAbort::Unavailable)?;
    let max: i64 = row.try_get(1).map_err(|_| ReservationAbort::Unavailable)?;
    if !(0..=MAX_RECEIPTS).contains(&count) || max != count - 1 {
        return Err(ReservationAbort::ReadbackMismatch);
    }
    Ok(count)
}

/// A found receipt does not permit any new write. Lookup always takes the
/// cooperative stock lock first, so it observes the completed predecessor.
#[must_use]
pub struct IdempotentTransaction<'db> {
    tx: Transaction<'db>,
    snapshot: ReservationSnapshot,
    key: i64,
    command: ReservationCommand,
    lookup: Lookup,
    ordinal: i64,
}

impl<'db> IdempotentTransaction<'db> {
    pub fn begin(
        db: &'db mut Client,
        scope: FixtureScope,
        key: i64,
        command: ReservationCommand,
    ) -> Result<Self, ReservationOutcome> {
        if key <= 0 {
            return Err(ReservationOutcome::NotExecuted(
                ReservationAbort::InvalidCandidate(InvalidSnapshot::Structure),
            ));
        }
        let mut tx = schema::begin_application_write(db)
            .map_err(|e| ReservationOutcome::NotExecuted(ReservationAbort::Schema(e)))?;
        let state = (|| {
            tx.batch_execute("SET LOCAL synchronous_commit=on")
                .map_err(|_| ReservationAbort::Unavailable)?;
            reservation_schema::verify_transaction(&mut tx, scope)
                .map_err(ReservationAbort::Schema)?;
            idempotency_schema::verify_transaction(&mut tx).map_err(ReservationAbort::Schema)?;
            outbox_schema::verify_transaction(&mut tx).map_err(ReservationAbort::Schema)?;
            let physical = reservation::stock(&mut tx, scope, true)?;
            let snapshot = reservation::read_holds(&mut tx, scope, physical)?;
            let lookup = lookup(&mut tx, scope, key, command)?;
            let ordinal = ordinal(&mut tx, scope)?;
            Ok((snapshot, lookup, ordinal))
        })();
        match state {
            Ok((snapshot, lookup, ordinal)) => Ok(Self {
                tx,
                snapshot,
                key,
                command,
                lookup,
                ordinal,
            }),
            Err(reason) => Err(reservation::abort(tx, reason)),
        }
    }

    pub fn snapshot(&self) -> &ReservationSnapshot {
        &self.snapshot
    }
    pub fn lookup(&self) -> &Lookup {
        &self.lookup
    }

    /// Explicitly resolve lookup without DML, including when the journal is
    /// full. A missing result does NOT authorize retry after an unknown commit.
    pub fn finish_lookup(self) -> Result<Lookup, ReservationOutcome> {
        let outcome = reservation::abort(self.tx, ReservationAbort::ExplicitRollback);
        if outcome == ReservationOutcome::RollbackConfirmed(ReservationAbort::ExplicitRollback) {
            Ok(self.lookup)
        } else {
            Err(outcome)
        }
    }

    /// Only a new key can stage. A success must be the original exact closed
    /// command's transition. A rejection is supplied by the trusted evaluator,
    /// uses no stock DML and is journaled atomically as a terminal result.
    pub fn stage(
        mut self,
        evaluation: &ReservationEvaluation,
    ) -> Result<StagedIdempotentTransaction<'db>, ReservationOutcome> {
        let staged = (|| {
            if self.lookup != Lookup::Missing {
                return Err(ReservationAbort::InvalidCandidate(
                    InvalidSnapshot::Transition,
                ));
            }
            if self.ordinal == MAX_RECEIPTS {
                return Err(ReservationAbort::InvalidCandidate(
                    InvalidSnapshot::Capacity,
                ));
            }
            let scope = self.snapshot.scope;
            let bytes = evaluation
                .encode_receipt(scope)
                .map_err(|_| ReservationAbort::InvalidCandidate(InvalidSnapshot::Structure))?;
            if let ReservationEvaluation::Candidate(candidate) = evaluation {
                if !command_matches(&self.snapshot, candidate, self.command) {
                    return Err(ReservationAbort::InvalidCandidate(
                        InvalidSnapshot::Transition,
                    ));
                }
                reservation::stage_transition(&mut self.tx, &self.snapshot, candidate)?;
            }
            let fingerprint = self.command.fingerprint();
            let affected=self.tx.execute("INSERT INTO abs_probe_idem.receipt(scope_id,request_key,ordinal,fingerprint,result) VALUES($1,$2,$3,$4,$5)",&[&scope.id(),&self.key,&self.ordinal,&&fingerprint[..],&bytes]).map_err(|_|ReservationAbort::WriteFailed)?;
            if affected != 1 {
                return Err(ReservationAbort::ReadbackMismatch);
            }
            if matches!(evaluation, ReservationEvaluation::Candidate(_)) {
                let affected=self.tx.execute("INSERT INTO abs_probe_outbox.intent(scope_id,request_key,ordinal,kind) VALUES($1,$2,$3,$4)",&[&scope.id(),&self.key,&self.ordinal,&intent_kind(self.command)]).map_err(|_|ReservationAbort::WriteFailed)?;
                if affected != 1 {
                    return Err(ReservationAbort::ReadbackMismatch);
                }
            }
            if lookup(&mut self.tx, scope, self.key, self.command)?
                != Lookup::Replay(evaluation.clone())
                || ordinal(&mut self.tx, scope)? != self.ordinal + 1
            {
                return Err(ReservationAbort::ReadbackMismatch);
            }
            Ok(evaluation.clone())
        })();
        match staged {
            Ok(receipt) => Ok(StagedIdempotentTransaction {
                tx: self.tx,
                receipt,
            }),
            Err(reason) => Err(reservation::abort(self.tx, reason)),
        }
    }

    pub fn rollback(self) -> ReservationOutcome {
        reservation::abort(self.tx, ReservationAbort::ExplicitRollback)
    }
}

#[must_use]
pub struct StagedIdempotentTransaction<'db> {
    tx: Transaction<'db>,
    receipt: ReservationEvaluation,
}

impl StagedIdempotentTransaction<'_> {
    pub fn receipt(&self) -> &ReservationEvaluation {
        &self.receipt
    }
    pub fn rollback(self) -> ReservationOutcome {
        reservation::abort(self.tx, ReservationAbort::ExplicitRollback)
    }
    pub fn commit(self) -> ReservationOutcome {
        match self.tx.commit() {
            Ok(()) => ReservationOutcome::CommitConfirmed,
            Err(_) => ReservationOutcome::CommitUnknown,
        }
    }
}

/// Fresh, lock-serialized lookup; never executes the previous command or
/// retries a mutation. Missing/conflicting receipts cannot clear uncertainty.
pub fn reconcile(
    db: &mut Client,
    scope: FixtureScope,
    key: i64,
    command: ReservationCommand,
) -> Result<Lookup, ReservationOutcome> {
    IdempotentTransaction::begin(db, scope, key, command)?.finish_lookup()
}
