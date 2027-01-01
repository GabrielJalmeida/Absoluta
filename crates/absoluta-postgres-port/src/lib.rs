//! One supervised direct child per host-owned port. Only a fixed, read-only
//! fixture readiness operation is allowed in this slice. No raw SQL transport.

pub mod snapshot;

use std::num::NonZeroU16;
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

const ENABLE: &str = "ABS_PG_PROBE_ENABLE";
const PORT: &str = "ABS_PG_PROBE_PORT";
const PASSWORD: &str = "ABS_PG_PROBE_PASSWORD";
const SCOPE: &str = "ABS_PG_PROBE_SCOPE";
const OPT_IN: &str = "disposable-v1";
const POLL: Duration = Duration::from_millis(10);
const CLEANUP_GRACE: Duration = Duration::from_secs(1);
const MAX_OPERATION: Duration = Duration::from_secs(10);
// Closed exit codes shared with the isolated worker binary.
#[doc(hidden)]
pub const INVALID: u8 = 10;
#[doc(hidden)]
pub const UNAVAILABLE: u8 = 11;
#[doc(hidden)]
pub const REJECTED: u8 = 12;

/// Trusted host configuration; fixed IPv4 loopback address, role, database,
/// bounded secret. No Debug or Display implementation for credentials.
pub struct FixtureConfig {
    port: NonZeroU16,
    password: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfigError {
    Invalid,
}

impl FixtureConfig {
    pub fn new(port: u16, password: String) -> Result<Self, ConfigError> {
        let port = NonZeroU16::new(port).ok_or(ConfigError::Invalid)?;
        // This is a synthetic fixture secret, not a production password policy.
        // Printable ASCII only; no NUL, line break or unbounded input.
        if password.is_empty()
            || password.len() > 128
            || !password.bytes().all(|c| c.is_ascii_graphic())
        {
            return Err(ConfigError::Invalid);
        }
        Ok(Self { port, password })
    }

    #[doc(hidden)]
    pub fn fixture_port(&self) -> u16 {
        self.port.get()
    }

    // Worker-only parameter access, never serialized or logged.
    #[doc(hidden)]
    pub fn fixture_password(&self) -> &[u8] {
        self.password.as_bytes()
    }

    pub fn from_fixture_env() -> Result<Self, ConfigError> {
        if std::env::var(ENABLE).as_deref() != Ok(OPT_IN) {
            return Err(ConfigError::Invalid);
        }
        let port = std::env::var(PORT)
            .map_err(|_| ConfigError::Invalid)?
            .parse::<u16>()
            .map_err(|_| ConfigError::Invalid)?;
        let password = std::env::var(PASSWORD).map_err(|_| ConfigError::Invalid)?;
        Self::new(port, password)
    }
}

/// Only the two fixture scopes are representable; no principal or user input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FixtureScope {
    A,
    B,
}

impl FixtureScope {
    fn wire(self) -> &'static str {
        match self {
            Self::A => "1",
            Self::B => "2",
        }
    }

    #[doc(hidden)]
    pub fn from_wire() -> Result<Self, ConfigError> {
        match std::env::var(SCOPE).as_deref() {
            Ok("1") => Ok(Self::A),
            Ok("2") => Ok(Self::B),
            _ => Err(ConfigError::Invalid),
        }
    }

    #[doc(hidden)]
    pub fn id(self) -> i64 {
        match self {
            Self::A => 1,
            Self::B => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckOutcome {
    Ready,
    InvalidConfiguration,
    DatabaseUnavailable,
    FixtureRejected,
    SpawnFailed,
    WorkerFailed,
    DeadlineExceeded,
    Cancelled,
    /// A child still occupies the slot; never reuse until reap is confirmed.
    CleanupUnconfirmed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PortCounters {
    pub started: u64,
    pub reaped: u64,
}

/// A trusted host resolves the absolute worker executable path. One direct
/// child at a time through the exclusive borrow. No global or tree-wide quota
/// is claimed. A failed cleanup keeps ownership of the child handle.
pub struct ConnectionPort {
    worker: PathBuf,
    child: Option<Child>,
    counters: PortCounters,
}

impl ConnectionPort {
    pub fn new(worker: PathBuf) -> Result<Self, ConfigError> {
        if !worker.is_absolute() {
            return Err(ConfigError::Invalid);
        }
        Ok(Self {
            worker,
            child: None,
            counters: PortCounters::default(),
        })
    }

    pub fn counters(&self) -> PortCounters {
        self.counters
    }
    pub fn occupied(&self) -> bool {
        self.child.is_some()
    }

    /// Performs one read-only readiness check. The synchronous driver and
    /// connection close execute in the direct child, never in the host thread.
    /// `deadline` is an absolute monotonic deadline; late success is discarded.
    pub fn check(
        &mut self,
        config: &FixtureConfig,
        scope: FixtureScope,
        deadline: Instant,
        cancelled: &AtomicBool,
    ) -> CheckOutcome {
        self.check_with_cancel(config, scope, deadline, || {
            cancelled.load(Ordering::Acquire)
        })
    }

    /// Same supervisor using the trusted host's monotonic cancellation token.
    /// The callback must be nonblocking and must not panic.
    pub fn check_with_cancel(
        &mut self,
        config: &FixtureConfig,
        scope: FixtureScope,
        deadline: Instant,
        cancelled: impl Fn() -> bool,
    ) -> CheckOutcome {
        if self.child.is_some() {
            return CheckOutcome::CleanupUnconfirmed;
        }
        let deadline = deadline.min(Instant::now() + MAX_OPERATION);
        if let Some(reason) = stop_reason(deadline, &cancelled) {
            return reason;
        }
        let mut command = Command::new(&self.worker);
        command
            .env_clear()
            .env(ENABLE, OPT_IN)
            .env(PORT, config.port.get().to_string())
            .env(PASSWORD, &config.password)
            .env(SCOPE, scope.wire())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        // Windows system libraries can require SystemRoot. Never inherit
        // DATABASE_URL, PG*, PATH, unrelated application secrets or stdio.
        #[cfg(windows)]
        if let Some(root) = std::env::var_os("SystemRoot") {
            command.env("SystemRoot", root);
        }
        match command.spawn() {
            Ok(child) => {
                self.child = Some(child);
                self.counters.started += 1;
            }
            Err(_) => {
                return stop_reason(deadline, &cancelled).unwrap_or(CheckOutcome::SpawnFailed);
            }
        }
        loop {
            if let Some(reason) = stop_reason(deadline, &cancelled) {
                return if self.recover() {
                    reason
                } else {
                    CheckOutcome::CleanupUnconfirmed
                };
            }
            match self.poll_child() {
                Ok(Some(status)) => {
                    return stop_reason(deadline, &cancelled).unwrap_or_else(|| decode(status));
                }
                Ok(None) => {
                    thread::sleep(POLL.min(deadline.saturating_duration_since(Instant::now())))
                }
                Err(()) => {
                    return if self.recover() {
                        CheckOutcome::WorkerFailed
                    } else {
                        CheckOutcome::CleanupUnconfirmed
                    };
                }
            }
        }
    }

    fn poll_child(&mut self) -> Result<Option<ExitStatus>, ()> {
        let Some(child) = self.child.as_mut() else {
            return Err(());
        };
        match child.try_wait() {
            Ok(Some(status)) => {
                self.child = None;
                self.counters.reaped += 1;
                Ok(Some(status))
            }
            Ok(None) => Ok(None),
            Err(_) => Err(()),
        }
    }

    /// Kill is only a request, not evidence of termination. Confirm the
    /// direct child's exit with try_wait, or keep the slot quarantined.
    /// Explicitly retry recover() before reusing a quarantined port.
    pub fn recover(&mut self) -> bool {
        let Some(child) = self.child.as_mut() else {
            return true;
        };
        let until = Instant::now() + CLEANUP_GRACE;
        let _ = child.kill();
        loop {
            if let Ok(Some(_)) = self.poll_child() {
                return true;
            }
            if Instant::now() >= until {
                return false;
            }
            thread::sleep(POLL.min(until.saturating_duration_since(Instant::now())));
        }
    }
}

impl Drop for ConnectionPort {
    fn drop(&mut self) {
        // Best effort only. An owning service must retain an unconfirmed
        // port and escalate shutdown, not drop it and create a replacement.
        let _ = self.recover();
    }
}

fn stop_reason(deadline: Instant, cancelled: &impl Fn() -> bool) -> Option<CheckOutcome> {
    if cancelled() {
        Some(CheckOutcome::Cancelled)
    } else if Instant::now() >= deadline {
        Some(CheckOutcome::DeadlineExceeded)
    } else {
        None
    }
}

fn decode(status: ExitStatus) -> CheckOutcome {
    match status.code() {
        Some(0) => CheckOutcome::Ready,
        Some(code) if code == i32::from(INVALID) => CheckOutcome::InvalidConfiguration,
        Some(code) if code == i32::from(UNAVAILABLE) => CheckOutcome::DatabaseUnavailable,
        Some(code) if code == i32::from(REJECTED) => CheckOutcome::FixtureRejected,
        _ => CheckOutcome::WorkerFailed,
    }
}
