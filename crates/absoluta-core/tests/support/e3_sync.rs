//! E3 A/B/C: common bounded admission and checked fixture.
//! Test-only; synthetic integers or checked catalog operations, fake I/O. No server.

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Model {
    A,
    B,
    C,
}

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
    created: Instant,
    worker_ns: u128,
    io_ns: u128,
}

impl Job {
    fn new(principal: u8, sequence: u64, workload: Workload, input: i64, wait: FakeWait) -> Self {
        let now = Instant::now();
        let mut request = Request::new(ticket(principal, sequence), workload, input, now);
        request.deadline = now + DEADLINE;
        Self {
            request,
            wait,
            created: now,
            worker_ns: 0,
            io_ns: 0,
        }
    }

    fn gated(principal: u8, gate: Arc<Gate>) -> Self {
        let mut job = Self::new(principal, 1, Workload::Mixed, 7, FakeWait::Gate(gate));
        // Functional gate tests have a generous independent watchdog. Actual
        // short/long workloads use the calibrated two-second deadline.
        job.request.deadline = Instant::now() + Duration::from_secs(15);
        job
    }
}

fn run_wait(mut job: Job) -> Job {
    let start = Instant::now();
    job.wait.wait(&mut job.request);
    job.io_ns += start.elapsed().as_nanos();
    job
}

enum ReturnTo {
    Blocked(SyncSender<Job>),
    Coordinator(usize),
}

struct IoTask {
    job: Job,
    return_to: ReturnTo,
}

fn execute(
    fixture: &Fixture<'_>,
    mut job: Job,
    model: Model,
    bridge: Option<&SyncSender<IoTask>>,
) -> Job {
    let start = Instant::now();
    if job.request.phase == Phase::Ready {
        job.request.prepare(fixture, Instant::now());
        if model == Model::C
            && job.request.workload == Workload::Mixed
            && matches!(job.request.phase, Phase::Prepared(_))
        {
            job.worker_ns += start.elapsed().as_nanos();
            return job;
        }
        job.request.advance(Instant::now());
    }
    if matches!(job.request.phase, Phase::Waiting(_)) {
        if model == Model::B {
            let (reply, inbox) = mpsc::sync_channel(1);
            let task = IoTask {
                job,
                return_to: ReturnTo::Blocked(reply),
            };
            assert!(bridge.unwrap().try_send(task).is_ok());
            job = inbox.recv().unwrap();
        } else {
            job = run_wait(job);
        }
    }
    job.request.resume(fixture, Instant::now());
    job.worker_ns += start.elapsed().as_nanos();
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
    latency_ns: u128,
    worker_ns: u128,
    io_ns: u128,
    domain: Option<e3_domain::Accounting>,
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
            latency_ns: job.created.elapsed().as_nanos(),
            worker_ns: job.worker_ns,
            io_ns: job.io_ns,
            domain: job
                .request
                .domain
                .as_ref()
                .map(e3_domain::State::accounting),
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
// computing), assigned workers, and C's I/O-ready/running slots. A/B keep
// the compute worker during waiting; C keeps only the invocation reservation.
struct Pool {
    senders: [SyncSender<Job>; WORKERS],
    done: Receiver<Completion>,
    running: [Option<Running>; WORKERS],
    ready: VecDeque<Job>,
    pending: VecDeque<Job>,
    active: [bool; PRINCIPALS],
    last_admitted: [Option<u64>; PRINCIPALS],
    model: Model,
    domain_mode: bool,
    io_senders: Option<[SyncSender<IoTask>; WORKERS]>,
    io_done: Receiver<Completion>,
    io_running: [Option<Running>; WORKERS],
    io_ready: VecDeque<Job>,
}

fn principal_index(ticket: Ticket) -> Option<usize> {
    let index = usize::from(ticket.principal).checked_sub(1)?;
    (index < PRINCIPALS).then_some(index)
}

impl Pool {
    fn reserved_bytes(&self) -> usize {
        if self.domain_mode {
            e3_domain::RESERVED_BYTES
        } else {
            REQUEST_BYTES
        }
    }

    fn assert_bounds(&self) {
        let active = self.active.iter().filter(|&&reserved| reserved).count();
        let running = self.running.iter().flatten().count();
        let io_running = self.io_running.iter().flatten().count();
        assert_eq!(
            active,
            self.ready.len() + running + self.io_ready.len() + io_running
        );
        assert!(active <= ACTIVE_CAP);
        assert!(self.pending.len() <= PENDING_CAP);
        assert!((active + self.pending.len()) * self.reserved_bytes() <= RETAINED_CAP);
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
            let io_ready = self
                .io_ready
                .iter()
                .filter(|job| principal_index(job.request.ticket) == Some(index))
                .count();
            let io_occupied = self
                .io_running
                .iter()
                .flatten()
                .filter(|job| principal_index(job.ticket) == Some(index))
                .count();
            assert_eq!(
                ready + occupied + io_ready + io_occupied,
                usize::from(self.active[index])
            );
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
        if (active_count + self.pending.len() + 1) * self.reserved_bytes() > RETAINED_CAP {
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

    fn schedule_io(&mut self, reports: &mut Vec<Report>) {
        if self.model != Model::C {
            return;
        }
        for index in 0..WORKERS {
            if self.io_running[index].is_some() {
                continue;
            }
            while let Some(mut job) = self.io_ready.pop_front() {
                if !job.request.advance(Instant::now()) {
                    self.release(job.request.ticket);
                    reports.push(Report::new(job, None));
                    continue;
                }
                assert!(matches!(job.request.phase, Phase::Waiting(_)));
                let running = Running {
                    ticket: job.request.ticket,
                    token: job.request.token.clone(),
                };
                let task = IoTask {
                    job,
                    return_to: ReturnTo::Coordinator(index),
                };
                assert!(
                    self.io_senders.as_ref().unwrap()[index]
                        .try_send(task)
                        .is_ok()
                );
                self.io_running[index] = Some(running);
                break;
            }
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
            if self.model == Model::C && matches!(completion.job.request.phase, Phase::Prepared(_))
            {
                self.io_ready.push_back(completion.job);
            } else {
                let report = Report::new(completion.job, Some(completion.worker));
                self.release(report.ticket);
                reports.push(report);
            }
        }
        while let Ok(completion) = self.io_done.try_recv() {
            let running = self.io_running[completion.worker].take().unwrap();
            assert_eq!(running.ticket, completion.job.request.ticket);
            if matches!(completion.job.request.phase, Phase::Resumable(_)) {
                self.ready.push_back(completion.job);
            } else {
                let report = Report::new(completion.job, None);
                self.release(report.ticket);
                reports.push(report);
            }
        }
        for _ in 0..self.io_ready.len() {
            let mut job = self.io_ready.pop_front().unwrap();
            if job.request.checkpoint(Instant::now()) {
                self.io_ready.push_back(job);
            } else {
                self.release(job.request.ticket);
                reports.push(Report::new(job, None));
            }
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
        self.schedule_io(&mut reports);
        self.schedule();
        self.assert_bounds();
        reports
    }

    fn is_empty(&self) -> bool {
        self.ready.is_empty()
            && self.pending.is_empty()
            && self.io_ready.is_empty()
            && self.running.iter().all(Option::is_none)
            && self.io_running.iter().all(Option::is_none)
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        // A failed assertion or an early caller exit cannot leave a gated
        // worker alive indefinitely. scope joins both workers after dropping
        // the mailboxes; the completion channel has room for both returns.
        for running in self.running.iter().chain(&self.io_running).flatten() {
            running.token.cancel();
        }
    }
}

fn with_pool(fixture: &Fixture<'_>, run: impl FnOnce(&mut Pool)) {
    with_model(fixture, Model::A, run);
}

fn with_model(fixture: &Fixture<'_>, model: Model, run: impl FnOnce(&mut Pool)) {
    thread::scope(|scope| {
        let (io_done_tx, io_done) = mpsc::sync_channel(WORKERS);
        let io_senders: Option<[SyncSender<IoTask>; WORKERS]> = if model == Model::A {
            None
        } else {
            Some(std::array::from_fn(|_| {
                let (sender, inbox) = mpsc::sync_channel::<IoTask>(1);
                let io_done_tx = io_done_tx.clone();
                scope.spawn(move || {
                    while let Ok(task) = inbox.recv() {
                        let job = run_wait(task.job);
                        let sent = match task.return_to {
                            ReturnTo::Blocked(reply) => reply.send(job).is_ok(),
                            ReturnTo::Coordinator(worker) => {
                                io_done_tx.send(Completion { worker, job }).is_ok()
                            }
                        };
                        if !sent {
                            break;
                        }
                    }
                });
                sender
            }))
        };
        drop(io_done_tx);
        let (done_tx, done) = mpsc::sync_channel(WORKERS);
        let senders = std::array::from_fn(|worker| {
            let (sender, inbox) = mpsc::sync_channel(1);
            let done_tx = done_tx.clone();
            let bridge = io_senders.as_ref().map(|senders| senders[worker].clone());
            scope.spawn(move || {
                while let Ok(job) = inbox.recv() {
                    let job = execute(fixture, job, model, bridge.as_ref());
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
            model,
            domain_mode: fixture.domain.is_some(),
            io_senders,
            io_done,
            io_ready: VecDeque::with_capacity(ACTIVE_CAP),
            io_running: [None, None],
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

#[test]
fn bridge_b_holds_workers_and_preserves_control_with_fake_io() {
    let program = checked();
    let fixture = Fixture::new(&program);
    let a = Arc::new(Gate::default());
    let b = Arc::new(Gate::default());
    with_model(&fixture, Model::B, |pool| {
        let first = Job::gated(1, a.clone());
        let token = first.request.token.clone();
        pool.submit(first).unwrap();
        pool.submit(Job::gated(2, b.clone())).unwrap();
        pool.submit(pure(3, 1, 9)).unwrap();
        pool.submit(pure(4, 1, 5)).unwrap();
        let mut reports = Vec::new();
        collect_until(pool, &mut reports, |_| {
            a.started.load(Ordering::Acquire) && b.started.load(Ordering::Acquire)
        });
        assert!(reports.is_empty());
        assert_eq!(pool.running.iter().flatten().count(), WORKERS);
        assert_eq!(pool.ready.len(), 2);
        token.cancel();
        collect_until(pool, &mut reports, |reports| reports.len() == 3);
        assert_eq!(report(&reports, 1, 1).receipt, Some(Receipt::Unknown));
        assert_eq!(
            report(&reports, 1, 1).phase,
            Phase::Terminal(Err(InvokeError::Control(ControlExit::Cancelled)))
        );
        assert_eq!(report(&reports, 3, 1).phase, Phase::Terminal(Ok(21)));
        assert_eq!(report(&reports, 4, 1).phase, Phase::Terminal(Ok(13)));
        b.open.store(true, Ordering::Release);
        collect_until(pool, &mut reports, |reports| reports.len() == 4);
        assert_eq!(report(&reports, 2, 1).phase, Phase::Terminal(Ok(17)));
    });
}

#[test]
fn resumable_c_releases_compute_and_bounds_io_with_zero_retry() {
    let program = checked();
    let fixture = Fixture::new(&program);
    let a = Arc::new(Gate::default());
    let b = Arc::new(Gate::default());
    let c = Arc::new(Gate::default());
    with_model(&fixture, Model::C, |pool| {
        let first = Job::gated(1, a.clone());
        let cancel_a = first.request.token.clone();
        pool.submit(first).unwrap();
        pool.submit(Job::gated(2, b.clone())).unwrap();
        let mut reports = Vec::new();
        collect_until(pool, &mut reports, |_| {
            a.started.load(Ordering::Acquire) && b.started.load(Ordering::Acquire)
        });
        assert!(reports.is_empty());
        let third = Job::gated(3, c.clone());
        let cancel_c = third.request.token.clone();
        pool.submit(third).unwrap();
        let start = Instant::now();
        while pool.io_ready.is_empty() {
            assert!(pool.poll().is_empty());
            assert!(start.elapsed() < Duration::from_secs(10));
            thread::sleep(POLL);
        }
        pool.submit(pure(4, 1, 5)).unwrap();
        pool.submit(pure(1, 2, 9)).unwrap();
        collect_until(pool, &mut reports, |reports| reports.len() == 1);
        assert_eq!(report(&reports, 4, 1).phase, Phase::Terminal(Ok(13)));
        assert!(a.started.load(Ordering::Acquire));
        assert!(b.started.load(Ordering::Acquire));
        assert!(!c.started.load(Ordering::Acquire));
        assert_eq!(pool.io_running.iter().flatten().count(), WORKERS);
        assert_eq!(pool.io_ready.len(), 1);
        assert_eq!(pool.pending.len(), 1);
        cancel_c.cancel();
        collect_until(pool, &mut reports, |reports| reports.len() == 2);
        let cancelled = report(&reports, 3, 1);
        assert_eq!(
            cancelled.phase,
            Phase::Terminal(Err(InvokeError::Control(ControlExit::Cancelled)))
        );
        assert_eq!(cancelled.receipt, None);
        assert_eq!(cancelled.remaining_steps, SUFFIX_STEPS);
        cancel_a.cancel();
        collect_until(pool, &mut reports, |reports| reports.len() == 4);
        assert_eq!(report(&reports, 1, 1).receipt, Some(Receipt::Unknown));
        assert_eq!(report(&reports, 1, 2).phase, Phase::Terminal(Ok(21)));
        b.open.store(true, Ordering::Release);
        collect_until(pool, &mut reports, |reports| reports.len() == 5);
        assert_eq!(report(&reports, 2, 1).phase, Phase::Terminal(Ok(17)));
        assert_eq!(report(&reports, 2, 1).remaining_steps, 0);
        assert_eq!(report(&reports, 2, 1).receipt, Some(Receipt::Known));
        assert!(!c.started.load(Ordering::Acquire));
        assert!(pool.is_empty());
    });
}

fn workload_for(mixed: bool, principal: u8, sequence: u64) -> (Workload, FakeWait) {
    if mixed {
        match (u64::from(principal) + sequence) % 4 {
            0 => return (Workload::Mixed, FakeWait::Short),
            1 => return (Workload::Mixed, FakeWait::Long),
            _ => {}
        }
    }
    (Workload::Pure, FakeWait::Short)
}

fn synthetic_job(mixed: bool, principal: u8, sequence: u64) -> Job {
    let (workload, wait) = workload_for(mixed, principal, sequence);
    let input = i64::try_from(sequence).unwrap() + i64::from(principal);
    Job::new(principal, sequence, workload, input, wait)
}

// Closed-loop depth two per principal; exactly the same per-principal trace
// in every model. Backpressure changes arrival timing, not the workloads.
fn batch(pool: &mut Pool, mixed: bool, first: u64, per_principal: u64) -> Vec<Report> {
    let end = first + per_principal;
    let mut next = [first; PRINCIPALS];
    for principal in 1..=PRINCIPALS as u8 {
        let index = usize::from(principal - 1);
        for _ in 0..2 {
            pool.submit(synthetic_job(mixed, principal, next[index]))
                .unwrap();
            next[index] += 1;
        }
    }
    let expected = usize::try_from(per_principal).unwrap() * PRINCIPALS;
    let mut reports = Vec::with_capacity(expected);
    let watchdog = Instant::now();
    while reports.len() < expected {
        let completed = pool.poll();
        if completed.is_empty() {
            thread::sleep(POLL);
        }
        for result in completed {
            let principal = result.ticket.principal;
            let sequence = result.ticket.sequence;
            let input = i64::try_from(sequence).unwrap() + i64::from(principal);
            let (workload, _) = workload_for(mixed, principal, sequence);
            if pool.domain_mode {
                assert_eq!(result.phase, Phase::Terminal(Ok(input)));
                let accounting = result.domain.expect("domain accounting");
                assert_eq!(accounting.invocations, 2);
                assert!(accounting.steps > 0);
                assert!(accounting.text_bytes > 0);
                assert!(accounting.list_items > 0);
            } else {
                assert_eq!(result.phase, Phase::Terminal(Ok(input * 2 + OFFSET)));
                assert_eq!(result.remaining_steps, 0);
                assert_eq!(result.domain, None);
            }
            let receipt = if workload == Workload::Mixed {
                Some(Receipt::Known)
            } else {
                None
            };
            assert_eq!(result.receipt, receipt);
            let index = usize::from(principal - 1);
            if next[index] < end {
                pool.submit(synthetic_job(mixed, principal, next[index]))
                    .unwrap();
                next[index] += 1;
            }
            reports.push(result);
        }
        assert!(
            watchdog.elapsed() < Duration::from_secs(30),
            "batch watchdog"
        );
    }
    assert!(pool.is_empty());
    reports.sort_by_key(|result| (result.ticket.principal, result.ticket.sequence));
    for (index, result) in reports.iter().enumerate() {
        let per = usize::try_from(per_principal).unwrap();
        assert_eq!(usize::from(result.ticket.principal), index / per + 1);
        assert_eq!(result.ticket.sequence, first + (index % per) as u64);
    }
    reports
}

#[test]
fn all_variants_return_identical_closed_loop_mixed_results() {
    let program = checked();
    let fixture = Fixture::new(&program);
    for model in [Model::A, Model::B, Model::C] {
        with_model(&fixture, model, |pool| {
            let reports = batch(pool, true, 1, 4);
            assert_eq!(reports.len(), 16);
        });
    }
}

fn benchmark_selection() -> (Model, bool) {
    let model = match std::env::var("ABS_E3_MODEL").unwrap().as_str() {
        "A" => Model::A,
        "B" => Model::B,
        "C" => Model::C,
        _ => panic!("unsupported model"),
    };
    let mixed = match std::env::var("ABS_E3_WORKLOAD").unwrap().as_str() {
        "pure" => false,
        "mixed" => true,
        _ => panic!("unsupported workload"),
    };
    (model, mixed)
}

fn run_benchmark(fixture: &Fixture<'_>, model: Model, mixed: bool) {
    with_model(fixture, model, |pool| {
        assert_eq!(batch(pool, mixed, 1, 6).len(), 24);
        let start = Instant::now();
        let reports = batch(pool, mixed, 7, 50);
        let wall = start.elapsed().as_nanos();
        for item in reports {
            println!(
                "E3|{}|{}|{}|{}|{}",
                item.ticket.principal,
                item.ticket.sequence,
                item.latency_ns,
                item.worker_ns,
                item.io_ns
            );
            if let Some(accounting) = item.domain {
                println!(
                    "E3D|{}|{}|{}|{}|{}",
                    item.ticket.principal,
                    item.ticket.sequence,
                    accounting.steps,
                    accounting.text_bytes,
                    accounting.list_items
                );
            }
        }
        println!("E3WALL|{wall}");
        for sequence in 57..61 {
            let gate = Arc::new(Gate::default());
            let mut job = Job::gated(1, gate.clone());
            job.request.ticket.sequence = sequence;
            let token = job.request.token.clone();
            pool.submit(job).unwrap();
            let mut reports = Vec::new();
            collect_until(pool, &mut reports, |_| gate.started.load(Ordering::Acquire));
            assert!(reports.is_empty());
            let start = Instant::now();
            token.cancel();
            collect_until(pool, &mut reports, |reports| reports.len() == 1);
            let elapsed = start.elapsed().as_nanos();
            let result = &reports[0];
            assert_eq!(
                result.phase,
                Phase::Terminal(Err(InvokeError::Control(ControlExit::Cancelled)))
            );
            assert_eq!(result.receipt, Some(Receipt::Unknown));
            if fixture.domain.is_some() {
                assert_eq!(result.domain.unwrap().invocations, 1);
            } else {
                assert_eq!(result.remaining_steps, SUFFIX_STEPS);
            }
            println!("E3CANCEL|{elapsed}");
        }
    });
}

#[test]
#[ignore = "E3 calibrated comparison process, called by the benchmark runner"]
fn benchmark_process() {
    let (model, mixed) = benchmark_selection();
    let program = checked();
    let fixture = Fixture::new(&program);
    run_benchmark(&fixture, model, mixed);
}

#[test]
#[ignore = "F6g checked-domain comparison process, called by the benchmark runner"]
fn benchmark_domain_process() {
    let (model, mixed) = benchmark_selection();
    let program = checked();
    let domain = e3_domain::DomainFixture::new();
    let fixture = Fixture::with_domain(&program, &domain);
    run_benchmark(&fixture, model, mixed);
}

#[test]
fn f6g_domain_models_return_identical_checked_catalog_and_usage() {
    let program = checked();
    let domain = e3_domain::DomainFixture::new();
    let fixture = Fixture::with_domain(&program, &domain);
    let mut reference = None;
    for model in [Model::A, Model::B, Model::C] {
        with_model(&fixture, model, |pool| {
            assert_eq!(pool.reserved_bytes(), 64 * 1024);
            let mut comparable = Vec::new();
            for (mixed, first) in [(false, 1), (true, 5)] {
                let reports = batch(pool, mixed, first, 4);
                assert_eq!(reports.len(), 16);
                comparable.extend(
                    reports
                        .into_iter()
                        .map(|r| (r.ticket, r.phase, r.receipt, r.domain)),
                );
            }
            if let Some(reference) = &reference {
                assert_eq!(&comparable, reference);
            } else {
                reference = Some(comparable);
            }
        });
    }
}

#[test]
fn f6g_domain_cancel_after_prepare_never_resumes_or_publishes() {
    let program = checked();
    let domain = e3_domain::DomainFixture::new();
    let fixture = Fixture::with_domain(&program, &domain);
    for model in [Model::A, Model::B, Model::C] {
        let gate = Arc::new(Gate::default());
        with_model(&fixture, model, |pool| {
            let job = Job::gated(1, gate.clone());
            let token = job.request.token.clone();
            pool.submit(job).unwrap();
            let mut reports = Vec::new();
            collect_until(pool, &mut reports, |_| gate.started.load(Ordering::Acquire));
            assert!(reports.is_empty());
            token.cancel();
            collect_until(pool, &mut reports, |reports| reports.len() == 1);
            let cancelled = &reports[0];
            assert_eq!(
                cancelled.phase,
                Phase::Terminal(Err(InvokeError::Control(ControlExit::Cancelled)))
            );
            assert_eq!(cancelled.receipt, Some(Receipt::Unknown));
            let accounting = cancelled.domain.unwrap();
            assert_eq!(accounting.invocations, 1);
            assert!(accounting.steps > 0);
            pool.submit(pure(1, 2, 9)).unwrap();
            collect_until(pool, &mut reports, |reports| reports.len() == 2);
            assert_eq!(reports[1].phase, Phase::Terminal(Ok(9)));
            assert_eq!(reports[1].domain.unwrap().invocations, 2);
            assert!(pool.is_empty());
        });
    }
}

#[test]
fn f6g_domain_abort_at_final_checkpoint_discards_candidate() {
    let program = checked();
    let domain = e3_domain::DomainFixture::new();
    let fixture = Fixture::with_domain(&program, &domain);
    let now = Instant::now();
    let mut job = request(Workload::Pure, now);
    assert!(job.prepare(&fixture, now));
    assert!(job.domain.as_ref().unwrap().has_continuation());
    assert!(job.advance(now));
    assert!(job.resume(&fixture, now));
    assert!(!job.domain.as_ref().unwrap().has_continuation());
    assert_eq!(job.domain.as_ref().unwrap().accounting().invocations, 2);
    job.token.cancel();
    assert_eq!(job.publish(Instant::now()), None);
    assert_eq!(
        job.phase,
        Phase::Terminal(Err(InvokeError::Control(ControlExit::Cancelled)))
    );
}
