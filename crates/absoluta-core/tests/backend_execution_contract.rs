//! E3 shared functional fixture, not an executor or benchmark.
//! The operator fixes the two pure roots, ticket and fake result.
//! No language suspension, external I/O, source selection or authority.

use std::time::{Duration, Instant};

use absoluta_core::backend_contract::{ScalarReturn, ScalarValue};
use absoluta_core::backend_control::{CancellationToken, ControlExit, InvocationControl};
use absoluta_core::backend_invoke::{InvokeError, PureBundle};
use absoluta_core::{
    CheckedProgram, DiagnosticCode, FileId, RuntimeLimits, SourceFile, check_program,
    lower_program, parse_program, resolve_program,
};

const SOURCE: &str = "fn prefix(int n) -> int:\n    n * 2\nfn suffix(int n, int offset) -> int:\n    n + offset\nshow 99";
// Each parameter charges one frame slot and one scalar argument step.
const PREFIX_STEPS: usize = 7;
const SUFFIX_STEPS: usize = 9;
const STEPS: usize = PREFIX_STEPS + SUFFIX_STEPS;
const OFFSET: i64 = 3;

fn checked() -> CheckedProgram {
    let source = SourceFile::from_bytes(
        FileId::new(1),
        "synthetic.abs".into(),
        SOURCE.as_bytes().to_vec(),
    )
    .unwrap();
    check_program(resolve_program(lower_program(parse_program(&source).unwrap())).unwrap()).unwrap()
}

struct Fixture<'a> {
    program: &'a CheckedProgram,
    bundle: PureBundle<'a>,
    domain: Option<&'a e3_domain::DomainFixture>,
}

impl<'a> Fixture<'a> {
    fn new(program: &'a CheckedProgram) -> Self {
        let roots = program.functions();
        assert_eq!(roots.len(), 2);
        Self {
            program,
            bundle: PureBundle::new(program, &[&roots[0], &roots[1]]).unwrap(),
            domain: None,
        }
    }

    fn with_domain(program: &'a CheckedProgram, domain: &'a e3_domain::DomainFixture) -> Self {
        Self {
            domain: Some(domain),
            ..Self::new(program)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Ticket {
    principal: u8,
    sequence: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Workload {
    Pure,
    Mixed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Receipt {
    Pending,
    Known,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Ready,
    Prepared(i64),
    Waiting(i64),
    Resumable(i64),
    Computed(i64),
    Terminal(Result<i64, InvokeError>),
}

// One owned continuation; neither Clone nor Copy. No interpreter state or
// evaluator borrow crosses the fake boundary. The scalar fixture carries
// an integer; the opt-in domain fixture carries bounded owned JSON.
struct Request {
    ticket: Ticket,
    workload: Workload,
    input: i64,
    token: CancellationToken,
    deadline: Instant,
    remaining_steps: usize,
    phase: Phase,
    receipt: Option<Receipt>,
    domain: Option<e3_domain::State>,
}

impl Request {
    fn new(ticket: Ticket, workload: Workload, input: i64, now: Instant) -> Self {
        Self {
            ticket,
            workload,
            input,
            token: CancellationToken::new(),
            deadline: now + Duration::from_secs(60),
            remaining_steps: STEPS,
            phase: Phase::Ready,
            receipt: None,
            domain: None,
        }
    }

    fn fail(&mut self, error: InvokeError) {
        if self.receipt == Some(Receipt::Pending) {
            self.receipt = Some(Receipt::Unknown);
        }
        if let Some(state) = &mut self.domain {
            state.clear();
        }
        self.phase = Phase::Terminal(Err(error));
    }

    // Explicit observation time makes the boundary deadline tests deterministic.
    // A real executor must supply monotonic time, not a client timestamp.
    fn checkpoint(&mut self, now: Instant) -> bool {
        if matches!(self.phase, Phase::Terminal(_)) {
            return false;
        }
        let reason = if self.token.is_cancelled() {
            Some(ControlExit::Cancelled)
        } else if now >= self.deadline {
            Some(ControlExit::DeadlineExceeded)
        } else {
            None
        };
        if let Some(reason) = reason {
            self.fail(InvokeError::Control(reason));
            false
        } else {
            true
        }
    }

    fn evaluate(
        &mut self,
        fixture: &Fixture<'_>,
        root: usize,
        arguments: Vec<ScalarValue>,
    ) -> Result<i64, InvokeError> {
        let entry = fixture
            .bundle
            .entrypoint(&fixture.program.functions()[root])
            .unwrap();
        // Only step charges are nonzero for these exact integer roots.
        // Keep every other cumulative allowance zero across both segments.
        let limits = RuntimeLimits {
            max_steps: self.remaining_steps,
            max_text_bytes: 0,
            max_total_text_bytes: 0,
            max_output_bytes: 0,
            max_input_bytes: 0,
            max_total_input_bytes: 0,
            max_list_items: 0,
            max_total_list_items: 0,
            max_call_depth: 1,
        };
        let report = fixture.bundle.invoke_controlled_report(
            &entry,
            arguments,
            limits,
            InvocationControl::new(self.token.clone(), self.deadline),
        );
        if let Some(usage) = report.usage {
            assert_eq!(usage.steps.limit, self.remaining_steps);
            self.remaining_steps -= usage.steps.charged;
            assert_eq!(usage.text_bytes.charged, 0);
            assert_eq!(usage.list_items.charged, 0);
            assert_eq!(usage.console_input_bytes.charged, 0);
            assert_eq!(usage.console_output_bytes.charged, 0);
        }
        report.outcome.map(|value| match value {
            ScalarReturn::Scalar(ScalarValue::Int(n)) => n,
            _ => panic!("unexpected fixed fixture result"),
        })
    }

    fn prepare(&mut self, fixture: &Fixture<'_>, now: Instant) -> bool {
        if self.phase != Phase::Ready || !self.checkpoint(now) {
            return false;
        }
        if let Some(domain) = fixture.domain {
            let state = self.domain.get_or_insert_with(e3_domain::State::new);
            match domain.prepare(self.input, state, &self.token, self.deadline) {
                Ok(()) => self.phase = Phase::Prepared(self.input),
                Err(()) => assert!(!self.checkpoint(Instant::now()), "domain prepare failed"),
            }
            return true;
        }
        match self.evaluate(fixture, 0, vec![ScalarValue::Int(self.input)]) {
            Ok(n) => self.phase = Phase::Prepared(n),
            Err(error) => self.fail(error),
        }
        true
    }

    fn advance(&mut self, now: Instant) -> bool {
        let Phase::Prepared(n) = self.phase else {
            return false;
        };
        if !self.checkpoint(now) {
            return false;
        }
        match self.workload {
            Workload::Pure => self.phase = Phase::Resumable(n),
            Workload::Mixed => {
                self.phase = Phase::Waiting(n);
                self.receipt = Some(Receipt::Pending);
            }
        }
        true
    }

    // The reply is only a synthetic completion notification; OFFSET is fixed
    // by the operator. Another request's ticket cannot release this continuation.
    fn accept(&mut self, ticket: Ticket, now: Instant) -> bool {
        let Phase::Waiting(n) = self.phase else {
            return false;
        };
        if !self.checkpoint(now) || ticket != self.ticket {
            return false;
        }
        self.receipt = Some(Receipt::Known);
        self.phase = Phase::Resumable(n);
        true
    }

    fn resume(&mut self, fixture: &Fixture<'_>, now: Instant) -> bool {
        let Phase::Resumable(n) = self.phase else {
            return false;
        };
        if !self.checkpoint(now) {
            return false;
        }
        if let Some(domain) = fixture.domain {
            let state = self.domain.as_mut().expect("prepared domain state");
            match domain.resume(n, state, &self.token, self.deadline) {
                Ok(value) => self.phase = Phase::Computed(value),
                Err(()) => assert!(!self.checkpoint(Instant::now()), "domain resume failed"),
            }
            return true;
        }
        let arguments = vec![ScalarValue::Int(n), ScalarValue::Int(OFFSET)];
        match self.evaluate(fixture, 1, arguments) {
            Ok(result) => self.phase = Phase::Computed(result),
            Err(error) => self.fail(error),
        }
        true
    }

    // Computation is not publication. A last control observation is mandatory.
    fn publish(&mut self, now: Instant) -> Option<i64> {
        let Phase::Computed(result) = self.phase else {
            return None;
        };
        if !self.checkpoint(now) {
            return None;
        }
        self.phase = Phase::Terminal(Ok(result));
        Some(result)
    }
}

fn ticket(principal: u8, sequence: u64) -> Ticket {
    Ticket {
        principal,
        sequence,
    }
}

fn request(workload: Workload, now: Instant) -> Request {
    Request::new(ticket(1, 1), workload, 7, now)
}

#[test]
fn pure_and_mixed_use_the_same_checked_roots_and_step_budget() {
    let program = checked();
    let fixture = Fixture::new(&program);
    let now = Instant::now();
    for workload in [Workload::Pure, Workload::Mixed] {
        let mut job = request(workload, now);
        assert!(job.prepare(&fixture, now));
        assert_eq!(job.phase, Phase::Prepared(14));
        assert_eq!(job.remaining_steps, SUFFIX_STEPS);
        assert!(!job.prepare(&fixture, now));
        assert!(job.advance(now));
        if workload == Workload::Mixed {
            assert!(job.accept(job.ticket, now));
            assert_eq!(job.receipt, Some(Receipt::Known));
        } else {
            assert_eq!(job.receipt, None);
        }
        assert!(job.resume(&fixture, now));
        assert_eq!(job.remaining_steps, 0);
        assert_eq!(job.publish(now), Some(17));
        assert_eq!(job.publish(now), None);
        assert!(!job.resume(&fixture, now));
        assert_eq!(job.phase, Phase::Terminal(Ok(17)));
    }
}

#[test]
fn cancel_before_compute_or_dispatch_never_creates_a_receipt() {
    let program = checked();
    let fixture = Fixture::new(&program);
    let now = Instant::now();
    for before_prefix in [true, false] {
        let mut job = request(Workload::Mixed, now);
        if !before_prefix {
            assert!(job.prepare(&fixture, now));
        }
        job.token.cancel();
        if before_prefix {
            assert!(!job.prepare(&fixture, now));
        } else {
            assert!(!job.advance(now));
        }
        assert_eq!(
            job.phase,
            Phase::Terminal(Err(InvokeError::Control(ControlExit::Cancelled)))
        );
        assert_eq!(job.receipt, None);
        assert_eq!(
            job.remaining_steps,
            if before_prefix { STEPS } else { SUFFIX_STEPS }
        );
        assert_eq!(job.publish(now), None);
    }
}

#[test]
fn cancel_while_waiting_preserves_unknown_receipt_and_rejects_late_reply() {
    let program = checked();
    let fixture = Fixture::new(&program);
    let now = Instant::now();
    let mut job = request(Workload::Mixed, now);
    assert!(job.prepare(&fixture, now));
    assert!(job.advance(now));
    assert_eq!(job.receipt, Some(Receipt::Pending));
    job.token.cancel();
    assert!(!job.checkpoint(now));
    assert_eq!(job.receipt, Some(Receipt::Unknown));
    assert!(!job.accept(job.ticket, now));
    assert!(!job.advance(now));
    assert!(!job.resume(&fixture, now));
    assert_eq!(job.publish(now), None);
    assert_eq!(job.remaining_steps, SUFFIX_STEPS);
}

#[test]
fn cancel_after_reply_or_compute_preserves_receipt_but_never_publishes() {
    let program = checked();
    let fixture = Fixture::new(&program);
    let now = Instant::now();
    for after_compute in [false, true] {
        let mut job = request(Workload::Mixed, now);
        assert!(job.prepare(&fixture, now));
        assert!(job.advance(now));
        assert!(job.accept(job.ticket, now));
        if after_compute {
            assert!(job.resume(&fixture, now));
        }
        job.token.cancel();
        if !after_compute {
            assert!(!job.resume(&fixture, now));
        }
        assert_eq!(job.publish(now), None);
        assert_eq!(
            job.phase,
            Phase::Terminal(Err(InvokeError::Control(ControlExit::Cancelled)))
        );
        assert_eq!(job.receipt, Some(Receipt::Known));
    }
}

#[test]
fn the_deadline_created_before_queue_is_not_renewed_at_any_boundary() {
    let program = checked();
    let fixture = Fixture::new(&program);
    let now = Instant::now();
    for queued in [true, false] {
        let mut job = request(Workload::Mixed, now);
        let end = job.deadline;
        if queued {
            assert!(!job.prepare(&fixture, end));
            assert_eq!(job.receipt, None);
        } else {
            assert!(job.prepare(&fixture, now));
            assert!(job.advance(now));
            assert!(!job.accept(job.ticket, end));
            assert_eq!(job.receipt, Some(Receipt::Unknown));
        }
        assert_eq!(job.deadline, end);
        assert_eq!(
            job.phase,
            Phase::Terminal(Err(InvokeError::Control(ControlExit::DeadlineExceeded)))
        );
    }
}

#[test]
fn foreign_and_duplicate_completions_cannot_resume_or_publish() {
    let program = checked();
    let fixture = Fixture::new(&program);
    let now = Instant::now();
    let mut a = request(Workload::Mixed, now);
    let mut b = Request::new(ticket(2, 1), Workload::Mixed, 9, now);
    for job in [&mut a, &mut b] {
        assert!(job.prepare(&fixture, now));
        assert!(job.advance(now));
        assert!(!job.advance(now));
        assert!(!job.resume(&fixture, now));
    }
    assert!(!a.accept(b.ticket, now));
    assert!(!a.accept(ticket(1, 2), now));
    assert_eq!(a.receipt, Some(Receipt::Pending));
    assert!(b.accept(b.ticket, now));
    assert!(!b.accept(b.ticket, now));
    assert!(b.resume(&fixture, now));
    assert_eq!(b.publish(now), Some(21));
    assert_eq!(a.phase, Phase::Waiting(14));
    assert!(a.accept(a.ticket, now));
    assert!(a.resume(&fixture, now));
    assert_eq!(a.publish(now), Some(17));
}

#[test]
fn suffix_cannot_reset_exhausted_budget_and_other_request_recovers() {
    let program = checked();
    let fixture = Fixture::new(&program);
    let now = Instant::now();
    let mut job = request(Workload::Mixed, now);
    job.remaining_steps = PREFIX_STEPS;
    assert!(job.prepare(&fixture, now));
    assert_eq!(job.remaining_steps, 0);
    assert!(job.advance(now));
    assert!(job.accept(job.ticket, now));
    assert!(job.resume(&fixture, now));
    assert_eq!(
        job.phase,
        Phase::Terminal(Err(InvokeError::Runtime(DiagnosticCode::RuntimeLimit)))
    );
    assert_eq!(job.receipt, Some(Receipt::Known));
    assert_eq!(job.publish(now), None);
    let mut neighbor = Request::new(ticket(2, 1), Workload::Pure, 5, now);
    assert!(neighbor.prepare(&fixture, now));
    assert!(neighbor.advance(now));
    assert!(neighbor.resume(&fixture, now));
    assert_eq!(neighbor.publish(now), Some(13));
    assert_eq!(neighbor.remaining_steps, 0);
}

#[test]
fn checked_arithmetic_failure_is_terminal_without_dispatch() {
    let program = checked();
    let fixture = Fixture::new(&program);
    let now = Instant::now();
    let mut job = Request::new(ticket(1, 1), Workload::Mixed, i64::MAX, now);
    assert!(job.prepare(&fixture, now));
    assert_eq!(
        job.phase,
        Phase::Terminal(Err(InvokeError::Runtime(
            DiagnosticCode::ArithmeticOverflow
        )))
    );
    assert_eq!(job.receipt, None);
    assert!(!job.advance(now));
    assert_eq!(job.publish(now), None);
}

#[path = "support/e3_domain.rs"]
mod e3_domain;
#[path = "support/e3_sync.rs"]
mod e3_sync;
