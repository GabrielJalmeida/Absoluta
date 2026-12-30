//! E4.2b in-process text and frame containment probe. Synthetic, bounded; no network,
//! scheduler, real effects or claim of a hard wall-clock bound.

use std::{
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use absoluta_core::{
    CheckedProgram, FileId, RuntimeLimits, SourceFile,
    backend_contract::{ScalarReturn, ScalarValue},
    backend_control::{CancellationToken, ControlExit, InvocationControl},
    backend_invoke::{InvocationReport, InvokeError, PureBundle, PureEntrypoint},
    backend_usage::InvocationUsage,
    check_program, lower_program, parse_program, resolve_program,
};
use serde_json::json;

const WARMUPS: usize = 3;
const SAMPLES: usize = 31;
const BENIGN_BATCH: usize = 64;
const SIGNAL_DELAY: Duration = Duration::from_millis(2);
const WATCHDOG: Duration = Duration::from_secs(5);
const TEXT_BYTES: usize = 256 * 1024;
const DEPTH: usize = 12;

#[derive(Clone, Copy)]
enum Workload {
    Text,
    Frames,
}

impl Workload {
    fn name(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Frames => "frames",
        }
    }

    fn input(self) -> ScalarValue {
        match self {
            Self::Text => ScalarValue::Text("é".repeat(TEXT_BYTES / 2)),
            Self::Frames => ScalarValue::Int(1),
        }
    }

    fn expected(self) -> i64 {
        match self {
            Self::Text => 512,
            Self::Frames => 24_577,
        }
    }

    fn target_work(self, usage: InvocationUsage) -> bool {
        match self {
            // At least one copy beyond the materialized input.
            Self::Text => usage.text_bytes.charged > TEXT_BYTES,
            Self::Frames => usage.peak_call_depth >= DEPTH,
        }
    }
}

fn numbers(size: usize) -> String {
    (1..=size)
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

fn checked(workload: Workload) -> CheckedProgram {
    let mut source = match workload {
        Workload::Text => {
            let outer = numbers(16);
            let inner = numbers(32);
            format!(
                "fn heavy(text payload) -> int:\n    total = 0\n    for outer in [{outer}]:\n        for item in [{inner}]:\n            if payload == payload:\n                total = total + 1\n    total"
            )
        }
        Workload::Frames => {
            let mut source = String::from("fn layer0(int n) -> int:\n    n + 1");
            for layer in 1..DEPTH {
                source.push_str(&format!(
                    "\nfn layer{layer}(int n) -> int:\n    layer{}(n) + 1",
                    layer - 1
                ));
            }
            let outer = numbers(32);
            let inner = numbers(64);
            source.push_str(&format!(
                "\nfn heavy(int n) -> int:\n    total = n\n    for outer in [{outer}]:\n        for item in [{inner}]:\n            total = total + layer{}(0)\n    total",
                DEPTH - 1
            ));
            source
        }
    };
    source.push_str("\nfn small(int n) -> int:\n    n * 2");
    let source =
        SourceFile::from_bytes(FileId::new(1), "synthetic.abs".into(), source.into_bytes())
            .unwrap();
    check_program(resolve_program(lower_program(parse_program(&source).unwrap())).unwrap()).unwrap()
}

fn heavy_limits() -> RuntimeLimits {
    RuntimeLimits {
        max_steps: 2_000_000,
        max_text_bytes: TEXT_BYTES,
        max_total_text_bytes: 512 * 1024 * 1024,
        ..RuntimeLimits::default()
    }
}

fn check_usage(usage: InvocationUsage) {
    for counter in [
        usage.steps,
        usage.text_bytes,
        usage.list_items,
        usage.console_input_bytes,
        usage.console_output_bytes,
    ] {
        assert!(counter.charged <= counter.limit);
        assert!(!counter.denied_charge);
    }
    assert_eq!(usage.console_input_bytes.charged, 0);
    assert_eq!(usage.console_output_bytes.charged, 0);
}

fn usage_json(usage: Option<InvocationUsage>) -> serde_json::Value {
    usage.map_or(serde_json::Value::Null, |u| {
        check_usage(u);
        json!({
            "steps": u.steps.charged,
            "text_bytes": u.text_bytes.charged,
            "list_items": u.list_items.charged,
            "frames": u.frames_entered,
            "peak_depth": u.peak_call_depth,
        })
    })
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
    input: ScalarValue,
    limits: RuntimeLimits,
    control: InvocationControl,
) -> TimedInvocation {
    let start = Instant::now();
    let report = bundle.invoke_controlled_report(entry, vec![input], limits, control);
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
        let call = timed(
            bundle,
            small,
            ScalarValue::Int(n),
            RuntimeLimits::default(),
            control,
        );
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

fn classify(call: &TimedInvocation, expected: ControlExit, workload: Workload) -> &'static str {
    match &call.report.outcome {
        Err(InvokeError::Control(reason)) if *reason == expected => match call.report.usage {
            Some(usage) if workload.target_work(usage) => "active",
            Some(usage) if usage.steps.charged > 0 => "early_active",
            _ => "before_work",
        },
        Ok(value) if *value == integer(workload.expected()) => "completed",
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
    workload: Workload,
) {
    let token = CancellationToken::new();
    let (call, signal, neighbor) = thread::scope(|scope| {
        let (ready_tx, ready_rx) = mpsc::sync_channel(0);
        let control = InvocationControl::new(token.clone(), Instant::now() + WATCHDOG);
        let input = workload.input();
        let handle = scope.spawn(move || {
            ready_tx.send(()).unwrap();
            timed(bundle, heavy, input, heavy_limits(), control)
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
    let classification = classify(&call, ControlExit::Cancelled, workload);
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
            "workload": workload.name(),
            "classification": classification,
            "lag_ns": lag,
            "signal_after_start_ns": since(signal, call.start),
            "invocation_ns": ns(call.end.duration_since(call.start)),
            "usage": usage_json(call.report.usage),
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
    workload: Workload,
) {
    let input = workload.input();
    let deadline = Instant::now() + SIGNAL_DELAY;
    let call = timed(
        bundle,
        heavy,
        input,
        heavy_limits(),
        InvocationControl::new(CancellationToken::new(), deadline),
    );
    let classification = classify(&call, ControlExit::DeadlineExceeded, workload);
    let lag = (classification == "active")
        .then(|| since(call.end, deadline))
        .flatten();
    println!(
        "{}",
        json!({
            "kind": "deadline",
            "sample": sample,
            "warmup": warmup,
            "workload": workload.name(),
            "classification": classification,
            "lag_ns": lag,
            "invocation_ns": ns(call.end.duration_since(call.start)),
            "usage": usage_json(call.report.usage),
        })
    );
    assert_ne!(classification, "unexpected", "unexpected deadline outcome");
    if classification == "active" {
        assert!(lag.is_some(), "deadline observation must follow deadline");
    }
}

fn main() {
    let workload = match std::env::args().nth(1).as_deref() {
        Some("text") => Workload::Text,
        Some("frames") => Workload::Frames,
        _ => panic!("expected text or frames workload"),
    };
    let program = checked(workload);
    let functions = program.functions();
    let heavy = &functions[functions.len() - 2];
    let small = &functions[functions.len() - 1];
    let bundle = PureBundle::new(&program, &[heavy, small]).unwrap();
    let heavy = bundle.entrypoint(heavy).unwrap();
    let small = bundle.entrypoint(small).unwrap();
    println!(
        "{}",
        json!({
            "kind": "protocol",
            "version": "E4.2b-v1",
            "workload": workload.name(),
            "warmups": WARMUPS,
            "samples": SAMPLES,
            "input_text_bytes": if matches!(workload, Workload::Text) { TEXT_BYTES } else { 0 },
            "helper_depth": if matches!(workload, Workload::Frames) { DEPTH } else { 0 },
            "max_text_bytes": heavy_limits().max_text_bytes,
            "max_total_text_bytes": heavy_limits().max_total_text_bytes,
            "max_call_depth": heavy_limits().max_call_depth,
            "max_steps": heavy_limits().max_steps,
            "max_total_list_items": heavy_limits().max_total_list_items,
            "benign_batch": BENIGN_BATCH,
            "signal_delay_ns": ns(SIGNAL_DELAY),
            "watchdog_ns": ns(WATCHDOG),
            "available_parallelism": thread::available_parallelism().ok().map(|n| n.get()),
        })
    );
    let full = timed(
        &bundle,
        &heavy,
        workload.input(),
        heavy_limits(),
        InvocationControl::new(CancellationToken::new(), Instant::now() + WATCHDOG),
    );
    assert_eq!(full.report.outcome, Ok(integer(workload.expected())));
    let usage = full.report.usage.unwrap();
    assert!(workload.target_work(usage));
    println!(
        "{}",
        json!({
            "kind": "full",
            "workload": workload.name(),
            "invocation_ns": ns(full.end.duration_since(full.start)),
            "result": workload.expected(),
            "usage": usage_json(Some(usage)),
        })
    );
    for sample in 0..WARMUPS + SAMPLES {
        let warmup = sample < WARMUPS;
        let batch = benign_batch(&bundle, &small);
        println!(
            "{}",
            json!({
                "kind": "benign",
                "scenario": "isolated",
                "workload": workload.name(),
                "sample": sample,
                "warmup": warmup,
                "latency_ns": batch.latencies,
            })
        );
        // Alternate order to reduce systematic warm-cache/order bias.
        for with_neighbor in [sample % 2 == 0, sample % 2 != 0] {
            cancel_sample(
                &bundle,
                &heavy,
                &small,
                sample,
                warmup,
                with_neighbor,
                workload,
            );
        }
        deadline_sample(&bundle, &heavy, sample, warmup, workload);
    }
}
