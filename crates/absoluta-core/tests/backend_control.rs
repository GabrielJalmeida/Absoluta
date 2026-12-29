//! F6c.3a pure local invocation control; synthetic values only.

use std::time::{Duration, Instant};

use absoluta_core::backend_contract::{ContractError, ScalarReturn, ScalarValue};
use absoluta_core::backend_control::{CancellationToken, ControlExit, InvocationControl};
use absoluta_core::backend_invoke::{InvokeError, PureBundle};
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

fn live(token: CancellationToken) -> InvocationControl {
    InvocationControl::new(token, Instant::now() + Duration::from_secs(60))
}

fn integer(value: i64) -> ScalarReturn {
    ScalarReturn::Scalar(ScalarValue::Int(value))
}

const PURE: &str = "fn double(int n) -> int:\n    n * 2";

#[test]
fn token_is_one_way_and_clones_observe_it_across_threads() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<CancellationToken>();
    assert_send_sync::<InvocationControl>();

    let token = CancellationToken::new();
    let other = token.clone();
    let independent = CancellationToken::new();
    assert!(!token.is_cancelled());
    std::thread::spawn(move || {
        other.cancel();
        other.cancel();
    })
    .join()
    .unwrap();
    assert!(token.is_cancelled());
    assert!(!independent.is_cancelled());
}

#[test]
fn expired_deadline_and_precancellation_return_distinct_typed_exits() {
    let program = checked(PURE);
    let root = &program.functions()[0];
    let bundle = PureBundle::new(&program, &[root]).unwrap();
    let entry = bundle.entrypoint(root).unwrap();
    let limits = RuntimeLimits {
        max_steps: 0,
        ..RuntimeLimits::default()
    };
    let token = CancellationToken::new();
    assert_eq!(
        bundle.invoke_controlled(
            &entry,
            vec![ScalarValue::Int(8)],
            limits,
            InvocationControl::new(token.clone(), Instant::now()),
        ),
        Err(InvokeError::Control(ControlExit::DeadlineExceeded))
    );
    token.cancel();
    for control in [
        live(token.clone()),
        InvocationControl::new(token, Instant::now()),
    ] {
        assert_eq!(
            bundle.invoke_controlled(&entry, vec![ScalarValue::Int(8)], limits, control),
            Err(InvokeError::Control(ControlExit::Cancelled))
        );
    }
}

#[test]
fn controlled_success_preserves_budget_and_arithmetic_errors() {
    let program = checked(PURE);
    let root = &program.functions()[0];
    let bundle = PureBundle::new(&program, &[root]).unwrap();
    let entry = bundle.entrypoint(root).unwrap();
    let limits = RuntimeLimits::default();
    let control = || live(CancellationToken::new());

    assert_eq!(
        bundle.invoke_controlled(&entry, vec![ScalarValue::Int(8)], limits, control()),
        Ok(integer(16))
    );
    assert_eq!(
        bundle.invoke_controlled(
            &entry,
            vec![ScalarValue::Int(i64::MAX)],
            limits,
            control(),
        ),
        Err(InvokeError::Runtime(DiagnosticCode::ArithmeticOverflow))
    );
    assert_eq!(
        bundle.invoke_controlled(
            &entry,
            vec![ScalarValue::Int(8)],
            RuntimeLimits {
                max_steps: 0,
                ..limits
            },
            control(),
        ),
        Err(InvokeError::Runtime(DiagnosticCode::RuntimeLimit))
    );
    assert_eq!(
        bundle.invoke_controlled(&entry, vec![], limits, control()),
        Err(InvokeError::Contract(ContractError::Arity {
            expected: 1,
            actual: 0,
        }))
    );
}

#[test]
fn foreign_handle_is_rejected_even_when_already_cancelled() {
    let program = checked(PURE);
    let root = &program.functions()[0];
    let original = PureBundle::new(&program, &[root]).unwrap();
    let other = PureBundle::new(&program, &[root]).unwrap();
    let entry = original.entrypoint(root).unwrap();
    let token = CancellationToken::new();
    token.cancel();
    assert_eq!(
        other.invoke_controlled(&entry, vec![], RuntimeLimits::default(), live(token)),
        Err(InvokeError::ForeignEntrypoint)
    );
}

#[test]
fn separate_invocations_do_not_share_cancellation_or_state() {
    let program = checked(PURE);
    let root = &program.functions()[0];
    let bundle = PureBundle::new(&program, &[root]).unwrap();
    let entry = bundle.entrypoint(root).unwrap();
    let cancelled = CancellationToken::new();
    cancelled.cancel();
    let limits = RuntimeLimits::default();
    std::thread::scope(|scope| {
        let (bundle, entry) = (&bundle, &entry);
        let failed = scope.spawn(move || {
            bundle.invoke_controlled(entry, vec![ScalarValue::Int(4)], limits, live(cancelled))
        });
        let succeeded = scope.spawn(move || {
            bundle.invoke_controlled(
                entry,
                vec![ScalarValue::Int(9)],
                limits,
                live(CancellationToken::new()),
            )
        });
        assert_eq!(
            failed.join().unwrap(),
            Err(InvokeError::Control(ControlExit::Cancelled))
        );
        assert_eq!(succeeded.join().unwrap(), Ok(integer(18)));
    });
    assert_eq!(
        bundle.invoke(&entry, vec![ScalarValue::Int(7)], limits),
        Ok(integer(14))
    );
}
