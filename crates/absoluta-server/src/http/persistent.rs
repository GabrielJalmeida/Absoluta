//! Local-only PostgreSQL fixture, available only with both host features.
//! The HTTP worker owns the same checked gateway and one supervised port.
//! No request may select a scope, executable, credential, or SQL.

use std::path::PathBuf;

use absoluta_core::RuntimeLimits;
use absoluta_postgres_port::{
    ConnectionPort, FixtureConfig, FixtureScope, ReadError, TransactionFailure,
};

use crate::postgres_probe::{
    PersistentDispatchError, PostgresProbeGateway, ProbeOutcome, ProductReadError,
    ProductTransitionError,
};

use super::*;

/// Separate operator opt-in. The published address indicates that the
/// checked fixture has booted, not that PostgreSQL is ready: GET /health
/// performs a fresh supervised check on the same exclusive worker.
/// A transport error/disconnect is not proof of rollback. No automatic
/// retries, failover to memory, or restart of a quarantined owner.
pub async fn serve_persistent_fixture(
    ready: oneshot::Sender<SocketAddr>,
    shutdown: oneshot::Receiver<()>,
    worker: PathBuf,
    config: FixtureConfig,
    scope: FixtureScope,
) -> io::Result<()> {
    serve_kind(
        ready,
        shutdown,
        WorkerKind::Persistent(PersistentFixture {
            worker,
            config,
            scope,
        }),
    )
    .await
}

pub(super) struct PersistentFixture {
    worker: PathBuf,
    config: FixtureConfig,
    scope: FixtureScope,
}

pub(super) fn worker(
    jobs: mpsc::Receiver<Job>,
    boot: oneshot::Sender<bool>,
    fixture: PersistentFixture,
) {
    let exports: Vec<_> = DOMAIN_ROUTES.iter().map(|route| route.root).collect();
    let Ok(project) = ModuleProject::load_with("estoque", &exports, |name, limit| {
        (name == "estoque.abs" && DOMAIN_FIXTURE.len() <= limit)
            .then(|| DOMAIN_FIXTURE.as_bytes().to_vec())
    }) else {
        let _ = boot.send(false);
        return;
    };
    let Ok(gateway) =
        DomainGateway::boot_manifest(&project, &DOMAIN_ROUTES, CodecLimits::default())
    else {
        let _ = boot.send(false);
        return;
    };
    let Ok(port) = ConnectionPort::new(fixture.worker) else {
        let _ = boot.send(false);
        return;
    };
    let mut gateway = PostgresProbeGateway::new(gateway, port, fixture.config, fixture.scope);
    serve_jobs(jobs, boot, |request, token, deadline| {
        gateway
            .dispatch_persistent(request, RuntimeLimits::default(), token, deadline)
            .map_err(transport_error)
    });
    // Admission has closed. Never abandon a still-occupied port and
    // report successful shutdown. Retry cleanup ONLY, not business work.
    if !gateway.try_stop() {
        eprintln!("persistent fixture draining: worker cleanup unconfirmed");
        while !gateway.try_stop() {
            thread::sleep(Duration::from_millis(100));
        }
    }
}

/// Only the existing candidate vocabulary is used. Do not translate an
/// uncertain commit into a domain fail, deadline, or claim of rollback.
/// The persistent owner retains the sticky write latch before mapping.
fn transport_error(error: PersistentDispatchError) -> DispatchError {
    use PersistentDispatchError::{Gateway, Health, Read, Write};
    match error {
        Gateway(error)
        | Health(ProbeOutcome::Gateway(error))
        | Read(ProductReadError::Gateway(error))
        | Write(ProductTransitionError::Gateway(error)) => error,
        Health(ProbeOutcome::Control(exit))
        | Read(ProductReadError::Control(exit))
        | Write(ProductTransitionError::Control(exit)) => DispatchError::Control(exit),
        Health(ProbeOutcome::NotReady | ProbeOutcome::Connection(_))
        | Read(
            ProductReadError::NotReady | ProductReadError::Connection(ReadError::Connection(_)),
        )
        | Write(
            ProductTransitionError::NotReady
            | ProductTransitionError::WritesBlocked
            | ProductTransitionError::Transaction(TransactionFailure::Connection(_)),
        ) => DispatchError::NotReady,
        Write(ProductTransitionError::CommitUnknown(_)) => {
            // Fixed diagnostic: no request data, credentials, SQL or worker output.
            eprintln!("persistent fixture: commit outcome unknown; writes blocked");
            DispatchError::Internal
        }
        _ => DispatchError::Internal,
    }
}

#[cfg(test)]
mod tests;
