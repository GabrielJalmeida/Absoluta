//! F6c.3c: synthetic output fixtures only; no real host or external services.

use std::time::{Duration, Instant};

use absoluta_core::backend_contract::{ContractError, ScalarReturn, ScalarValue};
use absoluta_core::backend_control::{CancellationToken, ControlExit, InvocationControl};
use absoluta_core::backend_fake_output::{
    FakeOutputError, FakeOutputGrant, FakeOutputOutcome, FakeOutputReceipt, FakeOutputRoot,
    MAX_FAKE_OUTPUT_EFFECTS,
};
use absoluta_core::backend_invoke::{InvokeError, PureBundle};
use absoluta_core::{
    CheckedProgram, DiagnosticCode, Effect, FileId, RuntimeLimits, SourceFile, check_program,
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

fn integer(n: i64) -> ScalarReturn {
    ScalarReturn::Scalar(ScalarValue::Int(n))
}

const TWO_SHOWS: &str = "fn sample(int n) -> int:\n    show n\n    show n\n    n";
const OK: FakeOutputOutcome = FakeOutputOutcome::Confirmed;

fn receipt(sequence: usize, outcome: FakeOutputOutcome) -> FakeOutputReceipt {
    FakeOutputReceipt { sequence, outcome }
}

#[test]
fn grants_only_output_and_pure_bundle_remains_deny_all() {
    let program = checked(TWO_SHOWS);
    let function = &program.functions()[0];
    assert!(matches!(
        FakeOutputRoot::new(&program, function, FakeOutputGrant::Deny),
        Err(InvokeError::PotentialEffect(Effect::ConsoleWrite))
    ));
    assert!(matches!(
        PureBundle::new(&program, &[function]),
        Err(InvokeError::PotentialEffect(Effect::ConsoleWrite))
    ));
    let other = checked(TWO_SHOWS);
    assert!(matches!(
        FakeOutputRoot::new(&program, &other.functions()[0], FakeOutputGrant::Allow),
        Err(InvokeError::Contract(ContractError::ForeignFunction))
    ));
    for (source, effect) in [
        (
            "fn read_input():\n    ask int n\n    return n",
            Effect::ConsoleRead,
        ),
        (
            "fn get_text():\n    return read(\"synthetic.txt\")",
            Effect::FileRead,
        ),
        (
            "fn save_text():\n    save \"synthetic\" to: \"out.txt\"",
            Effect::FileWriteNew,
        ),
    ] {
        let program = checked(source);
        assert!(matches!(
            FakeOutputRoot::new(&program, &program.functions()[0], FakeOutputGrant::Allow),
            Err(InvokeError::PotentialEffect(actual)) if actual == effect
        ));
    }
}

#[test]
fn scope_is_transitive_but_top_level_and_unrelated_effects_are_not_run() {
    let program = checked(
        "fn helper(int n) -> int:\n    show n\n    n\nfn root(int n, bool flag) -> int:\n    result = n\n    if flag:\n        result = helper(n)\n    result\nfn unrelated():\n    ask int n\nshow 99",
    );
    let function = &program.functions()[1];
    assert!(matches!(
        FakeOutputRoot::new(&program, function, FakeOutputGrant::Deny),
        Err(InvokeError::PotentialEffect(Effect::ConsoleWrite))
    ));
    let root = FakeOutputRoot::new(&program, function, FakeOutputGrant::Allow).unwrap();
    for (flag, expected) in [(false, 0), (true, 1)] {
        let report = root.invoke(
            vec![ScalarValue::Int(3), ScalarValue::Bool(flag)],
            RuntimeLimits::default(),
            control(),
            &[OK],
            1,
        );
        assert_eq!(report.outcome, Ok(integer(3)));
        assert_eq!(report.receipts.len(), expected);
    }
}

#[test]
fn confirmed_effects_have_order_and_fresh_effect_and_byte_budgets() {
    let program = checked(TWO_SHOWS);
    let root =
        FakeOutputRoot::new(&program, &program.functions()[0], FakeOutputGrant::Allow).unwrap();
    for n in [3, 7] {
        let report = root.invoke(
            vec![ScalarValue::Int(n)],
            RuntimeLimits::default(),
            control(),
            &[OK, OK],
            2,
        );
        assert_eq!(report.outcome, Ok(integer(n)));
        assert_eq!(report.receipts, [receipt(1, OK), receipt(2, OK)]);
        let usage = report.usage.unwrap();
        assert_eq!(usage.console_output_bytes.charged, 4);
        assert_eq!(usage.console_input_bytes.charged, 0);
    }
}

#[test]
fn quota_fixture_and_byte_denials_do_not_create_new_receipts() {
    let program = checked(TWO_SHOWS);
    let root =
        FakeOutputRoot::new(&program, &program.functions()[0], FakeOutputGrant::Allow).unwrap();
    let limits = RuntimeLimits::default();
    let outcomes = [OK, OK];
    for (fixture, max_effects, limits, error) in [
        (
            &outcomes[..],
            1,
            limits,
            FakeOutputError::EffectBudgetExceeded,
        ),
        (&outcomes[..1], 2, limits, FakeOutputError::MissingFixture),
        (
            &outcomes[..],
            2,
            RuntimeLimits {
                max_output_bytes: 2,
                ..limits
            },
            FakeOutputError::Invocation(InvokeError::Runtime(DiagnosticCode::RuntimeLimit)),
        ),
    ] {
        let report = root.invoke(
            vec![ScalarValue::Int(3)],
            limits,
            control(),
            fixture,
            max_effects,
        );
        assert_eq!(report.outcome, Err(error));
        assert_eq!(report.receipts, [receipt(1, OK)]);
        assert!(report.usage.is_some());
    }
    let report = root.invoke(vec![ScalarValue::Int(3)], limits, control(), &[], 0);
    assert_eq!(report.outcome, Err(FakeOutputError::EffectBudgetExceeded));
    assert!(report.receipts.is_empty());
}

#[test]
fn known_and_unknown_outcomes_keep_earlier_receipts_and_stop_flow() {
    let program = checked("fn sample(int n) -> int:\n    show n\n    show n\n    show n\n    n");
    let root =
        FakeOutputRoot::new(&program, &program.functions()[0], FakeOutputGrant::Allow).unwrap();
    for (outcome, error) in [
        (FakeOutputOutcome::FailedKnown, FakeOutputError::FailedKnown),
        (
            FakeOutputOutcome::UnknownOutcome,
            FakeOutputError::UnknownOutcome,
        ),
    ] {
        let report = root.invoke(
            vec![ScalarValue::Int(3)],
            RuntimeLimits::default(),
            control(),
            &[OK, outcome, OK],
            3,
        );
        assert_eq!(report.outcome, Err(error));
        assert_eq!(report.receipts, [receipt(1, OK), receipt(2, outcome)]);
        assert_eq!(report.usage.unwrap().console_output_bytes.charged, 4);
    }
}

#[test]
fn confirmed_receipt_survives_later_runtime_failure() {
    let program = checked("fn sample(int n) -> int:\n    show n\n    n * 2");
    let root =
        FakeOutputRoot::new(&program, &program.functions()[0], FakeOutputGrant::Allow).unwrap();
    let report = root.invoke(
        vec![ScalarValue::Int(i64::MAX)],
        RuntimeLimits::default(),
        control(),
        &[OK],
        1,
    );
    assert_eq!(
        report.outcome,
        Err(FakeOutputError::Invocation(InvokeError::Runtime(
            DiagnosticCode::ArithmeticOverflow
        )))
    );
    assert_eq!(report.receipts, [receipt(1, OK)]);
    assert!(report.usage.is_some());
}

#[test]
fn preflight_rejects_invalid_arguments_fixture_bounds_and_control() {
    let program = checked(TWO_SHOWS);
    let root =
        FakeOutputRoot::new(&program, &program.functions()[0], FakeOutputGrant::Allow).unwrap();
    let limits = RuntimeLimits::default();
    let report = root.invoke(vec![], limits, control(), &[OK], 1);
    assert!(matches!(
        report.outcome,
        Err(FakeOutputError::Invocation(InvokeError::Contract(
            ContractError::Arity { .. }
        )))
    ));
    assert!(report.receipts.is_empty());
    assert_eq!(report.usage, None);
    let oversized = [OK; MAX_FAKE_OUTPUT_EFFECTS + 1];
    for (fixture, max_effects) in [(&oversized[..], 1), (&oversized[..1], oversized.len())] {
        let report = root.invoke(
            vec![ScalarValue::Int(3)],
            limits,
            control(),
            fixture,
            max_effects,
        );
        assert_eq!(report.outcome, Err(FakeOutputError::FixtureLimit));
        assert_eq!(report.usage, None);
        assert!(report.receipts.is_empty());
    }
    let token = CancellationToken::new();
    token.cancel();
    let report = root.invoke(
        vec![ScalarValue::Int(3)],
        limits,
        InvocationControl::new(token, Instant::now()),
        &[OK],
        1,
    );
    assert_eq!(
        report.outcome,
        Err(FakeOutputError::Invocation(InvokeError::Control(
            ControlExit::Cancelled
        )))
    );
    assert_eq!(report.usage, None);
    assert!(report.receipts.is_empty());
}

#[test]
fn eight_simulated_invocations_do_not_share_receipts_or_fixture_positions() {
    let program = checked(TWO_SHOWS);
    let root =
        FakeOutputRoot::new(&program, &program.functions()[0], FakeOutputGrant::Allow).unwrap();
    std::thread::scope(|scope| {
        let root = &root;
        let handles: Vec<_> = (0..8)
            .map(|n| {
                scope.spawn(move || {
                    let effect = if n % 2 == 0 {
                        OK
                    } else {
                        FakeOutputOutcome::UnknownOutcome
                    };
                    root.invoke(
                        vec![ScalarValue::Int(n)],
                        RuntimeLimits::default(),
                        control(),
                        &[OK, effect],
                        2,
                    )
                })
            })
            .collect();
        for (n, handle) in (0..8).zip(handles) {
            let report = handle.join().unwrap();
            let effect = if n % 2 == 0 {
                OK
            } else {
                FakeOutputOutcome::UnknownOutcome
            };
            let expected = if n % 2 == 0 {
                Ok(integer(n))
            } else {
                Err(FakeOutputError::UnknownOutcome)
            };
            assert_eq!(report.outcome, expected);
            assert_eq!(report.receipts, [receipt(1, OK), receipt(2, effect)]);
        }
    });
}
