//! E4.1 in-process containment probe. Synthetic, bounded; no network,
//! scheduler, real effects or claim of a hard wall-clock bound.

use std::{
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use absoluta_core::{
    CheckedProgram, DiagnosticCode, FileId, RuntimeLimits, SourceFile,
    backend_contract::{ScalarReturn, ScalarValue},
    backend_control::{CancellationToken, ControlExit, InvocationControl},
    backend_invoke::{InvocationReport, InvokeError, PureBundle, PureEntrypoint},
    check_program, lower_program, parse_program, resolve_program,
};
use serde_json::json;

const WARMUPS: usize = 3;
const SAMPLES: usize = 31;
const BENIGN_BATCH: usize = 64;
const SIGNAL_DELAY: Duration = Duration::from_millis(2);
const WATCHDOG: Duration = Duration::from_secs(5);
const LOOP_ITEMS: usize = 100;
const HEAVY_RESULT: i64 = 50_500_001;

fn checked() -> CheckedProgram {
    let numbers = (1..=LOOP_ITEMS)
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    let source = format!(
        "fn heavy(int n) -> int:\n    total = n\n    for outer in [{numbers}]:\n        for middle in [{numbers}]:\n            for item in [{numbers}]:\n                total = total + item\n    total\nfn small(int n) -> int:\n    n * 2"
    );
    let source =
        SourceFile::from_bytes(FileId::new(1), "synthetic.abs".into(), source.into_bytes())
            .unwrap();
    check_program(resolve_program(lower_program(parse_program(&source).unwrap())).unwrap()).unwrap()
}

fn heavy_limits() -> RuntimeLimits {
    RuntimeLimits {
        max_steps: 20_000_000,
        max_total_list_items: 2_000_000,
        ..RuntimeLimits::default()
    }
}

fn integer(n: i64) -> ScalarReturn {
    ScalarReturn::Scalar(ScalarValue::Int(n))
}

fn ns(duration: Duration) -> u64 {
    u64::try_from(duration.as_nanos()).unwrap()
}

fn since(end: Instant, start: Instant) -> Option<u64> {
    end.checked_duration_since(start).map(ns)
}

struct TimedInvocation {
    start: Instant,
    end: Instant,
    report: InvocationReport,
}

fn timed(
    bundle: &PureBundle<'_>,
    entry: &PureEntrypoint<'_>,
    n: i64,
    limits: RuntimeLimits,
    control: InvocationControl,
) -> TimedInvocation {
    let start = Instant::now();
    let report = bundle.invoke_controlled_report(entry, vec![ScalarValue::Int(n)], limits, control);
    TimedInvocation {
        start,
        end: Instant::now(),
        report,
    }
}

struct BenignBatch {
    start: Instant,
    end: Instant,
    latencies: Vec<u64>,
}

fn benign_batch(bundle: &PureBundle<'_>, small: &PureEntrypoint<'_>) -> BenignBatch {
    let mut latencies = Vec::with_capacity(BENIGN_BATCH);
    let start = Instant::now();
    for n in 0..BENIGN_BATCH {
        let n = i64::try_from(n).unwrap();
        let control = InvocationControl::new(CancellationToken::new(), Instant::now() + WATCHDOG);
        let call = timed(bundle, small, n, RuntimeLimits::default(), control);
        assert_eq!(call.report.outcome, Ok(integer(n * 2)));
        assert_eq!(call.report.usage.unwrap().steps.charged, 7);
        latencies.push(ns(call.end.duration_since(call.start)));
    }
    BenignBatch {
        start,
        end: Instant::now(),
        latencies,
    }
}

fn classify(call: &TimedInvocation, expected: ControlExit) -> &'static str {
    match &call.report.outcome {
        Err(InvokeError::Control(reason)) if *reason == expected => {
            if call
                .report
                .usage
                .is_some_and(|usage| usage.steps.charged > 0)
            {
                "active"
            } else {
                "before_work"
            }
        }
        Ok(value) if *value == integer(HEAVY_RESULT) => "completed",
        _ => "unexpected",
    }
}

fn cancel_sample(
    bundle: &PureBundle<'_>,
    heavy: &PureEntrypoint<'_>,
    small: &PureEntrypoint<'_>,
    sample: usize,
    warmup: bool,
    with_neighbor: bool,
) {
    let token = CancellationToken::new();
    let (call, signal, neighbor) = thread::scope(|scope| {
        let (ready_tx, ready_rx) = mpsc::sync_channel(0);
        let control = InvocationControl::new(token.clone(), Instant::now() + WATCHDOG);
        let handle = scope.spawn(move || {
            ready_tx.send(()).unwrap();
            timed(bundle, heavy, 1, heavy_limits(), control)
        });
        ready_rx.recv_timeout(WATCHDOG).unwrap();
        thread::sleep(SIGNAL_DELAY);
        // The small calls run in the controller while the heavy evaluator
        // runs in the other thread. Record whether the *whole* batch was
        // inside its observed invocation interval; do not assume overlap.
        let neighbor = with_neighbor.then(|| benign_batch(bundle, small));
        let signal = Instant::now();
        token.cancel();
        (handle.join().unwrap(), signal, neighbor)
    });
    let classification = classify(&call, ControlExit::Cancelled);
    let full_overlap = neighbor
        .as_ref()
        .map(|b| call.start <= b.start && b.end <= call.end);
    let lag = (classification == "active")
        .then(|| since(call.end, signal))
        .flatten();
    println!(
        "{}",
        json!({
            "kind": "cancel",
            "scenario": if with_neighbor { "neighbor" } else { "idle" },
            "sample": sample,
            "warmup": warmup,
            "classification": classification,
            "lag_ns": lag,
            "signal_after_start_ns": since(signal, call.start),
            "invocation_ns": ns(call.end.duration_since(call.start)),
            "steps": call.report.usage.map(|u| u.steps.charged),
            "neighbor_full_overlap": full_overlap,
            "neighbor_latency_ns": neighbor.map(|b| b.latencies),
        })
    );
    assert_ne!(
        classification, "unexpected",
        "unexpected cancellation outcome"
    );
    if classification == "active" {
        assert!(lag.is_some(), "cancel observation must follow signal");
    }
}

fn deadline_sample(
    bundle: &PureBundle<'_>,
    heavy: &PureEntrypoint<'_>,
    sample: usize,
    warmup: bool,
) {
    let deadline = Instant::now() + SIGNAL_DELAY;
    let call = timed(
        bundle,
        heavy,
        1,
        heavy_limits(),
        InvocationControl::new(CancellationToken::new(), deadline),
    );
    let classification = classify(&call, ControlExit::DeadlineExceeded);
    let lag = (classification == "active")
        .then(|| since(call.end, deadline))
        .flatten();
    println!(
        "{}",
        json!({
            "kind": "deadline",
            "sample": sample,
            "warmup": warmup,
            "classification": classification,
            "lag_ns": lag,
            "invocation_ns": ns(call.end.duration_since(call.start)),
            "steps": call.report.usage.map(|u| u.steps.charged),
        })
    );
    assert_ne!(classification, "unexpected", "unexpected deadline outcome");
    if classification == "active" {
        assert!(lag.is_some(), "deadline observation must follow deadline");
    }
}

fn budget_probes(bundle: &PureBundle<'_>, heavy: &PureEntrypoint<'_>, small: &PureEntrypoint<'_>) {
    for (category, limits) in [
        (
            "steps",
            RuntimeLimits {
                max_steps: 1_000,
                ..heavy_limits()
            },
        ),
        (
            "list_items",
            RuntimeLimits {
                max_total_list_items: LOOP_ITEMS - 1,
                ..heavy_limits()
            },
        ),
    ] {
        let call = timed(
            bundle,
            heavy,
            1,
            limits,
            InvocationControl::new(CancellationToken::new(), Instant::now() + WATCHDOG),
        );
        let usage = call.report.usage.unwrap();
        let counter = if category == "steps" {
            usage.steps
        } else {
            usage.list_items
        };
        println!(
            "{}",
            json!({
                "kind": "budget",
                "category": category,
                "limit": counter.limit,
                "charged": counter.charged,
                "denied_charge": counter.denied_charge,
                "logical_limit_error": call.report.outcome == Err(InvokeError::Runtime(DiagnosticCode::RuntimeLimit)),
            })
        );
        assert_eq!(
            call.report.outcome,
            Err(InvokeError::Runtime(DiagnosticCode::RuntimeLimit))
        );
        assert!(counter.denied_charge);
        assert!(counter.charged <= counter.limit);
        // Independent call must still succeed after exhausting the heavy one.
        benign_batch(bundle, small);
    }
}

fn noncooperative_probe() {
    let token = CancellationToken::new();
    let (signal, finish, blocked, observed) = thread::scope(|scope| {
        let (ready_tx, ready_rx) = mpsc::sync_channel(0);
        let (release_tx, release_rx) = mpsc::sync_channel(0);
        let worker_token = token.clone();
        let handle = scope.spawn(move || {
            ready_tx.send(()).unwrap();
            // Synthetic stand-in for a blocking host operation which does not
            // observe control until it returns. Not a RuntimeHost or I/O call.
            release_rx.recv_timeout(WATCHDOG).unwrap();
            (Instant::now(), worker_token.is_cancelled())
        });
        ready_rx.recv_timeout(WATCHDOG).unwrap();
        let signal = Instant::now();
        token.cancel();
        thread::sleep(SIGNAL_DELAY);
        let blocked = !handle.is_finished();
        release_tx.send(()).unwrap();
        let (finish, observed) = handle.join().unwrap();
        (signal, finish, blocked, observed)
    });
    println!(
        "{}",
        json!({
            "kind": "noncooperative",
            "blocked_until_explicit_release": blocked,
            "observed_after_release": observed,
            "signal_to_return_ns": ns(finish.duration_since(signal)),
        })
    );
    assert!(blocked && observed);
}

fn main() {
    let program = checked();
    let heavy = &program.functions()[0];
    let small = &program.functions()[1];
    let bundle = PureBundle::new(&program, &[heavy, small]).unwrap();
    let heavy = bundle.entrypoint(heavy).unwrap();
    let small = bundle.entrypoint(small).unwrap();
    println!(
        "{}",
        json!({
            "kind": "protocol",
            "version": 1,
            "warmups": WARMUPS,
            "samples": SAMPLES,
            "loop_items": LOOP_ITEMS,
            "max_steps": heavy_limits().max_steps,
            "max_total_list_items": heavy_limits().max_total_list_items,
            "benign_batch": BENIGN_BATCH,
            "signal_delay_ns": ns(SIGNAL_DELAY),
            "watchdog_ns": ns(WATCHDOG),
            "available_parallelism": thread::available_parallelism().ok().map(|n| n.get()),
        })
    );
    budget_probes(&bundle, &heavy, &small);
    noncooperative_probe();
    for sample in 0..WARMUPS + SAMPLES {
        let warmup = sample < WARMUPS;
        let batch = benign_batch(&bundle, &small);
        println!(
            "{}",
            json!({
                "kind": "benign",
                "scenario": "isolated",
                "sample": sample,
                "warmup": warmup,
                "latency_ns": batch.latencies,
            })
        );
        // Alternate order to reduce systematic warm-cache/order bias.
        for with_neighbor in [sample % 2 == 0, sample % 2 != 0] {
            cancel_sample(&bundle, &heavy, &small, sample, warmup, with_neighbor);
        }
        deadline_sample(&bundle, &heavy, sample, warmup);
    }
}
