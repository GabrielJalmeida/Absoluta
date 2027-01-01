//! Opt-in host-only readiness, snapshot and checked transition bridge.
//! It owns the checked gateway and supervised isolated worker port.
//! No HTTP listener, public persistence contract or database driver is exposed.

mod idempotency_bridge;
pub use idempotency_bridge::{IdempotencyError, IdempotentReservationProbe, ReceiptLookup};
mod product_mapping;
mod reservation_bridge;
mod reservation_mapping;
pub use product_mapping::{MappingError, ProductMapper};
pub use reservation_bridge::{ReservationBridgeError, ReservationProbe};
pub use reservation_mapping::{
    ReservationCommand, ReservationEvaluation, ReservationEvaluationError, ReservationEvaluator,
    ReservationRejection,
};

use std::cell::Cell;
use std::time::Instant;

use absoluta_core::RuntimeLimits;
use absoluta_core::backend_control::{CancellationToken, ControlExit};
use absoluta_core::backend_domain::DomainValue;
use absoluta_postgres_port::{
    CheckOutcome, ConnectionPort, FixtureConfig, FixtureScope, PortCounters, ReadError,
    TransactionFailure, TransactionRequest, TransactionResult,
};

use crate::domain::{DomainGateway, DomainOperation};
use crate::{DispatchError, HEALTH_PATH, Lifecycle, Method, Reply, Request, checkpoint};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeOutcome {
    Ready,
    NotReady,
    Control(ControlExit),
    Connection(CheckOutcome),
    Gateway(DispatchError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProductReadError {
    NotReady,
    Control(ControlExit),
    Connection(ReadError),
    Mapping(MappingError),
    Gateway(DispatchError),
}

/// Host-only errors; an uncertain commit must remain distinct from cancellation
/// or a domain failure. Do not serialize this as the existing HTTP contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProductTransitionError {
    NotReady,
    WritesBlocked,
    Control(ControlExit),
    Gateway(DispatchError),
    Mapping(MappingError),
    Transaction(TransactionFailure),
    CommitUnknown(TransactionFailure),
}

/// Transport-neutral persistent fixture result. Preserve commit ambiguity as
/// a distinct error; this is NOT a new HTTP error envelope or public API.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersistentDispatchError {
    Gateway(DispatchError),
    Health(ProbeOutcome),
    Read(ProductReadError),
    Write(ProductTransitionError),
}

fn transition_gateway_error(error: DispatchError) -> ProductTransitionError {
    match error {
        DispatchError::Control(exit) => ProductTransitionError::Control(exit),
        DispatchError::NotReady => ProductTransitionError::NotReady,
        _ => ProductTransitionError::Gateway(error),
    }
}

fn transition_mapping_error(error: MappingError) -> ProductTransitionError {
    match error {
        MappingError::Control(exit) => ProductTransitionError::Control(exit),
        _ => ProductTransitionError::Mapping(error),
    }
}

fn transition_transport_error(error: TransactionFailure) -> ProductTransitionError {
    match error {
        TransactionFailure::Connection(CheckOutcome::Cancelled) => {
            ProductTransitionError::Control(ControlExit::Cancelled)
        }
        TransactionFailure::Connection(CheckOutcome::DeadlineExceeded) => {
            ProductTransitionError::Control(ControlExit::DeadlineExceeded)
        }
        _ => ProductTransitionError::Transaction(error),
    }
}

fn read_connection_error(error: ReadError) -> ProductReadError {
    match error {
        ReadError::Connection(CheckOutcome::Cancelled) => {
            ProductReadError::Control(ControlExit::Cancelled)
        }
        ReadError::Connection(CheckOutcome::DeadlineExceeded) => {
            ProductReadError::Control(ControlExit::DeadlineExceeded)
        }
        _ => ProductReadError::Connection(error),
    }
}

fn read_mapping_error(error: MappingError) -> ProductReadError {
    match error {
        MappingError::Control(exit) => ProductReadError::Control(exit),
        _ => ProductReadError::Mapping(error),
    }
}

/// Owns a single fixed scope and configuration for its entire lifetime.
/// The checked gateway remains private: transitions use only the locked
/// database snapshot, never its in-memory CRUD state.
pub struct PostgresProbeGateway<'a> {
    gateway: DomainGateway<'a>,
    port: ConnectionPort,
    config: FixtureConfig,
    scope: FixtureScope,
    writes_blocked: bool,
}

impl<'a> PostgresProbeGateway<'a> {
    pub fn new(
        gateway: DomainGateway<'a>,
        port: ConnectionPort,
        config: FixtureConfig,
        scope: FixtureScope,
    ) -> Self {
        Self {
            gateway,
            port,
            config,
            scope,
            writes_blocked: false,
        }
    }

    /// Pure storage/domain mapping bound to this gateway's checked model.
    /// Does not start the worker, publish a snapshot or dispatch a route.
    pub fn product_mapper(&self) -> Result<ProductMapper<'a>, MappingError> {
        ProductMapper::new(
            self.gateway
                .snapshot_kind()
                .ok_or(MappingError::IncompatibleSchema)?,
        )
    }

    /// Read-only fixture snapshot from the real worker, revalidated against
    /// the exact checked Produto schema. The same deadline and cancellation
    /// token govern worker and mapping. No cached success or state publication.
    pub fn read_product_snapshot(
        &mut self,
        runtime: RuntimeLimits,
        token: &CancellationToken,
        deadline: Instant,
    ) -> Result<DomainValue<'a>, ProductReadError> {
        if self.gateway.lifecycle() != Lifecycle::Ready {
            return Err(ProductReadError::NotReady);
        }
        if self.port.occupied() {
            return Err(ProductReadError::Connection(ReadError::Connection(
                CheckOutcome::CleanupUnconfirmed,
            )));
        }
        checkpoint(token, deadline).map_err(|error| match error {
            DispatchError::Control(exit) => ProductReadError::Control(exit),
            _ => ProductReadError::Gateway(error),
        })?;
        let mapper = self.product_mapper().map_err(read_mapping_error)?;
        let rows = self
            .port
            .read_with_cancel(
                &self.config,
                self.scope,
                ProductMapper::limits(runtime),
                deadline,
                || token.is_cancelled(),
            )
            .map_err(read_connection_error)?;
        mapper
            .decode_rows(rows, runtime, token, deadline)
            .map_err(read_mapping_error)
    }

    /// A confirmed domain fail is returned only after confirmed rollback.
    /// A successful response is returned only after confirmed commit; all
    /// mapping, checked execution and response encoding happen beforehand.
    /// This method has no HTTP listener or automatic retry.
    pub fn transition_product(
        &mut self,
        request: Request<'_>,
        runtime: RuntimeLimits,
        token: &CancellationToken,
        deadline: Instant,
    ) -> Result<Vec<u8>, ProductTransitionError> {
        if self.gateway.lifecycle() != Lifecycle::Ready {
            return Err(ProductTransitionError::NotReady);
        }
        if self.writes_blocked {
            return Err(ProductTransitionError::WritesBlocked);
        }
        if self.port.occupied() {
            return Err(ProductTransitionError::Transaction(
                TransactionFailure::Connection(CheckOutcome::CleanupUnconfirmed),
            ));
        }
        let deadline = ConnectionPort::transaction_deadline(deadline);
        checkpoint(token, deadline).map_err(transition_gateway_error)?;
        let mapper = self.product_mapper().map_err(transition_mapping_error)?;
        let prepared = self
            .gateway
            .prepare_transition(request, runtime, token, deadline)
            .map_err(transition_gateway_error)?;
        let error = Cell::new(None);
        let mut reply = None;
        let mut has_candidate = false;
        let resolution = self.port.transact_with_cancel(
            TransactionRequest {
                config: &self.config,
                scope: self.scope,
                limits: ProductMapper::limits(runtime),
                deadline,
            },
            || token.is_cancelled(),
            |rows| {
                let evaluate = || {
                    let snapshot = mapper
                        .decode_rows(rows, runtime, token, deadline)
                        .map_err(transition_mapping_error)?;
                    let evaluated = prepared
                        .evaluate(snapshot, runtime, token, deadline)
                        .map_err(transition_gateway_error)?;
                    let candidate = evaluated
                        .candidate
                        .map(|value| mapper.encode_rows(&value, runtime, token, deadline))
                        .transpose()
                        .map_err(transition_mapping_error)?;
                    Ok::<_, ProductTransitionError>((evaluated.body, candidate))
                };
                match evaluate() {
                    Ok((body, candidate)) => {
                        reply = Some(body);
                        has_candidate = candidate.is_some();
                        candidate
                    }
                    Err(reason) => {
                        error.set(Some(reason));
                        None
                    }
                }
            },
            |staged| {
                // The transport already compared the exact rows with the
                // candidate. Revalidate their nominal kind and active budgets
                // without publishing any value or copying the staged buffer.
                match mapper.decode_rows(staged, runtime, token, deadline) {
                    Ok(_) => true,
                    Err(reason) => {
                        error.set(Some(transition_mapping_error(reason)));
                        false
                    }
                }
            },
        );
        match resolution {
            TransactionResult::CommitConfirmed if has_candidate && error.get().is_none() => {
                reply.ok_or(ProductTransitionError::Gateway(DispatchError::Internal))
            }
            TransactionResult::RollbackConfirmed => {
                if let Some(reason) = error.get() {
                    return Err(reason);
                }
                if !has_candidate {
                    reply.ok_or(ProductTransitionError::Gateway(DispatchError::Internal))
                } else {
                    Err(ProductTransitionError::Gateway(DispatchError::Internal))
                }
            }
            TransactionResult::CommitUnknown(reason) => {
                // No write re-admission for this owner. A read is allowed
                // after cleanup, but only a later recovery protocol may
                // decide how to reconcile this logical operation.
                self.writes_blocked = true;
                Err(ProductTransitionError::CommitUnknown(reason))
            }
            TransactionResult::NotCommitted(reason) => Err(transition_transport_error(reason)),
            TransactionResult::CommitConfirmed => {
                self.writes_blocked = true;
                Err(ProductTransitionError::Gateway(DispatchError::Internal))
            }
        }
    }

    /// Invoke only the checked SnapshotList route using the current durable
    /// snapshot; never call the in-memory dispatch path or publish its state.
    fn list_persistent(
        &mut self,
        request: Request<'_>,
        runtime: RuntimeLimits,
        token: &CancellationToken,
        deadline: Instant,
    ) -> Result<Vec<u8>, PersistentDispatchError> {
        if self.port.occupied() {
            return Err(PersistentDispatchError::Read(ProductReadError::Connection(
                ReadError::Connection(CheckOutcome::CleanupUnconfirmed),
            )));
        }
        let mapper = self
            .product_mapper()
            .map_err(|error| PersistentDispatchError::Read(read_mapping_error(error)))?;
        let prepared = self
            .gateway
            .prepare_stateful(
                DomainOperation::SnapshotList,
                request,
                runtime,
                token,
                deadline,
            )
            .map_err(PersistentDispatchError::Gateway)?;
        let rows = self
            .port
            .read_with_cancel(
                &self.config,
                self.scope,
                ProductMapper::limits(runtime),
                deadline,
                || token.is_cancelled(),
            )
            .map_err(|error| PersistentDispatchError::Read(read_connection_error(error)))?;
        let snapshot = mapper
            .decode_rows(rows, runtime, token, deadline)
            .map_err(|error| PersistentDispatchError::Read(read_mapping_error(error)))?;
        let (returned, body) = prepared
            .evaluate_list(snapshot, runtime, token, deadline)
            .map_err(PersistentDispatchError::Gateway)?;
        mapper
            .validate_product_list(&returned, runtime, token, deadline)
            .map_err(|error| PersistentDispatchError::Read(read_mapping_error(error)))?;
        checkpoint(token, deadline).map_err(PersistentDispatchError::Gateway)?;
        Ok(body)
    }

    /// Explicit opt-in, synchronous host-only persistent CRUD entrypoint.
    /// Existing checked request shapes; fixed scope and original deadline.
    /// No TCP listener, dispatch fallback, retries or public contract change.
    pub fn dispatch_persistent(
        &mut self,
        request: Request<'_>,
        runtime: RuntimeLimits,
        token: &CancellationToken,
        deadline: Instant,
    ) -> Result<Reply, PersistentDispatchError> {
        if self.gateway.lifecycle() != Lifecycle::Ready {
            return Err(PersistentDispatchError::Gateway(DispatchError::NotReady));
        }
        let deadline = ConnectionPort::transaction_deadline(deadline);
        checkpoint(token, deadline).map_err(PersistentDispatchError::Gateway)?;
        if request.path == HEALTH_PATH {
            if request.method != Method::Get {
                return Err(PersistentDispatchError::Gateway(
                    DispatchError::MethodNotAllowed,
                ));
            }
            if !request.body.is_empty() {
                return Err(PersistentDispatchError::Gateway(
                    DispatchError::UnexpectedBody,
                ));
            }
            // A quarantined write owner is not ready for persistent CRUD,
            // even if the database is reachable. Read observations remain
            // permitted once the worker slot is recovered.
            if self.writes_blocked {
                return Err(PersistentDispatchError::Write(
                    ProductTransitionError::WritesBlocked,
                ));
            }
            return match self.check(token, deadline) {
                ProbeOutcome::Ready => Ok(Reply::Healthy),
                error => Err(PersistentDispatchError::Health(error)),
            };
        }
        match self.gateway.persistent_operation(request.path) {
            Some(DomainOperation::Transition) => self
                .transition_product(request, runtime, token, deadline)
                .map(Reply::Value)
                .map_err(PersistentDispatchError::Write),
            Some(DomainOperation::SnapshotList) => self
                .list_persistent(request, runtime, token, deadline)
                .map(Reply::Value),
            _ => Err(PersistentDispatchError::Gateway(DispatchError::NotFound)),
        }
    }

    /// Uncertain commit is sticky for the lifetime of this owner. Not a
    /// durable cross-process idempotency or recovery mechanism.
    pub fn writes_blocked(&self) -> bool {
        self.writes_blocked
    }

    pub fn lifecycle(&self) -> Lifecycle {
        self.gateway.lifecycle()
    }

    pub fn counters(&self) -> PortCounters {
        self.port.counters()
    }

    pub fn occupied(&self) -> bool {
        self.port.occupied()
    }

    /// One monotonic deadline and one cancellation token are used for both
    /// stages. There is no cached success, retry, fallback or new budget.
    pub fn check(&mut self, token: &CancellationToken, deadline: Instant) -> ProbeOutcome {
        if self.gateway.lifecycle() != Lifecycle::Ready {
            return ProbeOutcome::NotReady;
        }
        if self.port.occupied() {
            return ProbeOutcome::Connection(CheckOutcome::CleanupUnconfirmed);
        }
        if let Err(error) = checkpoint(token, deadline) {
            return map_gateway_error(error);
        }
        match self
            .port
            .check_with_cancel(&self.config, self.scope, deadline, || token.is_cancelled())
        {
            CheckOutcome::Ready => {}
            CheckOutcome::Cancelled => return ProbeOutcome::Control(ControlExit::Cancelled),
            CheckOutcome::DeadlineExceeded => {
                return ProbeOutcome::Control(ControlExit::DeadlineExceeded);
            }
            outcome => return ProbeOutcome::Connection(outcome),
        }
        // The checked gateway must also be ready. Its own checkpoint uses
        // the original deadline, so a late worker success cannot admit it.
        let request = Request {
            method: Method::Get,
            path: HEALTH_PATH,
            content_type: None,
            body: &[],
        };
        match self.gateway.dispatch(request, token, deadline) {
            Ok(Reply::Healthy) => ProbeOutcome::Ready,
            Ok(Reply::Value(_)) => ProbeOutcome::Gateway(DispatchError::Internal),
            Err(error) => map_gateway_error(error),
        }
    }

    /// An explicit recovery attempt is required for a quarantined port.
    /// No new child may be created while the old child occupies the slot.
    pub fn recover(&mut self) -> bool {
        self.port.recover()
    }

    /// Draining forbids all subsequent readiness checks and snapshot reads.
    pub fn begin_drain(&mut self) {
        self.gateway.begin_drain();
    }

    /// False leaves this owner in the draining state; the caller must keep
    /// it and retry/escalate shutdown rather than replace the port.
    pub fn try_stop(&mut self) -> bool {
        self.begin_drain();
        if !self.port.recover() {
            return false;
        }
        self.gateway.stop();
        true
    }
}

fn map_gateway_error(error: DispatchError) -> ProbeOutcome {
    match error {
        DispatchError::Control(exit) => ProbeOutcome::Control(exit),
        DispatchError::NotReady => ProbeOutcome::NotReady,
        _ => ProbeOutcome::Gateway(error),
    }
}

#[cfg(test)]
mod tests;
