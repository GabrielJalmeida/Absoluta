//! F6c.3b: in-memory logical budget reports for synthetic pure invocations.

use std::time::{Duration, Instant};

use absoluta_core::backend_contract::{ContractError, ScalarReturn, ScalarValue};
use absoluta_core::backend_control::{CancellationToken, ControlExit, InvocationControl};
use absoluta_core::backend_invoke::{InvokeError, PureBundle};
use absoluta_core::backend_usage::CounterUsage;
use absoluta_core::{
    CheckedProgram, DiagnosticCode, FileId, RuntimeLimits, SourceFile, check_program,
    lower_program, parse_program, resolve_program,
};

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

fn integer(value: i64) -> ScalarReturn {
    ScalarReturn::Scalar(ScalarValue::Int(value))
}

const PURE: &str = "fn double(int n) -> int:\n    n * 2";

#[test]
fn reports_exact_scalar_steps_and_fresh_accounting() {
    let program = checked(PURE);
    let root = &program.functions()[0];
    let bundle = PureBundle::new(&program, &[root]).unwrap();
    let entry = bundle.entrypoint(root).unwrap();
    let limits = RuntimeLimits {
        max_steps: 7,
        ..RuntimeLimits::default()
    };
    for n in [4, 7] {
        let report =
            bundle.invoke_controlled_report(&entry, vec![ScalarValue::Int(n)], limits, control());
        assert_eq!(report.outcome, Ok(integer(n * 2)));
        let usage = report.usage.unwrap();
        assert_eq!(
            usage.steps,
            CounterUsage {
                limit: 7,
                charged: 7,
                denied_charge: false,
            }
        );
        assert_eq!(usage.frames_entered, 1);
        assert_eq!(usage.peak_call_depth, 1);
        assert_eq!(usage.text_bytes.charged, 0);
        assert_eq!(usage.list_items.charged, 0);
        assert_eq!(usage.console_input_bytes.charged, 0);
        assert_eq!(usage.console_output_bytes.charged, 0);
    }
    let report = bundle.invoke_controlled_report(
        &entry,
        vec![ScalarValue::Int(4)],
        RuntimeLimits {
            max_steps: 6,
            ..limits
        },
        control(),
    );
    assert_eq!(
        report.outcome,
        Err(InvokeError::Runtime(DiagnosticCode::RuntimeLimit))
    );
    assert_eq!(
        report.usage.unwrap().steps,
        CounterUsage {
            limit: 6,
            charged: 6,
            denied_charge: true,
        }
    );
}

#[test]
fn charges_input_text_and_copies_to_the_same_counter() {
    let program = checked("fn identity(text n) -> text:\n    n");
    let root = &program.functions()[0];
    let bundle = PureBundle::new(&program, &[root]).unwrap();
    let entry = bundle.entrypoint(root).unwrap();
    let input = || vec![ScalarValue::Text("é".into())];
    let limits = RuntimeLimits {
        max_text_bytes: 2,
        max_total_text_bytes: 4,
        ..RuntimeLimits::default()
    };
    let report = bundle.invoke_controlled_report(&entry, input(), limits, control());
    assert_eq!(
        report.outcome,
        Ok(ScalarReturn::Scalar(ScalarValue::Text("é".into())))
    );
    assert_eq!(
        report.usage.unwrap().text_bytes,
        CounterUsage {
            limit: 4,
            charged: 4,
            denied_charge: false,
        }
    );
    let report = bundle.invoke_controlled_report(
        &entry,
        input(),
        RuntimeLimits {
            max_total_text_bytes: 3,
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
            limit: 3,
            charged: 2,
            denied_charge: true,
        }
    );
}

#[test]
fn distinguishes_cumulative_list_denial_from_single_value_limit() {
    let program = checked("fn count_items() -> int:\n    len([1, 2, 3])");
    let root = &program.functions()[0];
    let bundle = PureBundle::new(&program, &[root]).unwrap();
    let entry = bundle.entrypoint(root).unwrap();
    let limits = RuntimeLimits {
        max_list_items: 3,
        max_total_list_items: 3,
        ..RuntimeLimits::default()
    };
    let report = bundle.invoke_controlled_report(&entry, vec![], limits, control());
    assert_eq!(report.outcome, Ok(integer(3)));
    assert_eq!(report.usage.unwrap().list_items.charged, 3);

    for (limits, denied_charge) in [
        (
            RuntimeLimits {
                max_total_list_items: 2,
                ..limits
            },
            true,
        ),
        (
            RuntimeLimits {
                max_list_items: 2,
                ..limits
            },
            false,
        ),
    ] {
        let report = bundle.invoke_controlled_report(&entry, vec![], limits, control());
        assert_eq!(
            report.outcome,
            Err(InvokeError::Runtime(DiagnosticCode::RuntimeLimit))
        );
        let usage = report.usage.unwrap();
        assert_eq!(usage.list_items.charged, 0);
        assert_eq!(usage.list_items.denied_charge, denied_charge);
    }
}

#[test]
fn reports_nested_frames_and_depth_limit_without_false_charge_denial() {
    let program =
        checked("fn inner(int n) -> int:\n    n + 1\nfn outer(int n) -> int:\n    inner(n)");
    let root = &program.functions()[1];
    let bundle = PureBundle::new(&program, &[root]).unwrap();
    let entry = bundle.entrypoint(root).unwrap();
    let limits = RuntimeLimits::default();
    let report =
        bundle.invoke_controlled_report(&entry, vec![ScalarValue::Int(2)], limits, control());
    assert_eq!(report.outcome, Ok(integer(3)));
    assert_eq!(report.usage.unwrap().peak_call_depth, 2);
    assert_eq!(report.usage.unwrap().frames_entered, 2);
    let report = bundle.invoke_controlled_report(
        &entry,
        vec![ScalarValue::Int(2)],
        RuntimeLimits {
            max_call_depth: 1,
            ..limits
        },
        control(),
    );
    assert_eq!(
        report.outcome,
        Err(InvokeError::Runtime(DiagnosticCode::RuntimeLimit))
    );
    let usage = report.usage.unwrap();
    assert_eq!(usage.peak_call_depth, 1);
    assert_eq!(usage.frames_entered, 1);
    assert!(!usage.steps.denied_charge);
}

#[test]
fn prior_rejections_have_no_usage_and_runtime_faults_keep_partial_usage() {
    let program = checked(PURE);
    let root = &program.functions()[0];
    let bundle = PureBundle::new(&program, &[root]).unwrap();
    let other = PureBundle::new(&program, &[root]).unwrap();
    let entry = bundle.entrypoint(root).unwrap();
    let limits = RuntimeLimits::default();
    let report = other.invoke_controlled_report(&entry, vec![], limits, control());
    assert_eq!(report.outcome, Err(InvokeError::ForeignEntrypoint));
    assert_eq!(report.usage, None);

    let report = bundle.invoke_controlled_report(&entry, vec![], limits, control());
    assert_eq!(
        report.outcome,
        Err(InvokeError::Contract(ContractError::Arity {
            expected: 1,
            actual: 0
        }))
    );
    assert_eq!(report.usage, None);

    let token = CancellationToken::new();
    token.cancel();
    let report = bundle.invoke_controlled_report(
        &entry,
        vec![ScalarValue::Int(1)],
        limits,
        InvocationControl::new(token, Instant::now()),
    );
    assert_eq!(
        report.outcome,
        Err(InvokeError::Control(ControlExit::Cancelled))
    );
    assert_eq!(report.usage, None);

    let report = bundle.invoke_controlled_report(
        &entry,
        vec![ScalarValue::Int(i64::MAX)],
        limits,
        control(),
    );
    assert_eq!(
        report.outcome,
        Err(InvokeError::Runtime(DiagnosticCode::ArithmeticOverflow))
    );
    let usage = report.usage.unwrap();
    assert_eq!(usage.steps.charged, 7);
    assert!(!usage.steps.denied_charge);
    assert_eq!(usage.frames_entered, 1);
}

#[test]
fn eight_parallel_calls_have_independent_budget_reports() {
    let program = checked(PURE);
    let root = &program.functions()[0];
    let bundle = PureBundle::new(&program, &[root]).unwrap();
    let entry = bundle.entrypoint(root).unwrap();
    std::thread::scope(|scope| {
        let (bundle, entry) = (&bundle, &entry);
        let handles: Vec<_> = (0..8)
            .map(|n| {
                scope.spawn(move || {
                    bundle.invoke_controlled_report(
                        entry,
                        vec![ScalarValue::Int(n)],
                        RuntimeLimits {
                            max_steps: if n % 2 == 0 { 0 } else { 7 },
                            ..RuntimeLimits::default()
                        },
                        control(),
                    )
                })
            })
            .collect();
        for (n, handle) in (0..8).zip(handles) {
            let report = handle.join().unwrap();
            let usage = report.usage.unwrap();
            if n % 2 == 0 {
                assert_eq!(
                    report.outcome,
                    Err(InvokeError::Runtime(DiagnosticCode::RuntimeLimit))
                );
                assert_eq!(usage.steps.charged, 0);
                assert!(usage.steps.denied_charge);
                assert_eq!(usage.frames_entered, 0);
            } else {
                assert_eq!(report.outcome, Ok(integer(n * 2)));
                assert_eq!(usage.steps.charged, 7);
                assert!(!usage.steps.denied_charge);
            }
        }
    });
}
