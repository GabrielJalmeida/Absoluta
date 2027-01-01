//! One supervised direct child per host-owned port. Fixed fixture readiness,
//! read-only snapshot and closed experimental transaction. No raw SQL transport.

pub mod idempotency_wire;
pub mod reservation;
pub mod reservation_receipt;
pub mod reservation_wire;
pub mod snapshot;
pub mod snapshot_wire;
mod transaction_port;
pub mod transaction_wire;
pub use transaction_port::{
    IdempotencyRequest, ReservationRequest, TransactionFailure, TransactionRequest,
    TransactionResult,
};

use snapshot::{ProductRow, SnapshotLimits};
use snapshot_wire::WireError;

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
const OPERATION: &str = "ABS_PG_PROBE_OPERATION";
const READ_SNAPSHOT: &str = "read-snapshot-v1";
const TRANSACTION: &str = "transaction-v1";
const RESERVATION_TRANSACTION: &str = "reservation-transaction-v1";
const IDEM_TRANSACTION: &str = "reservation-receipt-v1";
const IDEM_LOOKUP: &str = "reservation-receipt-lookup-v1";
const REQUEST_KEY: &str = "ABS_PG_PROBE_REQUEST_KEY";
const REQUEST_KIND: &str = "ABS_PG_PROBE_REQUEST_KIND";
const REQUEST_ID: &str = "ABS_PG_PROBE_REQUEST_ID";
const REQUEST_QUANTITY: &str = "ABS_PG_PROBE_REQUEST_QUANTITY";
const ROWS: &str = "ABS_PG_PROBE_ROWS";
const NAME_BYTES: &str = "ABS_PG_PROBE_NAME_BYTES";
const TOTAL_BYTES: &str = "ABS_PG_PROBE_TOTAL_BYTES";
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
#[doc(hidden)]
pub const ROW_LIMIT: u8 = 13;
#[doc(hidden)]
pub const NAME_LIMIT: u8 = 14;
#[doc(hidden)]
pub const TOTAL_TEXT_LIMIT: u8 = 15;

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

/// Worker-only operation selector. Absence is the unchanged readiness path.
/// The parent sets all snapshot budgets for reads or transactions; no fallback,
/// clamping or arbitrary SQL.
#[doc(hidden)]
pub fn worker_snapshot_limits() -> Result<Option<SnapshotLimits>, ConfigError> {
    let Some(operation) = std::env::var_os(OPERATION) else {
        return Ok(None);
    };
    if operation != READ_SNAPSHOT && operation != TRANSACTION {
        return Err(ConfigError::Invalid);
    }
    let bound = |key| {
        let raw = std::env::var(key).map_err(|_| ConfigError::Invalid)?;
        let value = raw.parse::<usize>().map_err(|_| ConfigError::Invalid)?;
        if value.to_string() != raw {
            return Err(ConfigError::Invalid);
        }
        Ok(value)
    };
    let rows = bound(ROWS)?;
    let name = bound(NAME_BYTES)?;
    let total = bound(TOTAL_BYTES)?;
    let limits = SnapshotLimits::new(rows, name, total);
    if limits.rows() as usize != rows
        || limits.name_bytes() as usize != name
        || limits.total_bytes() as usize != total
    {
        return Err(ConfigError::Invalid);
    }
    Ok(Some(limits))
}

/// Worker-only selector; operation and bounds must be validated together.
#[doc(hidden)]
pub fn worker_transaction_requested() -> bool {
    std::env::var_os(OPERATION).is_some_and(|value| value == TRANSACTION)
}

/// Separate closed reservation operation; product budgets must not be present.
#[doc(hidden)]
pub fn worker_reservation_requested() -> bool {
    std::env::var_os(OPERATION).is_some_and(|value| value == RESERVATION_TRANSACTION)
        && [ROWS, NAME_BYTES, TOTAL_BYTES]
            .iter()
            .all(|key| std::env::var_os(key).is_none())
}

/// Trusted worker dispatch, distinct from every earlier operation. No
/// request fields accepted on readiness/product/plain reservation paths.
#[doc(hidden)]
pub fn worker_idempotency_request()
-> Result<Option<(i64, reservation_receipt::ReservationCommand, bool)>, ConfigError> {
    use reservation_receipt::ReservationCommand;
    let operation = std::env::var(OPERATION).ok();
    let keys = [REQUEST_KEY, REQUEST_KIND, REQUEST_ID, REQUEST_QUANTITY];
    let lookup = match operation.as_deref() {
        Some(IDEM_TRANSACTION) => false,
        Some(IDEM_LOOKUP) => true,
        _ => {
            return if keys.iter().any(|k| std::env::var_os(k).is_some()) {
                Err(ConfigError::Invalid)
            } else {
                Ok(None)
            };
        }
    };
    if [ROWS, NAME_BYTES, TOTAL_BYTES]
        .iter()
        .any(|k| std::env::var_os(k).is_some())
    {
        return Err(ConfigError::Invalid);
    }
    let number = |key| {
        let raw = std::env::var(key).map_err(|_| ConfigError::Invalid)?;
        let n = raw.parse::<i64>().map_err(|_| ConfigError::Invalid)?;
        if raw != n.to_string() {
            return Err(ConfigError::Invalid);
        }
        Ok(n)
    };
    let key = number(REQUEST_KEY)?;
    if key <= 0 {
        return Err(ConfigError::Invalid);
    }
    let id = number(REQUEST_ID)?;
    let quantity = number(REQUEST_QUANTITY)?;
    let command = match std::env::var(REQUEST_KIND).as_deref() {
        Ok("reserve") => ReservationCommand::Reserve { id, quantity },
        Ok("cancel") if quantity == 0 => ReservationCommand::Cancel { id },
        _ => return Err(ConfigError::Invalid),
    };
    Ok(Some((key, command, lookup)))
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

/// Read-only channel outcomes are sanitized; neither errors nor status codes
/// contain submitted content, SQL, credentials or a partial snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadError {
    Connection(CheckOutcome),
    RowLimit,
    NameLimit,
    TotalTextLimit,
    Protocol(WireError),
}

type SnapshotReader = thread::JoinHandle<Result<Vec<ProductRow>, WireError>>;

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
    reader: Option<SnapshotReader>,
    transaction_io: Option<transaction_port::TransactionIo>,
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
            reader: None,
            transaction_io: None,
            counters: PortCounters::default(),
        })
    }

    pub fn counters(&self) -> PortCounters {
        self.counters
    }
    pub fn occupied(&self) -> bool {
        self.child.is_some() || self.reader.is_some() || self.transaction_io.is_some()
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
        if self.occupied() {
            return CheckOutcome::CleanupUnconfirmed;
        }
        let deadline = deadline.min(Instant::now() + MAX_OPERATION);
        if let Some(reason) = stop_reason(deadline, &cancelled) {
            return reason;
        }
        let mut command = self.command(config, scope);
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

    fn command(&self, config: &FixtureConfig, scope: FixtureScope) -> Command {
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
        command
    }

    /// One bounded read-only snapshot, supervised by the same exclusive slot
    /// as readiness. The pipe reader runs independently so a full pipe cannot
    /// deadlock process completion. Neither child exit nor EOF alone is success.
    pub fn read_with_cancel(
        &mut self,
        config: &FixtureConfig,
        scope: FixtureScope,
        limits: SnapshotLimits,
        deadline: Instant,
        cancelled: impl Fn() -> bool,
    ) -> Result<Vec<ProductRow>, ReadError> {
        if self.occupied() {
            return Err(ReadError::Connection(CheckOutcome::CleanupUnconfirmed));
        }
        let deadline = deadline.min(Instant::now() + MAX_OPERATION);
        if let Some(reason) = stop_reason(deadline, &cancelled) {
            return Err(ReadError::Connection(reason));
        }
        let mut command = self.command(config, scope);
        command
            .env(OPERATION, READ_SNAPSHOT)
            .env(ROWS, limits.rows().to_string())
            .env(NAME_BYTES, limits.name_bytes().to_string())
            .env(TOTAL_BYTES, limits.total_bytes().to_string())
            .stdout(Stdio::piped());
        let mut child = command.spawn().map_err(|_| {
            ReadError::Connection(
                stop_reason(deadline, &cancelled).unwrap_or(CheckOutcome::SpawnFailed),
            )
        })?;
        let output = child.stdout.take();
        self.child = Some(child);
        self.counters.started += 1;
        let Some(mut output) = output else {
            return Err(self.abort_read(ReadError::Connection(CheckOutcome::WorkerFailed)));
        };
        let reader = thread::Builder::new()
            .name("abs-pg-snapshot-reader".to_owned())
            .spawn(move || snapshot_wire::read_snapshot(&mut output, scope, limits));
        match reader {
            Ok(reader) => self.reader = Some(reader),
            Err(_) => {
                return Err(self.abort_read(ReadError::Connection(CheckOutcome::WorkerFailed)));
            }
        }
        let mut status = None;
        let mut decoded = None;
        loop {
            if let Some(reason) = stop_reason(deadline, &cancelled) {
                return Err(self.abort_read(ReadError::Connection(reason)));
            }
            if status.is_none() {
                match self.poll_child() {
                    Ok(value) => status = value,
                    Err(()) => {
                        return Err(
                            self.abort_read(ReadError::Connection(CheckOutcome::WorkerFailed))
                        );
                    }
                }
            }
            // is_finished is the prerequisite: never block in join on a
            // reader whose pipe is still open.
            if self
                .reader
                .as_ref()
                .is_some_and(thread::JoinHandle::is_finished)
                && let Some(reader) = self.reader.take()
            {
                decoded = Some(reader.join().unwrap_or(Err(WireError::Io)));
            }
            match (status.take(), decoded.take()) {
                (Some(status), Some(frame)) => {
                    if let Some(reason) = stop_reason(deadline, &cancelled) {
                        return Err(ReadError::Connection(reason));
                    }
                    return decode_read(status, frame);
                }
                (pending_status, pending_frame) => {
                    status = pending_status;
                    decoded = pending_frame;
                }
            }
            thread::sleep(POLL.min(deadline.saturating_duration_since(Instant::now())));
        }
    }

    fn abort_read(&mut self, error: ReadError) -> ReadError {
        if self.recover() {
            error
        } else {
            ReadError::Connection(CheckOutcome::CleanupUnconfirmed)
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
        if !self.occupied() {
            return true;
        }
        if let Some(child) = self.child.as_mut() {
            let _ = child.kill();
        }
        let until = Instant::now() + CLEANUP_GRACE;
        loop {
            if self.child.is_some() {
                let _ = self.poll_child();
            }
            // EOF or a decoding error must have terminated the reader, even
            // when the child has already been reaped. Keep a stuck reader
            // quarantined rather than detaching it to admit another operation.
            if self
                .reader
                .as_ref()
                .is_some_and(thread::JoinHandle::is_finished)
                && let Some(reader) = self.reader.take()
            {
                let _ = reader.join();
            }
            if self
                .transaction_io
                .as_ref()
                .is_some_and(thread::JoinHandle::is_finished)
                && let Some(io) = self.transaction_io.take()
            {
                let _ = io.join();
            }
            if !self.occupied() {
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

fn decode_read(
    status: ExitStatus,
    frame: Result<Vec<ProductRow>, WireError>,
) -> Result<Vec<ProductRow>, ReadError> {
    match status.code() {
        Some(0) => frame.map_err(ReadError::Protocol),
        Some(code) if code == i32::from(ROW_LIMIT) => Err(ReadError::RowLimit),
        Some(code) if code == i32::from(NAME_LIMIT) => Err(ReadError::NameLimit),
        Some(code) if code == i32::from(TOTAL_TEXT_LIMIT) => Err(ReadError::TotalTextLimit),
        _ => Err(ReadError::Connection(decode(status))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;

    #[test]
    fn fixture_secret_is_bounded_and_worker_command_has_no_secret_arguments() {
        for invalid in [
            String::new(),
            "x".repeat(129),
            "line\nbreak".to_owned(),
            "nul\0byte".to_owned(),
            "contains space".to_owned(),
        ] {
            assert!(matches!(
                FixtureConfig::new(1, invalid),
                Err(ConfigError::Invalid)
            ));
        }
        let marker = "synthetic-fixture-marker";
        let config = FixtureConfig::new(1, marker.to_owned()).unwrap();
        let port = ConnectionPort::new(std::env::current_exe().unwrap()).unwrap();
        let command = port.command(&config, FixtureScope::B);
        assert_eq!(command.get_args().count(), 0);
        let required = [ENABLE, PORT, PASSWORD, SCOPE];
        for key in required {
            assert!(
                command
                    .get_envs()
                    .any(|(name, value)| { name == OsStr::new(key) && value.is_some() })
            );
        }
        for (key, _) in command.get_envs() {
            let system_root = cfg!(windows) && key == OsStr::new("SystemRoot");
            assert!(system_root || required.iter().any(|name| key == OsStr::new(name)));
        }
        // Never print credentials, even in an assertion failure.
        assert!(command.get_envs().any(|(key, value)| {
            key == OsStr::new(PASSWORD) && value == Some(OsStr::new(marker))
        }));
        assert!(
            command
                .get_envs()
                .any(|(key, value)| { key == OsStr::new(SCOPE) && value == Some(OsStr::new("2")) })
        );
        assert_eq!(port.counters(), PortCounters::default());
    }

    #[test]
    fn reader_without_eof_quarantines_the_shared_slot_until_join() {
        let mut port = ConnectionPort::new(std::env::current_exe().unwrap()).unwrap();
        let (send, receive) = std::sync::mpsc::channel::<()>();
        port.reader = Some(thread::spawn(move || {
            receive.recv().unwrap();
            Ok(Vec::new())
        }));
        assert!(!port.recover());
        assert!(port.occupied());
        let config = FixtureConfig::new(1, "test-only".to_owned()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(3);
        assert_eq!(
            port.check_with_cancel(&config, FixtureScope::A, deadline, || false),
            CheckOutcome::CleanupUnconfirmed
        );
        assert_eq!(
            port.read_with_cancel(
                &config,
                FixtureScope::A,
                SnapshotLimits::default(),
                deadline,
                || false
            ),
            Err(ReadError::Connection(CheckOutcome::CleanupUnconfirmed))
        );
        assert_eq!(port.counters(), PortCounters::default());
        send.send(()).unwrap();
        assert!(port.recover());
        assert!(!port.occupied());
    }

    #[test]
    fn transaction_io_quarantines_shared_slot_until_join() {
        let mut port = ConnectionPort::new(std::env::current_exe().unwrap()).unwrap();
        let (send, receive) = std::sync::mpsc::channel::<()>();
        port.transaction_io = Some(thread::spawn(move || {
            receive.recv().unwrap();
            Ok(transaction_wire::Resolution::RolledBack)
        }));
        assert!(!port.recover());
        assert!(port.occupied());
        let config = FixtureConfig::new(1, "test-only".to_owned()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(3);
        assert_eq!(
            port.check_with_cancel(&config, FixtureScope::A, deadline, || false),
            CheckOutcome::CleanupUnconfirmed
        );
        assert_eq!(
            port.read_with_cancel(
                &config,
                FixtureScope::A,
                SnapshotLimits::default(),
                deadline,
                || false
            ),
            Err(ReadError::Connection(CheckOutcome::CleanupUnconfirmed))
        );
        assert_eq!(
            port.transact_with_cancel(
                TransactionRequest {
                    config: &config,
                    scope: FixtureScope::A,
                    limits: SnapshotLimits::default(),
                    deadline
                },
                || false,
                |_| panic!("occupied"),
                |_| panic!("occupied")
            ),
            TransactionResult::NotCommitted(TransactionFailure::Connection(
                CheckOutcome::CleanupUnconfirmed
            ))
        );
        assert_eq!(port.counters(), PortCounters::default());
        send.send(()).unwrap();
        assert!(port.recover());
        assert!(!port.occupied());
    }
}
