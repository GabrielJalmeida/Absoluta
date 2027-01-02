//! Fixed-size, redacted observations of the local HTTP application boundary.
//! A response is counted before transport delivery. Dropping the boundary
//! future is not proof that the worker stopped or a transaction rolled back.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

/// A coherent host-owned snapshot. No paths, headers, identity, bodies or
/// per-request records are retained. All counters saturate rather than wrap.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct HttpMetricsSnapshot {
    pub started: u64,
    pub in_flight: u64,
    pub peak_in_flight: u64,
    pub responses_2xx: u64,
    pub responses_4xx: u64,
    pub responses_503: u64,
    pub responses_504: u64,
    pub responses_other_5xx: u64,
    pub responses_other: u64,
    pub dropped: u64,
    pub completed_duration_ns: u64,
    pub max_completed_duration_ns: u64,
}

/// Read-only handle for exactly one opt-in observed fixture. Clones observe
/// the same instance; starting another fixture creates independent storage.
#[derive(Clone)]
pub struct HttpMetrics {
    inner: Arc<Mutex<HttpMetricsSnapshot>>,
}

impl HttpMetrics {
    pub(super) fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(HttpMetricsSnapshot::default())),
        }
    }

    fn lock(&self) -> MutexGuard<'_, HttpMetricsSnapshot> {
        self.inner.lock().unwrap_or_else(|error| error.into_inner())
    }

    /// A brief, synchronous snapshot; not a network endpoint.
    pub fn snapshot(&self) -> HttpMetricsSnapshot {
        *self.lock()
    }

    pub(super) fn begin(&self) -> Observation<'_> {
        let start = Instant::now();
        let mut snapshot = self.lock();
        snapshot.started = snapshot.started.saturating_add(1);
        snapshot.in_flight = snapshot.in_flight.saturating_add(1);
        snapshot.peak_in_flight = snapshot.peak_in_flight.max(snapshot.in_flight);
        Observation {
            metrics: self,
            start,
            status: None,
        }
    }
}

pub(super) struct Observation<'a> {
    metrics: &'a HttpMetrics,
    start: Instant,
    status: Option<u16>,
}

impl Observation<'_> {
    pub(super) fn complete(mut self, status: u16) {
        self.status = Some(status);
    }
}

impl Drop for Observation<'_> {
    fn drop(&mut self) {
        let mut snapshot = self.metrics.lock();
        snapshot.in_flight = snapshot.in_flight.saturating_sub(1);
        let Some(status) = self.status else {
            snapshot.dropped = snapshot.dropped.saturating_add(1);
            return;
        };
        let elapsed = u64::try_from(self.start.elapsed().as_nanos()).unwrap_or(u64::MAX);
        let counter = match status {
            200..=299 => &mut snapshot.responses_2xx,
            400..=499 => &mut snapshot.responses_4xx,
            503 => &mut snapshot.responses_503,
            504 => &mut snapshot.responses_504,
            500..=599 => &mut snapshot.responses_other_5xx,
            _ => &mut snapshot.responses_other,
        };
        *counter = counter.saturating_add(1);
        snapshot.completed_duration_ns = snapshot.completed_duration_ns.saturating_add(elapsed);
        snapshot.max_completed_duration_ns = snapshot.max_completed_duration_ns.max(elapsed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn observation_records_exactly_one_terminal_outcome_and_returns_gauge() {
        let metrics = HttpMetrics::new();
        let first = metrics.begin();
        let second = metrics.begin();
        assert_eq!(metrics.snapshot().in_flight, 2);
        first.complete(200);
        drop(second);
        for status in [400, 404, 503, 504, 500, 302] {
            metrics.begin().complete(status);
        }
        let s = metrics.snapshot();
        assert_eq!(s.started, 8);
        assert_eq!(s.in_flight, 0);
        assert_eq!(s.peak_in_flight, 2);
        assert_eq!(s.responses_2xx, 1);
        assert_eq!(s.responses_4xx, 2);
        assert_eq!(s.responses_503, 1);
        assert_eq!(s.responses_504, 1);
        assert_eq!(s.responses_other_5xx, 1);
        assert_eq!(s.responses_other, 1);
        assert_eq!(s.dropped, 1);
        assert!(s.completed_duration_ns >= s.max_completed_duration_ns);
    }

    #[test]
    fn counters_saturate_and_independent_instances_do_not_share_state() {
        let first = HttpMetrics::new();
        let second = HttpMetrics::new();
        {
            let mut s = first.lock();
            s.started = u64::MAX;
            s.responses_2xx = u64::MAX;
            s.completed_duration_ns = u64::MAX;
            s.dropped = u64::MAX;
        }
        first.begin().complete(200);
        drop(first.begin());
        let s = first.snapshot();
        assert_eq!(s.started, u64::MAX);
        assert_eq!(s.responses_2xx, u64::MAX);
        assert_eq!(s.completed_duration_ns, u64::MAX);
        assert_eq!(s.dropped, u64::MAX);
        assert_eq!(s.in_flight, 0);
        assert_eq!(second.snapshot(), HttpMetricsSnapshot::default());
    }
}
