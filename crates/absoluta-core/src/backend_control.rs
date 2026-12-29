//! Experimental, in-process control for one pure invocation.
//!
//! No scheduler, host authority or wall-clock guarantee. Cancel is monotonic;
//! the deadline is an opaque monotonic Instant supplied by trusted Rust code.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlExit {
    Cancelled,
    DeadlineExceeded,
}

/// A one-way signal. Clones signal the same invocation; use a fresh token
/// for each independently controlled request. There is no reset operation.
#[derive(Debug, Clone, Default)]
pub struct CancellationToken {
    cancelled: Arc<AtomicBool>,
}

impl CancellationToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }
}

/// Owned, single-use control context. The deadline can be created before
/// queue admission; waiting does not extend it. This is not a timer thread.
#[derive(Debug)]
pub struct InvocationControl {
    cancellation: CancellationToken,
    deadline: Instant,
}

impl InvocationControl {
    pub fn new(cancellation: CancellationToken, deadline: Instant) -> Self {
        Self {
            cancellation,
            deadline,
        }
    }

    /// If both conditions are observed at a checkpoint, cancellation wins.
    pub(crate) fn reason(&self) -> Option<ControlExit> {
        if self.cancellation.is_cancelled() {
            Some(ControlExit::Cancelled)
        } else if Instant::now() >= self.deadline {
            Some(ControlExit::DeadlineExceeded)
        } else {
            None
        }
    }
}
