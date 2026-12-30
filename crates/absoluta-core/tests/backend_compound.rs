//! F6d.1 / E1b-E2: trusted local lists, synthetic values only.

use std::time::{Duration, Instant};

use absoluta_core::backend_codec::{CodecError, CodecLimits, compound as wire};
use absoluta_core::backend_compound::{
    CompoundBundle, CompoundContract, CompoundInvokeError, DataError, DataKind, DataReturn,
    DataReturnKind, DataValue,
};
use absoluta_core::backend_contract::{ScalarKind, ScalarValue};
use absoluta_core::backend_control::{CancellationToken, ControlExit, InvocationControl};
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

fn echo_source(literal: &str) -> CheckedProgram {
    checked(&format!(
        "fn echo(items):\n    return items\nx = echo({literal})"
    ))
}

fn ints(values: &[i64]) -> DataValue {
    DataValue::List {
        element: ScalarKind::Int,
        items: values.iter().copied().map(ScalarValue::Int).collect(),
    }
}

#[test]
fn four_existing_list_families_roundtrip_with_checked_contract_and_usage() {
    for (literal, kind, body, result) in [
        ("[1, 2]", ScalarKind::Int, "[[1,2]]", "[1,2]"),
        (
            "[1.25, 2.5]",
            ScalarKind::Float,
            "[[1.25,2.5]]",
            "[1.25,2.5]",
        ),
        (
            "[\"a\", \"b\"]",
            ScalarKind::Text,
            "[[\"á\",\"b\"]]",
            "[\"á\",\"b\"]",
        ),
        (
            "[true, false]",
            ScalarKind::Bool,
            "[[true,false]]",
            "[true,false]",
        ),
    ] {
        let program = echo_source(literal);
        let root = &program.functions()[0];
        let bundle = CompoundBundle::new(&program, &[root]).unwrap();
        let entry = bundle.entrypoint(root).unwrap();
        let contract = entry.contract();
        assert_eq!(contract.parameters(), &[DataKind::List(kind)]);
        assert_eq!(
            contract.return_kind(),
            DataReturnKind::Value(DataKind::List(kind))
        );
        let control = control();
        let args = wire::decode_arguments(
            contract,
            body.as_bytes(),
            CodecLimits::default(),
            RuntimeLimits::default(),
            &control,
        )
        .unwrap();
        let report = bundle.invoke(&entry, args, RuntimeLimits::default(), &control);
        assert_eq!(report.usage.unwrap().list_items.charged, 4); // input + read/copy
        let encoded = wire::encode_return(
            contract,
            &report.outcome.unwrap(),
            CodecLimits::default(),
            RuntimeLimits::default(),
            &control,
        )
        .unwrap();
        assert_eq!(encoded, result.as_bytes());
        assert!(PureBundle::new(&program, &[root]).is_err());
    }
}

#[test]
fn empty_list_retains_its_kind_and_is_not_a_scalar_or_missing_argument() {
    let program = echo_source("[1]");
    let root = &program.functions()[0];
    let bundle = CompoundBundle::new(&program, &[root]).unwrap();
    let entry = bundle.entrypoint(root).unwrap();
    let control = control();
    let args = wire::decode_arguments(
        entry.contract(),
        b"[[]]",
        CodecLimits::default(),
        RuntimeLimits::default(),
        &control,
    )
    .unwrap();
    assert_eq!(args, vec![ints(&[])]);
    let report = bundle.invoke(&entry, args, RuntimeLimits::default(), &control);
    assert_eq!(report.usage.unwrap().list_items.charged, 0);
    assert_eq!(report.outcome.unwrap(), DataReturn::Value(ints(&[])));
}

#[test]
fn domain_stock_total_runs_existing_abs_body_without_top_level() {
    let program = checked(
        "fn total(items):\n    sum = 0\n    for n in items:\n        sum = sum + n\n    return sum\nx = total([1, 2])\nshow x",
    );
    let root = &program.functions()[0];
    let bundle = CompoundBundle::new(&program, &[root]).unwrap();
    let entry = bundle.entrypoint(root).unwrap();
    let control = control();
    let report = bundle.invoke(
        &entry,
        vec![ints(&[4, 9, 2])],
        RuntimeLimits::default(),
        &control,
    );
    assert_eq!(
        report.outcome.unwrap(),
        DataReturn::Value(DataValue::Scalar(ScalarValue::Int(15)))
    );
    let usage = report.usage.unwrap();
    assert_eq!(usage.console_output_bytes.charged, 0);
    assert_eq!(usage.console_input_bytes.charged, 0);
    let report = bundle.invoke(&entry, vec![ints(&[6])], RuntimeLimits::default(), &control);
    assert_eq!(
        report.outcome.unwrap(),
        DataReturn::Value(DataValue::Scalar(ScalarValue::Int(6)))
    );
}

#[test]
fn entire_argument_vector_is_validated_before_evaluator() {
    let program = echo_source("[1]");
    let root = &program.functions()[0];
    let bundle = CompoundBundle::new(&program, &[root]).unwrap();
    let entry = bundle.entrypoint(root).unwrap();
    let control = control();
    let limits = RuntimeLimits::default();
    let bad = [
        (
            vec![],
            DataError::Arity {
                expected: 1,
                actual: 0,
            },
        ),
        (
            vec![DataValue::Scalar(ScalarValue::Int(1))],
            DataError::Type {
                index: 0,
                expected: DataKind::List(ScalarKind::Int),
                actual: DataKind::Scalar(ScalarKind::Int),
            },
        ),
        (
            vec![DataValue::List {
                element: ScalarKind::Int,
                items: vec![ScalarValue::Bool(true)],
            }],
            DataError::ElementType {
                index: 0,
                item: 0,
                expected: ScalarKind::Int,
                actual: ScalarKind::Bool,
            },
        ),
    ];
    for (args, error) in bad {
        let report = bundle.invoke(&entry, args, limits, &control);
        assert_eq!(report.outcome, Err(error.into()));
        assert!(report.usage.is_none());
    }
}

#[test]
fn aggregate_list_limits_cover_multiple_parameters_and_runtime_copies() {
    let program = checked("fn pair(a, b):\n    return a[0] + b[0]\nx = pair([1], [2])");
    let root = &program.functions()[0];
    let bundle = CompoundBundle::new(&program, &[root]).unwrap();
    let entry = bundle.entrypoint(root).unwrap();
    let control = control();
    let limits = RuntimeLimits {
        max_list_items: 2,
        max_total_list_items: 3,
        ..RuntimeLimits::default()
    };
    let report = bundle.invoke(&entry, vec![ints(&[1, 2]), ints(&[3, 4])], limits, &control);
    assert_eq!(
        report.outcome,
        Err(DataError::TotalListLimit { index: 1, limit: 3 }.into())
    );
    assert!(report.usage.is_none());
    let report = bundle.invoke(&entry, vec![ints(&[1, 2]), ints(&[3])], limits, &control);
    assert_eq!(
        report.outcome.unwrap(),
        DataReturn::Value(DataValue::Scalar(ScalarValue::Int(4)))
    );
    assert_eq!(report.usage.unwrap().list_items.charged, 3);

    let program = echo_source("[1]");
    let root = &program.functions()[0];
    let bundle = CompoundBundle::new(&program, &[root]).unwrap();
    let entry = bundle.entrypoint(root).unwrap();
    let report = bundle.invoke(&entry, vec![ints(&[1, 2])], limits, &control);
    assert_eq!(
        report.outcome,
        Err(InvokeError::Runtime(DiagnosticCode::RuntimeLimit).into())
    );
    let usage = report.usage.unwrap();
    assert_eq!(usage.list_items.charged, 2);
    assert!(usage.list_items.denied_charge);
    let report = bundle.invoke(&entry, vec![ints(&[1])], limits, &control);
    assert_eq!(report.outcome.unwrap(), DataReturn::Value(ints(&[1])));
}

#[test]
fn utf8_text_budget_is_shared_by_scalars_and_list_items() {
    let program =
        checked("fn pick(a, b):\n    return a[0] + b\nx = pick([\"a\"], \"b\")");
    let contract = CompoundContract::from_checked(&program, &program.functions()[0]).unwrap();
    let control = control();
    let limits = RuntimeLimits {
        max_text_bytes: 3,
        max_total_text_bytes: 4,
        ..RuntimeLimits::default()
    };
    let decode = |body: &[u8]| {
        wire::decode_arguments(&contract, body, CodecLimits::default(), limits, &control)
    };
    assert!(decode("[[\"á\"],\"é\"]".as_bytes()).is_ok());
    assert!(matches!(
        decode("[[\"á\",\"b\"],\"é\"]".as_bytes()),
        Err(wire::CompoundCodecError::Data(DataError::TotalTextLimit {
            index: 1,
            limit: 4
        }))
    ));
    assert!(matches!(
        decode("[[\"áá\"],\"b\"]".as_bytes()),
        Err(wire::CompoundCodecError::Data(DataError::TextLimit {
            index: 0,
            limit: 3
        }))
    ));
}

#[test]
fn strict_json_rejects_wrong_shape_types_numbers_and_trailing_bytes() {
    let program = echo_source("[1]");
    let contract = CompoundContract::from_checked(&program, &program.functions()[0]).unwrap();
    let control = control();
    for body in [
        "[]",
        "[1]",
        "[null]",
        "[[true]]",
        "[[1.0]]",
        "[[1e0]]",
        "[[01]]",
        "[[9223372036854775808]]",
        "[[1,]]",
        "[[[1]]]",
        "[[{}]]",
        "[[1],[]]",
        "[[1]] null",
        "[[1]",
        "[[1],]",
        "[[1] [2]]",
    ] {
        assert!(
            wire::decode_arguments(
                &contract,
                body.as_bytes(),
                CodecLimits::default(),
                RuntimeLimits::default(),
                &control
            )
            .is_err(),
            "accepted {body}"
        );
    }
    assert_eq!(
        wire::decode_arguments(
            &contract,
            b" [ [ -9223372036854775808, 9223372036854775807 ] ] ",
            CodecLimits::default(),
            RuntimeLimits::default(),
            &control
        )
        .unwrap(),
        vec![ints(&[i64::MIN, i64::MAX])]
    );
    let program = echo_source("[1.0]");
    let contract = CompoundContract::from_checked(&program, &program.functions()[0]).unwrap();
    for body in [b"[[1]]".as_slice(), b"[[1e999]]", b"[[NaN]]"] {
        assert!(
            wire::decode_arguments(
                &contract,
                body,
                CodecLimits::default(),
                RuntimeLimits::default(),
                &control
            )
            .is_err()
        );
    }
}

#[test]
fn codec_caps_requests_responses_lists_and_aggregate_items() {
    let program = checked("fn pair(a, b):\n    return a[0] + b[0]\nx = pair([1], [2])");
    let contract = CompoundContract::from_checked(&program, &program.functions()[0]).unwrap();
    let control = control();
    let limits = RuntimeLimits {
        max_list_items: 2,
        max_total_list_items: 3,
        ..RuntimeLimits::default()
    };
    let decode = |body: &[u8]| {
        wire::decode_arguments(&contract, body, CodecLimits::default(), limits, &control)
    };
    assert!(matches!(
        decode(b"[[1,2,3],[1]]"),
        Err(wire::CompoundCodecError::Data(DataError::ListLimit {
            index: 0,
            limit: 2
        }))
    ));
    assert!(matches!(
        decode(b"[[1,2],[3,4]]"),
        Err(wire::CompoundCodecError::Data(DataError::TotalListLimit {
            index: 1,
            limit: 3
        }))
    ));
    assert!(matches!(
        wire::decode_arguments(
            &contract,
            b"[[1],[2]]",
            CodecLimits {
                max_request_bytes: 4,
                ..CodecLimits::default()
            },
            limits,
            &control
        ),
        Err(wire::CompoundCodecError::Scalar(CodecError::RequestLimit {
            limit: 4
        }))
    ));
    let program = echo_source("[1]");
    let contract = CompoundContract::from_checked(&program, &program.functions()[0]).unwrap();
    let result = DataReturn::Value(ints(&[1, 2]));
    assert!(matches!(
        wire::encode_return(
            &contract,
            &result,
            CodecLimits {
                max_response_bytes: 4,
                ..CodecLimits::default()
            },
            limits,
            &control
        ),
        Err(wire::CompoundCodecError::Scalar(
            CodecError::ResponseLimit { limit: 4 }
        ))
    ));
    assert!(
        wire::encode_return(
            &contract,
            &DataReturn::Value(ints(&[1, 2, 3])),
            CodecLimits::default(),
            limits,
            &control
        )
        .is_err()
    );
}

#[test]
fn malformed_list_return_is_rejected_without_serializing() {
    let program = echo_source("[1]");
    let contract = CompoundContract::from_checked(&program, &program.functions()[0]).unwrap();
    let control = control();
    let result = DataReturn::Value(DataValue::List {
        element: ScalarKind::Int,
        items: vec![ScalarValue::Text("synthetic".into())],
    });
    assert!(matches!(
        wire::encode_return(
            &contract,
            &result,
            CodecLimits::default(),
            RuntimeLimits::default(),
            &control
        ),
        Err(wire::CompoundCodecError::Data(DataError::ElementType {
            index: 0,
            item: 0,
            ..
        }))
    ));
}

#[test]
fn control_and_foreign_handles_fail_before_evaluation() {
    let program = echo_source("[1]");
    let root = &program.functions()[0];
    let bundle = CompoundBundle::new(&program, &[root]).unwrap();
    let other = CompoundBundle::new(&program, &[root]).unwrap();
    let entry = bundle.entrypoint(root).unwrap();
    let token = CancellationToken::new();
    let control = InvocationControl::new(token.clone(), Instant::now() + Duration::from_secs(60));
    let report = other.invoke(&entry, vec![ints(&[1])], RuntimeLimits::default(), &control);
    assert_eq!(report.outcome, Err(InvokeError::ForeignEntrypoint.into()));
    assert!(report.usage.is_none());
    token.cancel();
    let report = bundle.invoke(&entry, vec![ints(&[1])], RuntimeLimits::default(), &control);
    assert_eq!(
        report.outcome,
        Err(DataError::Control(ControlExit::Cancelled).into())
    );
    assert!(report.usage.is_none());
    assert!(
        wire::decode_arguments(
            entry.contract(),
            b"[[1]]",
            CodecLimits::default(),
            RuntimeLimits::default(),
            &control
        )
        .is_err()
    );
    let expired = InvocationControl::new(CancellationToken::new(), Instant::now());
    let report = bundle.invoke(&entry, vec![ints(&[1])], RuntimeLimits::default(), &expired);
    assert_eq!(
        report.outcome,
        Err(DataError::Control(ControlExit::DeadlineExceeded).into())
    );
    assert!(report.usage.is_none());
}

#[test]
fn admission_rejects_duplicate_foreign_and_transitively_effectful_functions() {
    let program = checked(
        "fn hidden():\n    show 99\n    return 1\nfn root(items):\n    return items[0] + hidden()\nx = root([1])",
    );
    let root = &program.functions()[1];
    assert!(matches!(
        CompoundBundle::new(&program, &[root]),
        Err(CompoundInvokeError::Admission(
            InvokeError::PotentialEffect(Effect::ConsoleWrite)
        ))
    ));
    let program = echo_source("[1]");
    let root = &program.functions()[0];
    assert!(matches!(
        CompoundBundle::new(&program, &[root, root]),
        Err(CompoundInvokeError::Admission(
            InvokeError::DuplicateEntrypoint
        ))
    ));
    let foreign = echo_source("[1]");
    assert!(matches!(
        CompoundBundle::new(&program, &[&foreign.functions()[0]]),
        Err(CompoundInvokeError::Data(DataError::ForeignFunction))
    ));
    let bundle = CompoundBundle::new(&program, &[]).unwrap();
    assert!(matches!(
        bundle.entrypoint(root),
        Err(CompoundInvokeError::Admission(InvokeError::NotAllowlisted))
    ));
}
