//! F6c.1 / E1a: checked scalar contracts, without invocation or I/O.

use absoluta_core::backend_contract::{
    ContractError, ReturnKind, ScalarContract, ScalarKind, ScalarReturn, ScalarValue,
};
use absoluta_core::{
    CheckedProgram, FileId, FiniteFloat, ResolvedProgram, RuntimeLimits, SourceFile, Value,
    analyze_program, check_program, lower_program, parse_program, resolve_program,
};

fn resolved(text: &str) -> ResolvedProgram {
    let source = SourceFile::from_bytes(
        FileId::new(1),
        "contract.abs".into(),
        text.as_bytes().to_vec(),
    )
    .unwrap();
    resolve_program(lower_program(parse_program(&source).unwrap())).unwrap()
}

fn checked(text: &str) -> CheckedProgram {
    check_program(resolved(text)).unwrap()
}

fn contract(program: &CheckedProgram, index: usize) -> Result<ScalarContract, ContractError> {
    ScalarContract::from_checked(program, &program.functions()[index])
}

const MULTIPLY: &str = "fn multiply(int a, int b) -> int:\n    a * b\n";
const TEXT_PAIR: &str = "fn join(text a, text b) -> text:\n    a + b\n";

fn text_pair(a: &str, b: &str) -> Vec<ScalarValue> {
    vec![ScalarValue::Text(a.into()), ScalarValue::Text(b.into())]
}

#[test]
fn snapshots_existing_checked_signatures_without_executing_top_level() {
    let program = checked(
        "fn whole(int n) -> int:\n    n\nfn decimal(float n) -> float:\n    n\nfn label(text n) -> text:\n    n\nfn flag(bool n) -> bool:\n    n\nfn noop():\n    return\nshow 7",
    );
    for (index, kind) in [
        ScalarKind::Int,
        ScalarKind::Float,
        ScalarKind::Text,
        ScalarKind::Bool,
    ]
    .into_iter()
    .enumerate()
    {
        let descriptor = contract(&program, index).unwrap();
        assert_eq!(descriptor.parameters(), &[kind]);
        assert_eq!(descriptor.return_kind(), ReturnKind::Scalar(kind));
    }

    let unit = contract(&program, 4).unwrap();
    assert!(unit.parameters().is_empty());
    assert_eq!(unit.return_kind(), ReturnKind::Unit);
    assert!(!program.statements().is_empty());
}

#[test]
fn accepts_every_supported_scalar_result() {
    let program = checked(
        "fn whole(int n) -> int:\n    n\nfn decimal(float n) -> float:\n    n\nfn label(text n) -> text:\n    n\nfn flag(bool n) -> bool:\n    n",
    );
    let float = FiniteFloat::new(0.25).unwrap();
    for (index, runtime, expected) in [
        (0, Value::Int(7), ScalarValue::Int(7)),
        (1, Value::Float(float), ScalarValue::Float(float)),
        (
            2,
            Value::Text("fictício".into()),
            ScalarValue::Text("fictício".into()),
        ),
        (3, Value::Bool(true), ScalarValue::Bool(true)),
    ] {
        let descriptor = contract(&program, index).unwrap();
        assert_eq!(
            descriptor.validate_return(runtime, &RuntimeLimits::default()),
            Ok(ScalarReturn::Scalar(expected))
        );
    }
}

#[test]
fn permits_checked_inferred_metadata_without_claiming_exportability() {
    let program = checked("fn twice(n):\n    return n * 2\nx = twice(3)");
    let explicit = checked("fn twice(int n) -> int:\n    n * 2");
    assert_eq!(
        contract(&program, 0).unwrap(),
        contract(&explicit, 0).unwrap()
    );
}

#[test]
fn rejects_same_id_from_another_checked_program_or_analysis_preview() {
    let program = checked(MULTIPLY);
    let other = checked(MULTIPLY);
    let preview = analyze_program(resolved(MULTIPLY)).unwrap();
    assert_eq!(program.functions()[0].id(), other.functions()[0].id());

    for foreign in [&other.functions()[0], &preview.functions()[0]] {
        assert_eq!(
            ScalarContract::from_checked(&program, foreign),
            Err(ContractError::ForeignFunction)
        );
    }
    assert!(contract(&program, 0).is_ok());
}

#[test]
fn rejects_list_parameters_and_list_returns_without_changing_the_language() {
    let program = checked(
        "fn first(items):\n    return items[0]\nx = first([1])\nfn make():\n    return [1, 2]\ny = make()",
    );
    assert_eq!(
        contract(&program, 0),
        Err(ContractError::UnsupportedParameter { index: 0 })
    );
    assert_eq!(contract(&program, 1), Err(ContractError::UnsupportedReturn));
}

#[test]
fn owned_values_roundtrip_without_coercion_or_loss() {
    let float = FiniteFloat::new(1.25).unwrap();
    let extreme_float = FiniteFloat::new(f64::MAX).unwrap();
    for (runtime, expected) in [
        (Value::Int(i64::MIN), ScalarValue::Int(i64::MIN)),
        (Value::Int(i64::MAX), ScalarValue::Int(i64::MAX)),
        (Value::Float(float), ScalarValue::Float(float)),
        (
            Value::Float(extreme_float),
            ScalarValue::Float(extreme_float),
        ),
        (
            Value::Text("estoque 🧪".into()),
            ScalarValue::Text("estoque 🧪".into()),
        ),
        (Value::Bool(false), ScalarValue::Bool(false)),
        (Value::Bool(true), ScalarValue::Bool(true)),
    ] {
        let scalar = ScalarValue::try_from(runtime).unwrap();
        assert_eq!(scalar, expected);
        assert_eq!(
            ScalarValue::try_from(Value::from(scalar)).unwrap(),
            expected
        );
    }

    assert_eq!(
        ScalarValue::try_from(Value::Unit),
        Err(ContractError::NonScalarValue)
    );
}

#[test]
fn accepts_only_exact_arity_and_argument_types() {
    let program = checked(MULTIPLY);
    let descriptor = contract(&program, 0).unwrap();
    let limits = RuntimeLimits::default();

    assert_eq!(
        descriptor.prepare_arguments(vec![ScalarValue::Int(3), ScalarValue::Int(7)], &limits),
        Ok(vec![Value::Int(3), Value::Int(7)])
    );
    for size in [0, 1, 3] {
        let values = (0..size).map(|_| ScalarValue::Int(1)).collect();
        assert_eq!(
            descriptor.prepare_arguments(values, &limits),
            Err(ContractError::Arity {
                expected: 2,
                actual: size,
            })
        );
    }
    assert_eq!(
        descriptor.prepare_arguments(
            vec![
                ScalarValue::Int(3),
                ScalarValue::Float(FiniteFloat::new(7.0).unwrap()),
            ],
            &limits,
        ),
        Err(ContractError::ArgumentType {
            index: 1,
            expected: ScalarKind::Int,
            actual: ScalarKind::Float,
        })
    );
    assert_eq!(
        descriptor.prepare_arguments(
            vec![ScalarValue::Int(3), ScalarValue::Text("7".into())],
            &limits,
        ),
        Err(ContractError::ArgumentType {
            index: 1,
            expected: ScalarKind::Int,
            actual: ScalarKind::Text,
        })
    );
}

#[test]
fn text_arguments_use_utf8_byte_limits_and_aggregate_budget() {
    let program = checked(TEXT_PAIR);
    let descriptor = contract(&program, 0).unwrap();
    let limits = RuntimeLimits {
        max_text_bytes: 4,
        max_total_text_bytes: 5,
        ..RuntimeLimits::default()
    };

    assert_eq!(
        descriptor.prepare_arguments(text_pair("🧪", "a"), &limits),
        Ok(vec![Value::Text("🧪".into()), Value::Text("a".into())])
    );
    assert_eq!(
        descriptor.prepare_arguments(text_pair("🧪a", ""), &limits),
        Err(ContractError::ArgumentTextLimit { index: 0, limit: 4 })
    );
    assert_eq!(
        descriptor.prepare_arguments(text_pair("éé", "é"), &limits),
        Err(ContractError::TotalArgumentTextLimit { index: 1, limit: 5 })
    );
}

#[test]
fn zero_text_budget_allows_empty_strings_and_rejects_nonempty_strings() {
    let program = checked(TEXT_PAIR);
    let descriptor = contract(&program, 0).unwrap();
    let limits = RuntimeLimits {
        max_text_bytes: 0,
        max_total_text_bytes: 0,
        ..RuntimeLimits::default()
    };
    assert_eq!(
        descriptor.prepare_arguments(text_pair("", ""), &limits),
        Ok(vec![Value::Text(String::new()), Value::Text(String::new())])
    );
    assert_eq!(
        descriptor.prepare_arguments(text_pair("x", ""), &limits),
        Err(ContractError::ArgumentTextLimit { index: 0, limit: 0 })
    );
}

#[test]
fn verifies_result_types_and_unit_only_as_return() {
    let program = checked(MULTIPLY);
    let descriptor = contract(&program, 0).unwrap();
    let limits = RuntimeLimits::default();

    assert_eq!(
        descriptor.validate_return(Value::Int(21), &limits),
        Ok(ScalarReturn::Scalar(ScalarValue::Int(21)))
    );
    assert_eq!(
        descriptor.validate_return(Value::Bool(true), &limits),
        Err(ContractError::ReturnType {
            expected: ReturnKind::Scalar(ScalarKind::Int),
            actual: Some(ReturnKind::Scalar(ScalarKind::Bool)),
        })
    );
    assert_eq!(
        descriptor.validate_return(Value::Unit, &limits),
        Err(ContractError::ReturnType {
            expected: ReturnKind::Scalar(ScalarKind::Int),
            actual: Some(ReturnKind::Unit),
        })
    );

    let unit_program = checked("fn noop():\n    return");
    let unit = contract(&unit_program, 0).unwrap();
    assert_eq!(unit.prepare_arguments(vec![], &limits), Ok(vec![]));
    assert_eq!(
        unit.validate_return(Value::Unit, &limits),
        Ok(ScalarReturn::Unit)
    );
    assert_eq!(
        unit.validate_return(Value::Int(0), &limits),
        Err(ContractError::ReturnType {
            expected: ReturnKind::Unit,
            actual: Some(ReturnKind::Scalar(ScalarKind::Int)),
        })
    );
}

#[test]
fn returned_text_is_bounded_and_errors_contain_no_payload() {
    let program = checked(TEXT_PAIR);
    let descriptor = contract(&program, 0).unwrap();
    let limits = RuntimeLimits {
        max_text_bytes: 8,
        max_total_text_bytes: 4,
        ..RuntimeLimits::default()
    };

    assert_eq!(
        descriptor.validate_return(Value::Text("🧪".into()), &limits),
        Ok(ScalarReturn::Scalar(ScalarValue::Text("🧪".into())))
    );
    let error = descriptor
        .validate_return(Value::Text("synthetic private fixture".into()), &limits)
        .unwrap_err();
    assert_eq!(error, ContractError::ReturnTextLimit { limit: 4 });
    assert!(!format!("{error:?}").contains("synthetic"));
}

#[test]
fn scalar_metadata_and_owned_values_are_shareable_types() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<ScalarContract>();
    assert_send_sync::<ScalarValue>();
    assert_send_sync::<ScalarReturn>();
}
