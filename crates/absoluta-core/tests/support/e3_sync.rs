//! E3 A: two dedicated synchronous worker threads, bounded admission.
//! Test-only; synthetic integers and in-memory fake I/O. No server.

use std::collections::VecDeque;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver, SyncSender},
};
use std::thread;

use super::*;

const WORKERS: usize = 2;
const PRINCIPALS: usize = 4;
const ACTIVE_CAP: usize = 4;
const PENDING_CAP: usize = 4;
const REQUEST_BYTES: usize = std::mem::size_of::<i64>();
const RETAINED_CAP: usize = 512 * 1024;
const POLL: Duration = Duration::from_millis(1);
const DEADLINE: Duration = Duration::from_secs(2);

#[derive(Default)]
struct Gate {
    started: AtomicBool,
    open: AtomicBool,
}

enum FakeWait {
    Short,
    Long,
    Gate(Arc<Gate>),
}

impl FakeWait {
    fn wait(&self, request: &mut Request) -> bool {
        let start = Instant::now();
        if let Self::Gate(gate) = self {
            gate.started.store(true, Ordering::Release);
        }
        loop {
            if !request.checkpoint(Instant::now()) {
                return false;
            }
            let complete = match self {
                Self::Short => start.elapsed() >= Duration::from_millis(5),
                Self::Long => start.elapsed() >= Duration::from_millis(50),
                Self::Gate(gate) => gate.open.load(Ordering::Acquire),
            };
            if complete {
                return request.accept(request.ticket, Instant::now());
            }
            thread::sleep(POLL);
        }
    }
}

struct Job {
    request: Request,
    wait: FakeWait,
}

impl Job {
    fn new(principal: u8, sequence: u64, workload: Workload, input: i64, wait: FakeWait) -> Self {
        let now = Instant::now();
        let mut request = Request::new(ticket(principal, sequence), workload, input, now);
        request.deadline = now + DEADLINE;
        Self { request, wait }
    }

    fn gated(principal: u8, gate: Arc<Gate>) -> Self {
        let mut job = Self::new(principal, 1, Workload::Mixed, 7, FakeWait::Gate(gate));
        // Functional gate tests have a generous independent watchdog. Actual
        // short/long workloads use the calibrated two-second deadline.
        job.request.deadline = Instant::now() + Duration::from_secs(15);
        job
    }
}

fn execute(fixture: &Fixture<'_>, mut job: Job) -> Job {
    let request = &mut job.request;
    request.prepare(fixture, Instant::now());
    request.advance(Instant::now());
    if matches!(request.phase, Phase::Waiting(_)) && !job.wait.wait(request) {
        return job;
    }
    request.resume(fixture, Instant::now());
    // Do not publish from the worker. The coordinator observes final control
    // and returns the one terminal report when the owned Job has come back.
    job
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rejection {
    UnknownPrincipal,
    Duplicate,
    Control(ControlExit),
    Saturated,
}

#[derive(Debug, PartialEq, Eq)]
struct Report {
    ticket: Ticket,
    phase: Phase,
    receipt: Option<Receipt>,
    remaining_steps: usize,
    worker: Option<usize>,
}

impl Report {
    fn new(mut job: Job, worker: Option<usize>) -> Self {
        job.request.publish(Instant::now());
        assert!(matches!(job.request.phase, Phase::Terminal(_)));
        Self {
            ticket: job.request.ticket,
            phase: job.request.phase,
            receipt: job.request.receipt,
            remaining_steps: job.request.remaining_steps,
            worker,
        }
    }
}

struct Running {
    ticket: Ticket,
    token: CancellationToken,
}

struct Completion {
    worker: usize,
    job: Job,
}

// Single trusted coordinator. Active reservation includes ready (not yet
// computing) and assigned workers; waiting in fake I/O retains both the
// reservation and the worker. Pending reservations are independent.
struct Pool {
    senders: [SyncSender<Job>; WORKERS],
    done: Receiver<Completion>,
    running: [Option<Running>; WORKERS],
    ready: VecDeque<Job>,
    pending: VecDeque<Job>,
    active: [bool; PRINCIPALS],
    last_admitted: [Option<u64>; PRINCIPALS],
}

fn principal_index(ticket: Ticket) -> Option<usize> {
    let index = usize::from(ticket.principal).checked_sub(1)?;
    (index < PRINCIPALS).then_some(index)
}

impl Pool {
    fn assert_bounds(&self) {
        let active = self.active.iter().filter(|&&reserved| reserved).count();
        let running = self.running.iter().flatten().count();
        assert_eq!(active, self.ready.len() + running);
        assert!(active <= ACTIVE_CAP);
        assert!(self.pending.len() <= PENDING_CAP);
        assert!((active + self.pending.len()) * REQUEST_BYTES <= RETAINED_CAP);
        for index in 0..PRINCIPALS {
            let ready = self
                .ready
                .iter()
                .filter(|job| principal_index(job.request.ticket) == Some(index))
                .count();
            let occupied = self
                .running
                .iter()
                .flatten()
                .filter(|job| principal_index(job.ticket) == Some(index))
                .count();
            let pending = self
                .pending
                .iter()
                .filter(|job| principal_index(job.request.ticket) == Some(index))
                .count();
            assert_eq!(ready + occupied, usize::from(self.active[index]));
            assert!(pending <= 1);
        }
    }

    fn submit(&mut self, mut job: Job) -> Result<(), Rejection> {
        assert_eq!(job.request.phase, Phase::Ready);
        let ticket = job.request.ticket;
        let index = principal_index(ticket).ok_or(Rejection::UnknownPrincipal)?;
        if self.last_admitted[index].is_some_and(|last| ticket.sequence <= last) {
            return Err(Rejection::Duplicate);
        }
        if !job.request.checkpoint(Instant::now()) {
            let Phase::Terminal(Err(InvokeError::Control(reason))) = job.request.phase else {
                panic!("ready job failed without a control reason");
            };
            return Err(Rejection::Control(reason));
        }
        let active_count = self.active.iter().filter(|&&reserved| reserved).count();
        if (active_count + self.pending.len() + 1) * REQUEST_BYTES > RETAINED_CAP {
            return Err(Rejection::Saturated);
        }
        if !self.active[index] && active_count < ACTIVE_CAP {
            self.active[index] = true;
            self.ready.push_back(job);
        } else {
            if self.pending.len() == PENDING_CAP
                || self
                    .pending
                    .iter()
                    .any(|other| other.request.ticket.principal == ticket.principal)
            {
                return Err(Rejection::Saturated);
            }
            self.pending.push_back(job);
        }
        self.last_admitted[index] = Some(ticket.sequence);
        self.schedule();
        self.assert_bounds();
        Ok(())
    }

    fn schedule(&mut self) {
        for index in 0..WORKERS {
            if self.running[index].is_some() {
                continue;
            }
            let Some(job) = self.ready.pop_front() else {
                break;
            };
            let running = Running {
                ticket: job.request.ticket,
                token: job.request.token.clone(),
            };
            // An idle worker has an empty capacity-one mailbox. A failed
            // send is an invariant/test failure, never a second dispatch.
            assert!(self.senders[index].try_send(job).is_ok());
            self.running[index] = Some(running);
        }
    }

    fn release(&mut self, ticket: Ticket) {
        let index = principal_index(ticket).unwrap();
        assert!(self.active[index]);
        self.active[index] = false;
    }

    fn poll(&mut self) -> Vec<Report> {
        let mut reports = Vec::new();
        while let Ok(completion) = self.done.try_recv() {
            let running = self.running[completion.worker].take().unwrap();
            assert_eq!(running.ticket, completion.job.request.ticket);
            let report = Report::new(completion.job, Some(completion.worker));
            self.release(report.ticket);
            reports.push(report);
        }
        // Observe control even when both worker threads are busy.
        for _ in 0..self.ready.len() {
            let mut job = self.ready.pop_front().unwrap();
            if job.request.checkpoint(Instant::now()) {
                self.ready.push_back(job);
            } else {
                self.release(job.request.ticket);
                reports.push(Report::new(job, None));
            }
        }
        // FIFO among eligible pending tickets; retain the order of all
        // ineligible tickets. No admission or deadline renewal from user data.
        for _ in 0..self.pending.len() {
            let mut job = self.pending.pop_front().unwrap();
            if !job.request.checkpoint(Instant::now()) {
                reports.push(Report::new(job, None));
                continue;
            }
            let index = principal_index(job.request.ticket).unwrap();
            let active_count = self.active.iter().filter(|&&reserved| reserved).count();
            if !self.active[index] && active_count < ACTIVE_CAP {
                self.active[index] = true;
                self.ready.push_back(job);
            } else {
                self.pending.push_back(job);
            }
        }
        self.schedule();
        self.assert_bounds();
        reports
    }

    fn is_empty(&self) -> bool {
        self.ready.is_empty() && self.pending.is_empty() && self.running.iter().all(Option::is_none)
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        // A failed assertion or an early caller exit cannot leave a gated
        // worker alive indefinitely. scope joins both workers after dropping
        // the mailboxes; the completion channel has room for both returns.
        for running in self.running.iter().flatten() {
            running.token.cancel();
        }
    }
}

fn with_pool(fixture: &Fixture<'_>, run: impl FnOnce(&mut Pool)) {
    thread::scope(|scope| {
        let (done_tx, done) = mpsc::sync_channel(WORKERS);
        let senders = std::array::from_fn(|worker| {
            let (sender, inbox) = mpsc::sync_channel(1);
            let done_tx = done_tx.clone();
            scope.spawn(move || {
                while let Ok(job) = inbox.recv() {
                    let job = execute(fixture, job);
                    if done_tx.send(Completion { worker, job }).is_err() {
                        break;
                    }
                }
            });
            sender
        });
        drop(done_tx);
        let mut pool = Pool {
            senders,
            done,
            running: [None, None],
            ready: VecDeque::with_capacity(ACTIVE_CAP),
            pending: VecDeque::with_capacity(PENDING_CAP),
            active: [false; PRINCIPALS],
            last_admitted: [None; PRINCIPALS],
        };
        run(&mut pool);
        assert!(pool.is_empty());
    });
}

fn collect_until(
    pool: &mut Pool,
    reports: &mut Vec<Report>,
    condition: impl Fn(&[Report]) -> bool,
) {
    let start = Instant::now();
    while !condition(reports) {
        reports.extend(pool.poll());
        assert!(start.elapsed() < Duration::from_secs(10), "test watchdog");
        thread::sleep(POLL);
    }
}

fn pure(principal: u8, sequence: u64, input: i64) -> Job {
    Job::new(principal, sequence, Workload::Pure, input, FakeWait::Short)
}

fn report(reports: &[Report], principal: u8, sequence: u64) -> &Report {
    reports
        .iter()
        .find(|item| item.ticket == ticket(principal, sequence))
        .unwrap()
}

#[test]
fn two_waiting_workers_bound_compute_and_neighbors_progress_after_release() {
    let program = checked();
    let fixture = Fixture::new(&program);
    let a = Arc::new(Gate::default());
    let b = Arc::new(Gate::default());
    with_pool(&fixture, |pool| {
        pool.submit(Job::gated(1, a.clone())).unwrap();
        pool.submit(Job::gated(2, b.clone())).unwrap();
        pool.submit(pure(3, 1, 9)).unwrap();
        pool.submit(pure(4, 1, 5)).unwrap();
        for principal in 1..=4 {
            pool.submit(pure(principal, 2, 3)).unwrap();
        }
        assert_eq!(pool.ready.len(), 2);
        assert_eq!(pool.pending.len(), 4);
        assert_eq!(pool.submit(pure(1, 3, 0)), Err(Rejection::Saturated));
        assert_eq!(pool.submit(pure(3, 2, 0)), Err(Rejection::Duplicate));
        assert_eq!(pool.submit(pure(5, 1, 0)), Err(Rejection::UnknownPrincipal));
        let mut reports = Vec::new();
        collect_until(pool, &mut reports, |_| {
            a.started.load(Ordering::Acquire) && b.started.load(Ordering::Acquire)
        });
        assert!(reports.is_empty());
        assert_eq!(pool.running.iter().flatten().count(), 2);
        b.open.store(true, Ordering::Release);
        collect_until(pool, &mut reports, |reports| reports.len() == 6);
        assert_eq!(report(&reports, 3, 1).phase, Phase::Terminal(Ok(21)));
        assert_eq!(report(&reports, 4, 1).phase, Phase::Terminal(Ok(13)));
        assert!(pool.active[0]);
        assert_eq!(pool.pending.len(), 1);
        assert!(!a.open.load(Ordering::Acquire));
        a.open.store(true, Ordering::Release);
        collect_until(pool, &mut reports, |reports| reports.len() == 8);
        assert_eq!(report(&reports, 1, 1).receipt, Some(Receipt::Known));
        assert_eq!(report(&reports, 2, 1).receipt, Some(Receipt::Known));
        assert!(reports.iter().all(|item| item.remaining_steps == 0));
        assert_eq!(pool.submit(pure(1, 1, 0)), Err(Rejection::Duplicate));
        assert!(pool.is_empty());
    });
}

#[test]
fn ready_and_pending_control_release_reservations_without_worker_dispatch() {
    let program = checked();
    let fixture = Fixture::new(&program);
    let a = Arc::new(Gate::default());
    let b = Arc::new(Gate::default());
    with_pool(&fixture, |pool| {
        let first = Job::gated(1, a.clone());
        let cancel_running = first.request.token.clone();
        pool.submit(first).unwrap();
        pool.submit(Job::gated(2, b.clone())).unwrap();
        let ready = pure(3, 1, 9);
        let cancel_ready = ready.request.token.clone();
        pool.submit(ready).unwrap();
        let mut pending = pure(1, 2, 5);
        pending.request.deadline = Instant::now() + Duration::from_millis(500);
        pool.submit(pending).unwrap();
        let mut reports = Vec::new();
        collect_until(pool, &mut reports, |_| {
            a.started.load(Ordering::Acquire) && b.started.load(Ordering::Acquire)
        });
        cancel_ready.cancel();
        collect_until(pool, &mut reports, |reports| reports.len() == 2);
        let cancelled = report(&reports, 3, 1);
        assert_eq!(
            cancelled.phase,
            Phase::Terminal(Err(InvokeError::Control(ControlExit::Cancelled)))
        );
        let expired = report(&reports, 1, 2);
        assert_eq!(
            expired.phase,
            Phase::Terminal(Err(InvokeError::Control(ControlExit::DeadlineExceeded)))
        );
        for item in [cancelled, expired] {
            assert_eq!(item.worker, None);
            assert_eq!(item.receipt, None);
            assert_eq!(item.remaining_steps, STEPS);
        }
        cancel_running.cancel();
        collect_until(pool, &mut reports, |reports| reports.len() == 3);
        let cancelled = report(&reports, 1, 1);
        assert_eq!(
            cancelled.phase,
            Phase::Terminal(Err(InvokeError::Control(ControlExit::Cancelled)))
        );
        assert_eq!(cancelled.receipt, Some(Receipt::Unknown));
        assert_eq!(cancelled.remaining_steps, SUFFIX_STEPS);
        assert!(cancelled.worker.is_some());
        pool.submit(pure(3, 2, 9)).unwrap();
        collect_until(pool, &mut reports, |reports| reports.len() == 4);
        assert_eq!(report(&reports, 3, 2).phase, Phase::Terminal(Ok(21)));
        b.open.store(true, Ordering::Release);
        collect_until(pool, &mut reports, |reports| reports.len() == 5);
        let refused = pure(4, 1, 3);
        refused.request.token.cancel();
        assert_eq!(
            pool.submit(refused),
            Err(Rejection::Control(ControlExit::Cancelled))
        );
        assert!(pool.is_empty());
    });
}

#[test]
fn calibrated_short_and_long_fake_waits_preserve_results_and_budget() {
    let program = checked();
    let fixture = Fixture::new(&program);
    with_pool(&fixture, |pool| {
        pool.submit(Job::new(1, 1, Workload::Mixed, 7, FakeWait::Short))
            .unwrap();
        pool.submit(Job::new(2, 1, Workload::Mixed, 9, FakeWait::Long))
            .unwrap();
        pool.submit(pure(3, 1, 5)).unwrap();
        let mut reports = Vec::new();
        collect_until(pool, &mut reports, |reports| reports.len() == 3);
        assert_eq!(report(&reports, 1, 1).phase, Phase::Terminal(Ok(17)));
        assert_eq!(report(&reports, 2, 1).phase, Phase::Terminal(Ok(21)));
        assert_eq!(report(&reports, 3, 1).phase, Phase::Terminal(Ok(13)));
        assert_eq!(report(&reports, 1, 1).receipt, Some(Receipt::Known));
        assert_eq!(report(&reports, 2, 1).receipt, Some(Receipt::Known));
        assert_eq!(report(&reports, 3, 1).receipt, None);
        assert!(reports.iter().all(|item| item.remaining_steps == 0));
        assert!(pool.is_empty());
    });
}
