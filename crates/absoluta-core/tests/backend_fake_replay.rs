//! F6c.3d: strictly ordered, bounded, synthetic effect fixtures.

use std::time::{Duration, Instant};

use absoluta_core::backend_contract::{ScalarReturn, ScalarValue};
use absoluta_core::backend_control::{CancellationToken, ControlExit, InvocationControl};
use absoluta_core::backend_fake_output::{
    FAKE_OUTPUT_REPLAY_VERSION, FakeOutputError, FakeOutputGrant, FakeOutputOutcome,
    FakeOutputRoot, FakeReplayError, FakeReplayStatus, FakeReplayStep, MAX_FAKE_OUTPUT_EFFECTS,
    MAX_FAKE_REPLAY_BYTES,
};
use absoluta_core::backend_invoke::InvokeError;
use absoluta_core::{
    CheckedProgram, DiagnosticCode, FileId, RuntimeLimits, SourceFile, check_program,
    lower_program, parse_program, resolve_program,
};

const VERSION: u32 = FAKE_OUTPUT_REPLAY_VERSION;
const PROGRAM: &str = "fn sample(int n) -> int:\n    show n\n    show 7\n    n";
const OK: FakeOutputOutcome = FakeOutputOutcome::Confirmed;

fn checked(text: &str) -> CheckedProgram {
    let source = SourceFile::from_bytes(
        FileId::new(1),
        "synthetic.abs".into(),
        text.as_bytes().to_vec(),
    )
    .unwrap();
    check_program(resolve_program(lower_program(parse_program(&source).unwrap())).unwrap()).unwrap()
}

fn root(program: &CheckedProgram) -> FakeOutputRoot<'_> {
    FakeOutputRoot::new(program, &program.functions()[0], FakeOutputGrant::Allow).unwrap()
}

fn control() -> InvocationControl {
    InvocationControl::new(
        CancellationToken::new(),
        Instant::now() + Duration::from_secs(60),
    )
}

fn step(sequence: usize, expected_output: &str, outcome: FakeOutputOutcome) -> FakeReplayStep<'_> {
    FakeReplayStep {
        sequence,
        expected_output,
        outcome,
    }
}

fn integer(n: i64) -> ScalarReturn {
    ScalarReturn::Scalar(ScalarValue::Int(n))
}

#[test]
fn matching_replay_is_repeatable_without_retaining_actual_output() {
    let program = checked(PROGRAM);
    let root = root(&program);
    let steps = [step(1, "3\n", OK), step(2, "7\n", OK)];
    let replay = root.replay_fixture(VERSION, &steps).unwrap();
    for _ in 0..2 {
        let report = root.invoke_replay(
            vec![ScalarValue::Int(3)],
            RuntimeLimits::default(),
            control(),
            &replay,
            2,
        );
        assert_eq!(report.status, FakeReplayStatus::MatchedEffects);
        assert_eq!(report.invocation.outcome, Ok(integer(3)));
        assert_eq!(report.invocation.receipts.len(), 2);
        assert_eq!(report.invocation.receipts[1].sequence, 2);
        assert_eq!(
            report
                .invocation
                .usage
                .unwrap()
                .console_output_bytes
                .charged,
            4
        );
    }
}

#[test]
fn mismatched_text_or_order_is_rejected_before_dispatch_and_preserves_prefix() {
    let program = checked(PROGRAM);
    let root = root(&program);
    for (steps, mismatched) in [
        ([step(1, "7\n", OK), step(2, "3\n", OK)], 1),
        ([step(1, "3\n", OK), step(2, "8\n", OK)], 2),
        ([step(1, "3", OK), step(2, "7\n", OK)], 1),
    ] {
        let replay = root.replay_fixture(VERSION, &steps).unwrap();
        let report = root.invoke_replay(
            vec![ScalarValue::Int(3)],
            RuntimeLimits::default(),
            control(),
            &replay,
            2,
        );
        let error = FakeReplayError::Mismatch {
            sequence: mismatched,
        };
        assert_eq!(report.status, FakeReplayStatus::Diverged(error));
        assert_eq!(
            report.invocation.outcome,
            Err(FakeOutputError::Replay(error))
        );
        assert_eq!(report.invocation.receipts.len(), mismatched - 1);
    }
}

#[test]
fn missing_or_extra_expected_effects_cannot_report_success() {
    let program = checked(PROGRAM);
    let root = root(&program);
    let short = [step(1, "3\n", OK)];
    let long = [step(1, "3\n", OK), step(2, "7\n", OK), step(3, "9\n", OK)];
    for (steps, quota, error, receipts) in [
        (&short[..], 1, FakeReplayError::Exhausted { sequence: 2 }, 1),
        (
            &long[..],
            3,
            FakeReplayError::Unconsumed { remaining: 1 },
            2,
        ),
    ] {
        let replay = root.replay_fixture(VERSION, steps).unwrap();
        let report = root.invoke_replay(
            vec![ScalarValue::Int(3)],
            RuntimeLimits::default(),
            control(),
            &replay,
            quota,
        );
        assert_eq!(report.status, FakeReplayStatus::Diverged(error));
        assert_eq!(
            report.invocation.outcome,
            Err(FakeOutputError::Replay(error))
        );
        assert_eq!(report.invocation.receipts.len(), receipts);
    }
}

#[test]
fn equivalent_but_separately_admitted_root_cannot_reuse_fixture() {
    let program = checked(PROGRAM);
    let first = root(&program);
    let second = root(&program);
    let steps = [step(1, "3\n", OK), step(2, "7\n", OK)];
    let replay = first.replay_fixture(VERSION, &steps).unwrap();
    let report = second.invoke_replay(
        vec![ScalarValue::Int(3)],
        RuntimeLimits::default(),
        control(),
        &replay,
        2,
    );
    assert_eq!(report.status, FakeReplayStatus::NotStarted);
    assert_eq!(
        report.invocation.outcome,
        Err(FakeOutputError::Replay(FakeReplayError::ForeignRoot))
    );
    assert!(report.invocation.receipts.is_empty());
    assert_eq!(report.invocation.usage, None);
}

#[test]
fn fixture_schema_sequence_terminal_and_byte_bounds_are_validated() {
    let program = checked(PROGRAM);
    let root = root(&program);
    assert!(matches!(
        root.replay_fixture(VERSION + 1, &[]),
        Err(FakeReplayError::UnsupportedVersion)
    ));
    let reordered = [step(2, "3\n", OK)];
    assert!(matches!(
        root.replay_fixture(VERSION, &reordered),
        Err(FakeReplayError::InvalidSequence { expected: 1 })
    ));
    let terminal = [
        step(1, "3\n", FakeOutputOutcome::UnknownOutcome),
        step(2, "7\n", OK),
    ];
    assert!(matches!(
        root.replay_fixture(VERSION, &terminal),
        Err(FakeReplayError::TerminalNotLast { sequence: 1 })
    ));
    let many: Vec<_> = (1..=MAX_FAKE_OUTPUT_EFFECTS + 1)
        .map(|n| step(n, "", OK))
        .collect();
    assert!(matches!(
        root.replay_fixture(VERSION, &many),
        Err(FakeReplayError::TooManySteps)
    ));
    let payload = "x".repeat(MAX_FAKE_REPLAY_BYTES);
    let exact = [step(1, &payload, OK)];
    assert!(root.replay_fixture(VERSION, &exact).is_ok());
    let excessive = [step(1, &payload, OK), step(2, "x", OK)];
    assert!(matches!(
        root.replay_fixture(VERSION, &excessive),
        Err(FakeReplayError::ByteLimit)
    ));
}

#[test]
fn matching_terminal_effects_remain_failed_or_uncertain_invocations() {
    let program = checked(PROGRAM);
    let root = root(&program);
    for (classification, error) in [
        (FakeOutputOutcome::FailedKnown, FakeOutputError::FailedKnown),
        (
            FakeOutputOutcome::UnknownOutcome,
            FakeOutputError::UnknownOutcome,
        ),
    ] {
        let steps = [step(1, "3\n", OK), step(2, "7\n", classification)];
        let replay = root.replay_fixture(VERSION, &steps).unwrap();
        let report = root.invoke_replay(
            vec![ScalarValue::Int(3)],
            RuntimeLimits::default(),
            control(),
            &replay,
            2,
        );
        assert_eq!(report.status, FakeReplayStatus::MatchedEffects);
        assert_eq!(report.invocation.outcome, Err(error));
        assert_eq!(report.invocation.receipts.len(), 2);
        assert_eq!(report.invocation.receipts[1].outcome, classification);
    }
}

#[test]
fn control_and_limits_are_not_reclassified_as_replay_divergence() {
    let program = checked(PROGRAM);
    let root = root(&program);
    let steps = [step(1, "3\n", OK), step(2, "7\n", OK)];
    let replay = root.replay_fixture(VERSION, &steps).unwrap();
    let token = CancellationToken::new();
    token.cancel();
    let report = root.invoke_replay(
        vec![ScalarValue::Int(3)],
        RuntimeLimits::default(),
        InvocationControl::new(token, Instant::now()),
        &replay,
        2,
    );
    assert_eq!(report.status, FakeReplayStatus::NotStarted);
    assert_eq!(
        report.invocation.outcome,
        Err(FakeOutputError::Invocation(InvokeError::Control(
            ControlExit::Cancelled
        )))
    );
    let report = root.invoke_replay(
        vec![ScalarValue::Int(3)],
        RuntimeLimits::default(),
        control(),
        &replay,
        1,
    );
    assert_eq!(
        report.status,
        FakeReplayStatus::Interrupted { remaining: 1 }
    );
    assert_eq!(
        report.invocation.outcome,
        Err(FakeOutputError::EffectBudgetExceeded)
    );
    assert_eq!(report.invocation.receipts.len(), 1);
    let report = root.invoke_replay(
        vec![ScalarValue::Int(3)],
        RuntimeLimits {
            max_output_bytes: 2,
            ..RuntimeLimits::default()
        },
        control(),
        &replay,
        2,
    );
    assert_eq!(
        report.status,
        FakeReplayStatus::Interrupted { remaining: 1 }
    );
    assert_eq!(
        report.invocation.outcome,
        Err(FakeOutputError::Invocation(InvokeError::Runtime(
            DiagnosticCode::RuntimeLimit
        )))
    );
    assert_eq!(report.invocation.receipts.len(), 1);
}

#[test]
fn runtime_failure_after_all_effects_is_still_an_interrupted_invocation() {
    let program = checked("fn sample(int n) -> int:\n    show n\n    n * 2");
    let root = root(&program);
    let steps = [step(1, "9223372036854775807\n", OK)];
    let replay = root.replay_fixture(VERSION, &steps).unwrap();
    let report = root.invoke_replay(
        vec![ScalarValue::Int(i64::MAX)],
        RuntimeLimits::default(),
        control(),
        &replay,
        1,
    );
    assert_eq!(
        report.status,
        FakeReplayStatus::Interrupted { remaining: 0 }
    );
    assert_eq!(
        report.invocation.outcome,
        Err(FakeOutputError::Invocation(InvokeError::Runtime(
            DiagnosticCode::ArithmeticOverflow
        )))
    );
    assert_eq!(report.invocation.receipts.len(), 1);
}

#[test]
fn eight_concurrent_replays_share_no_cursor_or_receipts() {
    let program = checked(PROGRAM);
    let root = root(&program);
    let steps = [step(1, "3\n", OK), step(2, "7\n", OK)];
    let replay = root.replay_fixture(VERSION, &steps).unwrap();
    std::thread::scope(|scope| {
        let (root, replay) = (&root, &replay);
        let handles: Vec<_> = (0..8)
            .map(|n| {
                scope.spawn(move || {
                    root.invoke_replay(
                        vec![ScalarValue::Int(if n % 2 == 0 { 3 } else { 4 })],
                        RuntimeLimits::default(),
                        control(),
                        replay,
                        2,
                    )
                })
            })
            .collect();
        for (n, handle) in (0..8).zip(handles) {
            let report = handle.join().unwrap();
            if n % 2 == 0 {
                assert_eq!(report.status, FakeReplayStatus::MatchedEffects);
                assert_eq!(report.invocation.receipts.len(), 2);
            } else {
                assert_eq!(
                    report.status,
                    FakeReplayStatus::Diverged(FakeReplayError::Mismatch { sequence: 1 })
                );
                assert!(report.invocation.receipts.is_empty());
            }
        }
    });
}
