//! Synthetic loopback failures run on both operating systems.
//! Real readiness is opt-in and uses only the disposable fixture.
use absoluta_postgres_poc::connection::{
    CheckOutcome, ConnectionPort, FixtureConfig, FixtureScope, PortCounters,
};
use std::io::{ErrorKind, Read};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

fn port() -> ConnectionPort {
    ConnectionPort::new(PathBuf::from(env!("CARGO_BIN_EXE_abs-pg-connect-worker"))).unwrap()
}

fn config(port: u16) -> FixtureConfig {
    FixtureConfig::new(port, "synthetic-only".to_owned()).unwrap()
}

fn later() -> Instant {
    Instant::now() + Duration::from_secs(5)
}

fn reaped(port: &ConnectionPort, count: u64) {
    assert_eq!(
        port.counters(),
        PortCounters {
            started: count,
            reaped: count
        }
    );
    assert!(!port.occupied());
}

fn peer(stall: bool, cancel: Option<Arc<AtomicBool>>) -> (u16, JoinHandle<bool>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    listener.set_nonblocking(true).unwrap();
    let handle = thread::spawn(move || {
        let until = Instant::now() + Duration::from_secs(8);
        let mut socket = loop {
            match listener.accept() {
                Ok((socket, _)) => break socket,
                Err(e) if e.kind() == ErrorKind::WouldBlock && Instant::now() < until => {
                    thread::sleep(Duration::from_millis(10))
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
        if let Some(cancel) = cancel {
            cancel.store(true, Ordering::Release);
        }
        // Read but never answer any bytes, including the startup handshake.
        // A return of true means the accepted socket really closed/reset.
        let mut buf = [0; 1024];
        while Instant::now() < until {
            match socket.read(&mut buf) {
                Ok(0) => return true,
                Ok(_) => {}
                Err(e)
                    if matches!(
                        e.kind(),
                        ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted
                    ) =>
                {
                    return true;
                }
                Err(e)
                    if matches!(
                        e.kind(),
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
fn invalid_configuration_and_preflight_never_spawn() {
    assert!(FixtureConfig::new(0, "x".to_owned()).is_err());
    for invalid in ["", "a\nb", "a b", "a\0b", "á", &"x".repeat(129)] {
        assert!(FixtureConfig::new(1, invalid.to_owned()).is_err());
    }
    assert!(ConnectionPort::new(PathBuf::from("relative-worker")).is_err());
    let mut p = port();
    let config = config(1);
    let cancelled = AtomicBool::new(false);
    assert_eq!(
        p.check(&config, FixtureScope::A, Instant::now(), &cancelled),
        CheckOutcome::DeadlineExceeded
    );
    cancelled.store(true, Ordering::Release);
    assert_eq!(
        p.check(&config, FixtureScope::B, later(), &cancelled),
        CheckOutcome::Cancelled
    );
    reaped(&p, 0);
    assert!(p.recover());
}

#[test]
fn spawn_failure_is_redacted_and_does_not_occupy() {
    let path = std::env::temp_dir()
        .join(format!("abs-invalid-worker-{}", std::process::id()))
        .join("missing");
    let mut p = ConnectionPort::new(path).unwrap();
    assert_eq!(
        p.check(
            &config(1),
            FixtureScope::A,
            later(),
            &AtomicBool::new(false)
        ),
        CheckOutcome::SpawnFailed
    );
    reaped(&p, 0);
}

#[test]
fn abrupt_disconnect_is_redacted() {
    let (number, server) = peer(false, None);
    let mut p = port();
    assert_eq!(
        p.check(
            &config(number),
            FixtureScope::A,
            later(),
            &AtomicBool::new(false)
        ),
        CheckOutcome::DatabaseUnavailable
    );
    assert!(server.join().unwrap());
    reaped(&p, 1);
}

#[test]
fn stalled_handshake_deadline_reaps_worker_and_allows_next_check() {
    let (number, server) = peer(true, None);
    let mut p = port();
    let started = Instant::now();
    assert_eq!(
        p.check(
            &config(number),
            FixtureScope::A,
            started + Duration::from_secs(2),
            &AtomicBool::new(false)
        ),
        CheckOutcome::DeadlineExceeded
    );
    assert!(started.elapsed() < Duration::from_secs(5));
    reaped(&p, 1);
    assert!(server.join().unwrap());
    let (number, server) = peer(false, None);
    assert_eq!(
        p.check(
            &config(number),
            FixtureScope::B,
            later(),
            &AtomicBool::new(false)
        ),
        CheckOutcome::DatabaseUnavailable
    );
    assert!(server.join().unwrap());
    reaped(&p, 2);
}

#[test]
fn cancellation_after_accept_reaps_worker_and_closes_socket() {
    let cancelled = Arc::new(AtomicBool::new(false));
    let (number, server) = peer(true, Some(Arc::clone(&cancelled)));
    let mut p = port();
    assert_eq!(
        p.check(&config(number), FixtureScope::B, later(), &cancelled),
        CheckOutcome::Cancelled
    );
    reaped(&p, 1);
    assert!(server.join().unwrap());
    assert!(p.recover());
}

#[test]
#[ignore = "requires the disposable PostgreSQL fixture"]
fn real_fixture_readiness_and_rejected_authentication() {
    let mut p = port();
    let fixture = FixtureConfig::from_fixture_env().unwrap();
    let cancelled = AtomicBool::new(false);
    for scope in [FixtureScope::A, FixtureScope::B] {
        assert_eq!(
            p.check(&fixture, scope, later(), &cancelled),
            CheckOutcome::Ready
        );
    }
    let number = std::env::var("ABS_PG_PROBE_PORT").unwrap().parse().unwrap();
    assert_eq!(
        p.check(&config(number), FixtureScope::A, later(), &cancelled),
        CheckOutcome::DatabaseUnavailable
    );
    reaped(&p, 3);
}
