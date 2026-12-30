//! E4.3b synthetic codec-only profile. No transport, evaluator, or physical
//! memory quota; interruption is observed at cooperative checkpoints.

use std::{
    thread,
    time::{Duration, Instant},
};

use absoluta_core::{
    FileId, RuntimeLimits, SourceFile,
    backend_codec::{CodecError, CodecLimits, decode_arguments, encode_return},
    backend_contract::{ScalarContract, ScalarReturn, ScalarValue},
    backend_control::{CancellationToken, ControlExit, InvocationControl},
    check_program, lower_program, parse_program, resolve_program,
};
use serde_json::json;

const WARMUPS: usize = 3;
const SAMPLES: usize = 31;
const BATCH: usize = 16;
const DELAY: Duration = Duration::from_millis(2);
const GUARD: Duration = Duration::from_secs(5);
const MAX_CALLS: usize = 2_000_000;
const DECODE_TEXT: usize = (64 * 1024 - 4) / 6;
const ENCODE_TEXT: usize = (256 * 1024 - 2) / 6;

enum Data {
    Decode {
        body: Vec<u8>,
        expected: Vec<ScalarValue>,
    },
    Encode {
        value: ScalarReturn,
        expected: Vec<u8>,
    },
}

struct Fixture {
    contract: ScalarContract,
    data: Data,
}

struct Attempt {
    start: Instant,
    end: Instant,
    result: Result<(), CodecError>,
}

fn contract(text: bool) -> ScalarContract {
    let source = if text {
        "fn identity(text n) -> text:\n    n"
    } else {
        "fn identity(int n) -> int:\n    n"
    };
    let source = SourceFile::from_bytes(
        FileId::new(1),
        "synthetic.abs".into(),
        source.as_bytes().to_vec(),
    )
    .unwrap();
    let checked =
        check_program(resolve_program(lower_program(parse_program(&source).unwrap())).unwrap())
            .unwrap();
    ScalarContract::from_checked(&checked, &checked.functions()[0]).unwrap()
}

impl Fixture {
    fn new(workload: &str) -> Self {
        let (text, data) = match workload {
            "decode_int" => (
                false,
                Data::Decode {
                    body: b"[42]".to_vec(),
                    expected: vec![ScalarValue::Int(42)],
                },
            ),
            "encode_int" => (
                false,
                Data::Encode {
                    value: ScalarReturn::Scalar(ScalarValue::Int(42)),
                    expected: b"42".to_vec(),
                },
            ),
            "decode_escaped" => (
                true,
                Data::Decode {
                    body: format!("[\"{}\"]", "\\u0000".repeat(DECODE_TEXT)).into_bytes(),
                    expected: vec![ScalarValue::Text("\0".repeat(DECODE_TEXT))],
                },
            ),
            "encode_escaped" => (
                true,
                Data::Encode {
                    value: ScalarReturn::Scalar(ScalarValue::Text("\0".repeat(ENCODE_TEXT))),
                    expected: format!("\"{}\"", "\\u0000".repeat(ENCODE_TEXT)).into_bytes(),
                },
            ),
            _ => panic!("unknown fixed synthetic workload"),
        };
        Self {
            contract: contract(text),
            data,
        }
    }

    // Time only the codec, not fixture/contract creation, output comparison
    // or destruction. Successful output is still checked on every call.
    fn call(&self, control: &InvocationControl) -> Attempt {
        let codec = CodecLimits::default();
        let runtime = RuntimeLimits::default();
        match &self.data {
            Data::Decode { body, expected } => {
                let start = Instant::now();
                let result = decode_arguments(&self.contract, body, codec, runtime, control);
                let end = Instant::now();
                let result = result.map(|actual| assert_eq!(&actual, expected));
                Attempt { start, end, result }
            }
            Data::Encode { value, expected } => {
                let start = Instant::now();
                let result = encode_return(&self.contract, value, codec, runtime, control);
                let end = Instant::now();
                let result = result.map(|actual| assert_eq!(&actual, expected));
                Attempt { start, end, result }
            }
        }
    }
}

fn ns(duration: Duration) -> u64 {
    u64::try_from(duration.as_nanos()).unwrap()
}

fn offset(origin: Instant, at: Instant) -> u64 {
    ns(at.checked_duration_since(origin).unwrap())
}

fn until_exit(fixture: &Fixture, control: &InvocationControl) -> (Attempt, usize) {
    for completed in 0..MAX_CALLS {
        let attempt = fixture.call(control);
        if attempt.result.is_err() {
            return (attempt, completed);
        }
    }
    panic!("interruption probe exhausted bounded call count");
}

fn latency(fixture: &Fixture) -> Vec<u64> {
    let control = InvocationControl::new(CancellationToken::new(), Instant::now() + GUARD);
    (0..BATCH)
        .map(|_| {
            let attempt = fixture.call(&control);
            attempt.result.unwrap();
            ns(attempt.end.checked_duration_since(attempt.start).unwrap())
        })
        .collect()
}

struct Interrupted {
    origin: Instant,
    before: Instant,
    after: Instant,
    attempt: Attempt,
    completed: usize,
}

fn cancel(fixture: &Fixture) -> Interrupted {
    let origin = Instant::now();
    let token = CancellationToken::new();
    let control = InvocationControl::new(token.clone(), origin + GUARD);
    thread::scope(|scope| {
        let signal = scope.spawn(|| {
            thread::sleep(DELAY);
            let before = Instant::now();
            token.cancel();
            let after = Instant::now();
            (before, after)
        });
        let (attempt, completed) = until_exit(fixture, &control);
        let (before, after) = signal.join().unwrap();
        assert_eq!(
            attempt.result,
            Err(CodecError::Control(ControlExit::Cancelled))
        );
        Interrupted {
            origin,
            before,
            after,
            attempt,
            completed,
        }
    })
}

fn deadline(fixture: &Fixture) -> Interrupted {
    let origin = Instant::now();
    let expires = origin + DELAY;
    let control = InvocationControl::new(CancellationToken::new(), expires);
    let (attempt, completed) = until_exit(fixture, &control);
    assert_eq!(
        attempt.result,
        Err(CodecError::Control(ControlExit::DeadlineExceeded))
    );
    Interrupted {
        origin,
        before: expires,
        after: expires,
        attempt,
        completed,
    }
}

fn emit_interrupt(workload: &str, sample: usize, mode: &str, run: Interrupted) {
    println!(
        "{}",
        json!({
            "kind": mode, "workload": workload,
            "sample": sample, "warmup": sample < WARMUPS,
            "exit": if mode == "cancel" { "Cancelled" } else { "DeadlineExceeded" },
            "completed_calls": run.completed,
            "call_start_ns": offset(run.origin, run.attempt.start),
            "call_end_ns": offset(run.origin, run.attempt.end),
            "signal_before_ns": offset(run.origin, run.before),
            "signal_after_ns": offset(run.origin, run.after),
        })
    );
}

fn main() {
    let workload = std::env::args().nth(1).expect("fixed workload required");
    let fixture = Fixture::new(&workload);
    let (input_bytes, output_bytes) = match &fixture.data {
        Data::Decode { body, expected } => (
            body.len(),
            match &expected[0] {
                ScalarValue::Text(text) => text.len(),
                ScalarValue::Int(_) => 8,
                _ => unreachable!(),
            },
        ),
        Data::Encode { value, expected } => (
            match value {
                ScalarReturn::Scalar(ScalarValue::Text(text)) => text.len(),
                ScalarReturn::Scalar(ScalarValue::Int(_)) => 8,
                _ => unreachable!(),
            },
            expected.len(),
        ),
    };
    println!(
        "{}",
        json!({
            "kind": "protocol", "version": "E4.3b-v1", "workload": workload,
            "warmups": WARMUPS, "samples": SAMPLES, "batch": BATCH,
            "delay_ns": ns(DELAY), "guard_ns": ns(GUARD), "max_calls": MAX_CALLS,
            "input_bytes": input_bytes, "output_bytes": output_bytes,
        })
    );
    for sample in 0..WARMUPS + SAMPLES {
        println!(
            "{}",
            json!({
                "kind": "latency", "workload": workload, "sample": sample,
                "warmup": sample < WARMUPS, "latency_ns": latency(&fixture),
            })
        );
        emit_interrupt(&workload, sample, "cancel", cancel(&fixture));
        emit_interrupt(&workload, sample, "deadline", deadline(&fixture));
    }
}
