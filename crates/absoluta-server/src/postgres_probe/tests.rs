//! Exercise the actual checked domain bridge. The ignored tests explicitly
//! require the separately built, trusted worker executable.
use super::*;
use crate::contract::DOMAIN_ROUTES;
use absoluta_core::backend_codec::CodecLimits;
use absoluta_core::backend_project::ModuleProject;
use std::io::{ErrorKind, Read};
use std::net::TcpListener;
use std::path::PathBuf;
use std::thread::{self, JoinHandle};
use std::time::Duration;

fn project() -> ModuleProject {
    let source = include_str!("../../fixtures/domain_http.abs");
    let exports: Vec<_> = DOMAIN_ROUTES.iter().map(|route| route.root).collect();
    ModuleProject::load_with("estoque", &exports, |name, limit| {
        (name == "estoque.abs" && source.len() <= limit).then(|| source.as_bytes().to_vec())
    })
    .unwrap()
}

fn bridge<'a>(
    project: &'a ModuleProject,
    worker: PathBuf,
    config: FixtureConfig,
    scope: FixtureScope,
) -> PostgresProbeGateway<'a> {
    let gateway =
        DomainGateway::boot_manifest(project, &DOMAIN_ROUTES, CodecLimits::default()).unwrap();
    PostgresProbeGateway::new(gateway, ConnectionPort::new(worker).unwrap(), config, scope)
}

fn fake_config(port: u16) -> FixtureConfig {
    FixtureConfig::new(port, "synthetic-host-only".to_owned()).unwrap()
}

fn worker() -> PathBuf {
    PathBuf::from(std::env::var_os("ABS_PG_HOST_WORKER").expect("trusted worker path required"))
}

fn later() -> Instant {
    Instant::now() + Duration::from_secs(5)
}

fn reaped(gate: &PostgresProbeGateway<'_>, count: u64) {
    assert_eq!(
        gate.counters(),
        PortCounters {
            started: count,
            reaped: count
        }
    );
    assert!(!gate.occupied());
}

#[test]
fn preflight_and_drain_do_not_spawn_or_enable_business_dispatch() {
    let project = project();
    let mut gate = bridge(
        &project,
        std::env::current_exe().unwrap(),
        fake_config(1),
        FixtureScope::A,
    );
    let token = CancellationToken::new();
    assert_eq!(
        gate.check(&token, Instant::now()),
        ProbeOutcome::Control(ControlExit::DeadlineExceeded)
    );
    token.cancel();
    assert_eq!(
        gate.check(&token, Instant::now()),
        ProbeOutcome::Control(ControlExit::Cancelled)
    );
    reaped(&gate, 0);
    gate.begin_drain();
    assert_eq!(gate.lifecycle(), Lifecycle::Draining);
    assert_eq!(
        gate.check(&CancellationToken::new(), later()),
        ProbeOutcome::NotReady
    );
    assert!(gate.try_stop());
    assert_eq!(gate.lifecycle(), Lifecycle::Stopped);
    assert_eq!(
        gate.check(&CancellationToken::new(), later()),
        ProbeOutcome::NotReady
    );
    assert!(gate.try_stop());
    reaped(&gate, 0);
}

// Accept the real worker's socket, then either close immediately or consume
// bytes without responding. The accepted socket must actually close/reset.
fn peer(stall: bool, cancellation: Option<CancellationToken>) -> (u16, JoinHandle<bool>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    listener.set_nonblocking(true).unwrap();
    let handle = thread::spawn(move || {
        let until = Instant::now() + Duration::from_secs(8);
        let mut socket = loop {
            match listener.accept() {
                Ok((socket, _)) => break socket,
                Err(error) if error.kind() == ErrorKind::WouldBlock && Instant::now() < until => {
                    thread::sleep(Duration::from_millis(10));
                }
                Err(_) => return false,
            }
        };
        if !stall {
            return true;
        }
        socket.set_nonblocking(false).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_millis(100)))
            .unwrap();
        if let Some(token) = cancellation {
            token.cancel();
        }
        let mut bytes = [0; 1024];
        while Instant::now() < until {
            match socket.read(&mut bytes) {
                Ok(0) => return true,
                Ok(_) => {}
                Err(error)
                    if matches!(
                        error.kind(),
                        ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted
                    ) =>
                {
                    return true;
                }
                Err(error)
                    if matches!(
                        error.kind(),
                        ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                    ) => {}
                Err(_) => return false,
            }
        }
        false
    });
    (port, handle)
}

#[test]
#[ignore = "requires trusted separately built PostgreSQL worker"]
fn synthetic_abrupt_disconnect_is_not_readiness() {
    let project = project();
    let (number, server) = peer(false, None);
    let mut gate = bridge(&project, worker(), fake_config(number), FixtureScope::A);
    assert_eq!(
        gate.check(&CancellationToken::new(), later()),
        ProbeOutcome::Connection(CheckOutcome::DatabaseUnavailable)
    );
    assert!(server.join().unwrap());
    reaped(&gate, 1);
    assert!(gate.try_stop());
}

#[test]
#[ignore = "requires trusted separately built PostgreSQL worker"]
fn synthetic_stalled_handshake_obeys_original_deadline() {
    let project = project();
    let (number, server) = peer(true, None);
    let mut gate = bridge(&project, worker(), fake_config(number), FixtureScope::A);
    let start = Instant::now();
    assert_eq!(
        gate.check(&CancellationToken::new(), start + Duration::from_secs(2)),
        ProbeOutcome::Control(ControlExit::DeadlineExceeded)
    );
    assert!(start.elapsed() < Duration::from_secs(5));
    assert!(server.join().unwrap());
    reaped(&gate, 1);
    assert!(gate.try_stop());
}

#[test]
#[ignore = "requires trusted separately built PostgreSQL worker"]
fn synthetic_host_token_cancel_after_accept_reaps_worker() {
    let project = project();
    let token = CancellationToken::new();
    let (number, server) = peer(true, Some(token.clone()));
    let mut gate = bridge(&project, worker(), fake_config(number), FixtureScope::B);
    assert_eq!(
        gate.check(&token, later()),
        ProbeOutcome::Control(ControlExit::Cancelled)
    );
    assert!(server.join().unwrap());
    reaped(&gate, 1);
    assert!(gate.recover());
    assert!(gate.try_stop());
}

#[test]
#[ignore = "requires disposable PostgreSQL fixture and trusted worker"]
fn real_fixed_scopes_and_no_cached_readiness() {
    let project = project();
    for scope in [FixtureScope::A, FixtureScope::B] {
        let mut gate = bridge(
            &project,
            worker(),
            FixtureConfig::from_fixture_env().unwrap(),
            scope,
        );
        for _ in 0..2 {
            assert_eq!(
                gate.check(&CancellationToken::new(), later()),
                ProbeOutcome::Ready
            );
        }
        reaped(&gate, 2);
        assert!(gate.try_stop());
    }
    let config = FixtureConfig::from_fixture_env().unwrap();
    let mut gate = bridge(
        &project,
        worker(),
        fake_config(config.fixture_port()),
        FixtureScope::A,
    );
    assert_eq!(
        gate.check(&CancellationToken::new(), later()),
        ProbeOutcome::Connection(CheckOutcome::DatabaseUnavailable)
    );
    reaped(&gate, 1);
    assert!(gate.try_stop());
}
