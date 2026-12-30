//! E4.2a: deterministic scalar boundary probes under larger synthetic workloads.
//! No wall-clock thresholds, new syntax, external effects or physical quota claim.

use std::time::{Duration, Instant};

use absoluta_core::backend_contract::{ContractError, ScalarReturn, ScalarValue};
use absoluta_core::backend_control::{CancellationToken, InvocationControl};
use absoluta_core::backend_invoke::{InvokeError, PureBundle};
use absoluta_core::backend_usage::CounterUsage;
use absoluta_core::{
    CheckedProgram, DiagnosticCode, FileId, RuntimeLimits, SourceFile, check_program,
    lower_program, parse_program, resolve_program,
};

const TEXT_BYTES: usize = 256 * 1024;
const DEPTH: usize = 12;

fn checked(text: &str) -> CheckedProgram {
    let source = SourceFile::from_bytes(
        FileId::new(1),
        "synthetic.abs".into(),
        text.as_bytes().to_vec(),
    )
    .unwrap();
    check_program(resolve_program(lower_program(parse_program(&source).unwrap())).unwrap()).unwrap()
}

fn control() -> InvocationControl {
    InvocationControl::new(
        CancellationToken::new(),
        Instant::now() + Duration::from_secs(60),
    )
}

fn text() -> String {
    "é".repeat(TEXT_BYTES / 2)
}

fn returned_text(value: String) -> ScalarReturn {
    ScalarReturn::Scalar(ScalarValue::Text(value))
}

#[test]
fn large_utf8_text_distinguishes_admission_and_evaluator_limits() {
    let program = checked("fn identity(text value) -> text:\n    value");
    let root = &program.functions()[0];
    let bundle = PureBundle::new(&program, &[root]).unwrap();
    let entry = bundle.entrypoint(root).unwrap();
    let limits = RuntimeLimits {
        max_text_bytes: TEXT_BYTES,
        max_total_text_bytes: 2 * TEXT_BYTES,
        ..RuntimeLimits::default()
    };
    let input = || vec![ScalarValue::Text(text())];

    let report = bundle.invoke_controlled_report(
        &entry,
        input(),
        RuntimeLimits {
            max_text_bytes: TEXT_BYTES - 1,
            ..limits
        },
        control(),
    );
    assert_eq!(
        report.outcome,
        Err(InvokeError::Contract(ContractError::ArgumentTextLimit {
            index: 0,
            limit: TEXT_BYTES - 1,
        }))
    );
    assert_eq!(report.usage, None);

    let report = bundle.invoke_controlled_report(
        &entry,
        input(),
        RuntimeLimits {
            max_total_text_bytes: 2 * TEXT_BYTES - 1,
            ..limits
        },
        control(),
    );
    assert_eq!(
        report.outcome,
        Err(InvokeError::Runtime(DiagnosticCode::RuntimeLimit))
    );
    assert_eq!(
        report.usage.unwrap().text_bytes,
        CounterUsage {
            limit: 2 * TEXT_BYTES - 1,
            charged: TEXT_BYTES,
            denied_charge: true,
        }
    );

    let report = bundle.invoke_controlled_report(&entry, input(), limits, control());
    assert_eq!(report.outcome, Ok(returned_text(text())));
    assert_eq!(
        report.usage.unwrap().text_bytes,
        CounterUsage {
            limit: 2 * TEXT_BYTES,
            charged: 2 * TEXT_BYTES,
            denied_charge: false,
        }
    );
}

#[test]
fn sum_of_two_large_arguments_is_checked_before_evaluator_entry() {
    let program = checked("fn first(text a, text b) -> text:\n    a");
    let root = &program.functions()[0];
    let bundle = PureBundle::new(&program, &[root]).unwrap();
    let entry = bundle.entrypoint(root).unwrap();
    let limits = RuntimeLimits {
        max_text_bytes: TEXT_BYTES,
        max_total_text_bytes: 3 * TEXT_BYTES,
        ..RuntimeLimits::default()
    };
    let input = || vec![ScalarValue::Text(text()), ScalarValue::Text(text())];
    let report = bundle.invoke_controlled_report(
        &entry,
        input(),
        RuntimeLimits {
            max_total_text_bytes: 2 * TEXT_BYTES - 1,
            ..limits
        },
        control(),
    );
    assert_eq!(
        report.outcome,
        Err(InvokeError::Contract(
            ContractError::TotalArgumentTextLimit {
                index: 1,
                limit: 2 * TEXT_BYTES - 1,
            }
        ))
    );
    assert_eq!(report.usage, None);

    let report = bundle.invoke_controlled_report(&entry, input(), limits, control());
    assert_eq!(report.outcome, Ok(returned_text(text())));
    assert_eq!(report.usage.unwrap().text_bytes.charged, 3 * TEXT_BYTES);
}

#[test]
fn nested_frames_stop_at_depth_limit_without_false_budget_denial() {
    let mut source = String::from("fn layer0(int n) -> int:\n    n + 1");
    for layer in 1..DEPTH {
        source.push_str(&format!(
            "\nfn layer{layer}(int n) -> int:\n    layer{}(n) + 1",
            layer - 1
        ));
    }
    let program = checked(&source);
    let root = &program.functions()[DEPTH - 1];
    let bundle = PureBundle::new(&program, &[root]).unwrap();
    let entry = bundle.entrypoint(root).unwrap();
    let limits = RuntimeLimits {
        max_call_depth: DEPTH,
        ..RuntimeLimits::default()
    };
    let input = || vec![ScalarValue::Int(1)];

    let report = bundle.invoke_controlled_report(
        &entry,
        input(),
        RuntimeLimits {
            max_call_depth: DEPTH - 1,
            ..limits
        },
        control(),
    );
    assert_eq!(
        report.outcome,
        Err(InvokeError::Runtime(DiagnosticCode::RuntimeLimit))
    );
    let usage = report.usage.unwrap();
    assert_eq!(usage.frames_entered, DEPTH - 1);
    assert_eq!(usage.peak_call_depth, DEPTH - 1);
    assert!(!usage.steps.denied_charge);
    assert!(usage.steps.charged <= usage.steps.limit);

    let report = bundle.invoke_controlled_report(&entry, input(), limits, control());
    assert_eq!(
        report.outcome,
        Ok(ScalarReturn::Scalar(ScalarValue::Int(
            i64::try_from(DEPTH).unwrap() + 1
        )))
    );
    let usage = report.usage.unwrap();
    assert_eq!(usage.frames_entered, DEPTH);
    assert_eq!(usage.peak_call_depth, DEPTH);
}

#[test]
fn simultaneous_large_text_calls_keep_outcomes_and_budgets_independent() {
    let program = checked("fn identity(text value) -> text:\n    value");
    let root = &program.functions()[0];
    let bundle = PureBundle::new(&program, &[root]).unwrap();
    let entry = bundle.entrypoint(root).unwrap();
    let barrier = std::sync::Barrier::new(6);
    std::thread::scope(|scope| {
        let (bundle, entry, barrier) = (&bundle, &entry, &barrier);
        let handles: Vec<_> = ["á", "é", "í", "ó", "ú", "ü"]
            .into_iter()
            .enumerate()
            .map(|(index, letter)| {
                scope.spawn(move || {
                    let input = letter.repeat(TEXT_BYTES / 2);
                    let denied = index % 2 == 0;
                    let limit = 2 * TEXT_BYTES - if denied { 1 } else { 0 };
                    let limits = RuntimeLimits {
                        max_text_bytes: TEXT_BYTES,
                        max_total_text_bytes: limit,
                        ..RuntimeLimits::default()
                    };
                    barrier.wait();
                    let report = bundle.invoke_controlled_report(
                        entry,
                        vec![ScalarValue::Text(input)],
                        limits,
                        control(),
                    );
                    let usage = report.usage.unwrap();
                    assert_eq!(usage.text_bytes.limit, limit);
                    assert_eq!(usage.text_bytes.denied_charge, denied);
                    if denied {
                        assert_eq!(
                            report.outcome,
                            Err(InvokeError::Runtime(DiagnosticCode::RuntimeLimit))
                        );
                        assert_eq!(usage.text_bytes.charged, TEXT_BYTES);
                    } else {
                        assert_eq!(
                            report.outcome,
                            Ok(returned_text(letter.repeat(TEXT_BYTES / 2)))
                        );
                        assert_eq!(usage.text_bytes.charged, 2 * TEXT_BYTES);
                    }
                })
            })
            .collect();
        for handle in handles {
            handle.join().unwrap();
        }
    });
}
