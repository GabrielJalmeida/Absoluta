//! Opt-in host-only readiness and snapshot bridge. It owns the checked domain gateway
//! and the same supervised worker port as the isolated PostgreSQL proof.
//! No HTTP listener, business dispatch, persisted state or database driver
//! is exposed by this bridge.

mod product_mapping;
pub use product_mapping::{MappingError, ProductMapper};

use std::time::Instant;

use absoluta_core::RuntimeLimits;
use absoluta_core::backend_control::{CancellationToken, ControlExit};
use absoluta_core::backend_domain::DomainValue;
use absoluta_postgres_port::{
    CheckOutcome, ConnectionPort, FixtureConfig, FixtureScope, PortCounters, ReadError,
};

use crate::domain::DomainGateway;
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
/// The checked gateway remains private: a successful probe does not make
/// its in-memory CRUD durable and cannot be used to dispatch business calls.
pub struct PostgresProbeGateway<'a> {
    gateway: DomainGateway<'a>,
    port: ConnectionPort,
    config: FixtureConfig,
    scope: FixtureScope,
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
