//! E2a/E2b local-only invocation. Every fixture and value is synthetic.

use absoluta_core::backend_contract::{ContractError, ScalarKind, ScalarReturn, ScalarValue};
use absoluta_core::backend_invoke::{InvokeError, PureBundle, PureEntrypoint};
use absoluta_core::{
    CheckedProgram, DiagnosticCode, Effect, FileId, FiniteFloat, ResolvedProgram, RuntimeLimits,
    SourceFile, analyze_effects, analyze_program, check_program, check_program_for_ai_simulation,
    check_program_for_simulation, lower_program, parse_program, resolve_program,
};

fn resolved(text: &str) -> ResolvedProgram {
    let source = SourceFile::from_bytes(
        FileId::new(1),
        "synthetic.abs".into(),
        text.as_bytes().to_vec(),
    )
    .unwrap();
    resolve_program(lower_program(parse_program(&source).unwrap())).unwrap()
}

fn checked(text: &str) -> CheckedProgram {
    check_program(resolved(text)).unwrap()
}

const MULTIPLY: &str = "fn multiply(int a, int b) -> int:\n    a * b\n";
const STOCK: &str = "fn remaining(int quantity, int reserved) -> int:\n    local = quantity - reserved\n    local\nfn available(int quantity, int reserved) -> bool:\n    remaining(quantity, reserved) > 0";

fn integer(n: i64) -> ScalarReturn {
    ScalarReturn::Scalar(ScalarValue::Int(n))
}

fn pair(a: i64, b: i64) -> Vec<ScalarValue> {
    vec![ScalarValue::Int(a), ScalarValue::Int(b)]
}

#[test]
fn invokes_checked_scalar_without_any_top_level() {
    let program = checked(MULTIPLY);
    assert!(program.statements().is_empty());
    let function = &program.functions()[0];
    let bundle = PureBundle::new(&program, &[function]).unwrap();
    let entry = bundle.entrypoint(function).unwrap();
    assert_eq!(
        entry.contract().parameters(),
        &[ScalarKind::Int, ScalarKind::Int]
    );
    assert_eq!(
        bundle.invoke(&entry, pair(6, 7), RuntimeLimits::default()),
        Ok(integer(42))
    );
}

#[test]
fn skips_failing_top_level_code() {
    let program = checked(&format!("{MULTIPLY}x = 1 / 0"));
    assert_eq!(program.slot_types().len(), 1);
    let function = &program.functions()[0];
    let bundle = PureBundle::new(&program, &[function]).unwrap();
    let entry = bundle.entrypoint(function).unwrap();
    // The top-level division would fail if evaluated at all.
    assert_eq!(
        bundle.invoke(&entry, pair(4, 5), RuntimeLimits::default()),
        Ok(integer(20))
    );
}

#[test]
fn evaluates_nested_pure_functions_with_fresh_locals() {
    let program = checked(STOCK);
    let function = &program.functions()[1];
    let bundle = PureBundle::new(&program, &[function]).unwrap();
    let entry = bundle.entrypoint(function).unwrap();
    for (quantity, reserved, expected) in [(10, 3, true), (2, 2, false), (3, 5, false)] {
        assert_eq!(
            bundle.invoke(&entry, pair(quantity, reserved), RuntimeLimits::default()),
            Ok(ScalarReturn::Scalar(ScalarValue::Bool(expected)))
        );
    }
    // Internal calls work without allowlisting the helper as an external entry.
    assert!(matches!(
        bundle.entrypoint(&program.functions()[0]),
        Err(InvokeError::NotAllowlisted)
    ));
}

#[test]
fn returns_all_scalar_types_and_unit_without_coercion() {
    let program = checked(
        "fn whole(int n) -> int:\n    n\nfn decimal(float n) -> float:\n    n\nfn label(text n) -> text:\n    n\nfn flag(bool n) -> bool:\n    n\nfn noop():\n    return",
    );
    let declarations: Vec<_> = program.functions().iter().collect();
    let bundle = PureBundle::new(&program, &declarations).unwrap();
    let float = FiniteFloat::new(1.25).unwrap();
    for (index, input, expected) in [
        (0, ScalarValue::Int(i64::MIN), ScalarValue::Int(i64::MIN)),
        (1, ScalarValue::Float(float), ScalarValue::Float(float)),
        (
            2,
            ScalarValue::Text("estoque 🧪".into()),
            ScalarValue::Text("estoque 🧪".into()),
        ),
        (3, ScalarValue::Bool(false), ScalarValue::Bool(false)),
    ] {
        let entry = bundle.entrypoint(declarations[index]).unwrap();
        assert_eq!(
            bundle.invoke(&entry, vec![input], RuntimeLimits::default()),
            Ok(ScalarReturn::Scalar(expected))
        );
    }
    let entry = bundle.entrypoint(declarations[4]).unwrap();
    assert_eq!(
        bundle.invoke(&entry, vec![], RuntimeLimits::default()),
        Ok(ScalarReturn::Unit)
    );
}

#[test]
fn rejects_invalid_arguments_before_running_any_code() {
    let program = checked(MULTIPLY);
    let function = &program.functions()[0];
    let bundle = PureBundle::new(&program, &[function]).unwrap();
    let entry = bundle.entrypoint(function).unwrap();
    let limits = RuntimeLimits {
        max_steps: 0,
        ..RuntimeLimits::default()
    };
    assert_eq!(
        bundle.invoke(&entry, vec![], limits),
        Err(InvokeError::Contract(ContractError::Arity {
            expected: 2,
            actual: 0,
        }))
    );
    assert_eq!(
        bundle.invoke(
            &entry,
            vec![ScalarValue::Int(1), ScalarValue::Bool(true)],
            limits
        ),
        Err(InvokeError::Contract(ContractError::ArgumentType {
            index: 1,
            expected: ScalarKind::Int,
            actual: ScalarKind::Bool,
        }))
    );
}

#[test]
fn rejects_handle_from_another_bundle_even_with_the_same_program() {
    let program = checked(MULTIPLY);
    let function = &program.functions()[0];
    let one = PureBundle::new(&program, &[function]).unwrap();
    let two = PureBundle::new(&program, &[function]).unwrap();
    let empty = PureBundle::new(&program, &[]).unwrap();
    let entry = one.entrypoint(function).unwrap();
    assert_eq!(
        two.invoke(&entry, pair(3, 4), RuntimeLimits::default()),
        Err(InvokeError::ForeignEntrypoint)
    );
    assert_eq!(
        empty.invoke(&entry, pair(3, 4), RuntimeLimits::default()),
        Err(InvokeError::ForeignEntrypoint)
    );
    assert!(matches!(
        empty.entrypoint(function),
        Err(InvokeError::NotAllowlisted)
    ));
}

#[test]
fn rejects_foreign_and_duplicate_declarations() {
    let program = checked(MULTIPLY);
    let other = checked(MULTIPLY);
    let preview = analyze_program(resolved(MULTIPLY)).unwrap();
    let function = &program.functions()[0];
    assert!(matches!(
        PureBundle::new(&program, &[function, function]),
        Err(InvokeError::DuplicateEntrypoint)
    ));
    let bundle = PureBundle::new(&program, &[function]).unwrap();
    for foreign in [&other.functions()[0], &preview.functions()[0]] {
        assert!(matches!(
            PureBundle::new(&program, &[foreign]),
            Err(InvokeError::Contract(ContractError::ForeignFunction))
        ));
        assert!(matches!(
            bundle.entrypoint(foreign),
            Err(InvokeError::Contract(ContractError::ForeignFunction))
        ));
    }
}

#[test]
fn rejects_unsupported_compound_entrypoint_signature() {
    let program = checked("fn make():\n    return [1, 2]");
    assert!(matches!(
        PureBundle::new(&program, &[&program.functions()[0]]),
        Err(InvokeError::Contract(ContractError::UnsupportedReturn))
    ));
}

#[test]
fn admits_pure_roots_but_rejects_unused_effects_if_allowlisted() {
    for (declaration, effect) in [
        ("fn hidden():\n    show 9", Effect::ConsoleWrite),
        ("fn hidden():\n    ask int n", Effect::ConsoleRead),
        (
            "fn hidden():\n    return read(\"synthetic.txt\")",
            Effect::FileRead,
        ),
        (
            "fn hidden():\n    save \"synthetic\" to: \"out.txt\"",
            Effect::FileWriteNew,
        ),
    ] {
        let program = checked(&format!("{MULTIPLY}{declaration}"));
        assert!(analyze_effects(&program).unwrap().is_empty());
        let pure = &program.functions()[0];
        let hidden = &program.functions()[1];
        let bundle = PureBundle::new(&program, &[pure]).unwrap();
        let entry = bundle.entrypoint(pure).unwrap();
        assert_eq!(
            bundle.invoke(&entry, pair(6, 7), RuntimeLimits::default()),
            Ok(integer(42))
        );
        assert!(matches!(
            bundle.entrypoint(hidden),
            Err(InvokeError::NotAllowlisted)
        ));
        for allowed in [vec![hidden], vec![pure, hidden], vec![hidden, pure]] {
            assert!(matches!(
                PureBundle::new(&program, &allowed),
                Err(InvokeError::PotentialEffect(actual)) if actual == effect
            ));
        }
    }
}

#[test]
fn rejects_indirect_conditional_and_short_circuit_effects() {
    let program = checked(
        "fn hidden():\n    ask bool n\n    return n\nfn indirect() -> bool:\n    hidden()\nfn choose(cond):\n    if cond:\n        return false and indirect()\n    else:\n        return false",
    );
    assert!(analyze_effects(&program).unwrap().is_empty());
    assert!(matches!(
        PureBundle::new(&program, &[&program.functions()[2]]),
        Err(InvokeError::PotentialEffect(Effect::ConsoleRead))
    ));
}

#[test]
fn skips_top_level_effect_without_granting_authority() {
    let program = checked(&format!("{MULTIPLY}show 9"));
    assert_eq!(
        analyze_effects(&program).unwrap()[0].effect,
        Effect::ConsoleWrite
    );
    let pure = &program.functions()[0];
    let bundle = PureBundle::new(&program, &[pure]).unwrap();
    let entry = bundle.entrypoint(pure).unwrap();
    assert_eq!(
        bundle.invoke(&entry, pair(6, 7), RuntimeLimits::default()),
        Ok(integer(42))
    );
}

#[test]
fn rejects_effects_in_arguments_and_after_a_return() {
    let program = checked(
        "fn hidden():\n    ask int n\n    return n\nfn pass(int n) -> int:\n    n\nfn caller() -> int:\n    pass(hidden())\nfn late() -> int:\n    return 7\n    show 9",
    );
    for (index, effect) in [(2, Effect::ConsoleRead), (3, Effect::ConsoleWrite)] {
        assert!(matches!(
            PureBundle::new(&program, &[&program.functions()[index]]),
            Err(InvokeError::PotentialEffect(actual)) if actual == effect
        ));
    }
}

#[test]
fn rejects_table_and_ai_simulation_checked_artifacts() {
    let table = check_program_for_simulation(resolved(&format!(
        "{MULTIPLY}read data from: \"input.csv\" columns:\n    int quantity"
    )))
    .unwrap();
    assert!(matches!(
        PureBundle::new(&table, &[&table.functions()[0]]),
        Err(InvokeError::UnsupportedProgram(
            DiagnosticCode::UnsupportedFeature
        ))
    ));
    let ai = check_program_for_ai_simulation(resolved(&format!(
        "{MULTIPLY}read chamados from: \"entrada/chamados.csv\" columns:\n    text id\n    text texto\nclassificados = ai.classify chamados column: \"texto\" into: [\"Financeiro\", \"Suporte\", \"Outros\"] as: \"categoria\" fallback: \"Outros\""
    )))
    .unwrap();
    assert!(matches!(
        PureBundle::new(&ai, &[&ai.functions()[0]]),
        Err(InvokeError::UnsupportedProgram(_))
    ));
}

#[test]
fn charges_input_text_and_copies_to_one_budget() {
    let program = checked("fn identity(text n) -> text:\n    n");
    let function = &program.functions()[0];
    let bundle = PureBundle::new(&program, &[function]).unwrap();
    let entry = bundle.entrypoint(function).unwrap();
    let text = || vec![ScalarValue::Text("é".into())];
    let limits = RuntimeLimits {
        max_text_bytes: 2,
        max_total_text_bytes: 3,
        ..RuntimeLimits::default()
    };
    assert_eq!(
        bundle.invoke(&entry, text(), limits),
        Err(InvokeError::Runtime(DiagnosticCode::RuntimeLimit))
    );
    let limits = RuntimeLimits {
        max_total_text_bytes: 4,
        ..limits
    };
    assert_eq!(
        bundle.invoke(&entry, text(), limits),
        Ok(ScalarReturn::Scalar(ScalarValue::Text("é".into())))
    );
    let limits = RuntimeLimits {
        max_text_bytes: 1,
        ..limits
    };
    assert_eq!(
        bundle.invoke(&entry, text(), limits),
        Err(InvokeError::Contract(ContractError::ArgumentTextLimit {
            index: 0,
            limit: 1,
        }))
    );
}

#[test]
fn enforces_root_frame_nested_call_and_step_limits() {
    let program = checked(STOCK);
    let function = &program.functions()[1];
    let bundle = PureBundle::new(&program, &[function]).unwrap();
    let entry = bundle.entrypoint(function).unwrap();
    for limits in [
        RuntimeLimits {
            max_steps: 0,
            ..RuntimeLimits::default()
        },
        RuntimeLimits {
            max_steps: 1,
            ..RuntimeLimits::default()
        },
        RuntimeLimits {
            max_call_depth: 0,
            ..RuntimeLimits::default()
        },
        RuntimeLimits {
            max_call_depth: 1,
            ..RuntimeLimits::default()
        },
    ] {
        assert_eq!(
            bundle.invoke(&entry, pair(9, 4), limits),
            Err(InvokeError::Runtime(DiagnosticCode::RuntimeLimit))
        );
    }
    assert_eq!(
        bundle.invoke(&entry, pair(9, 4), RuntimeLimits::default()),
        Ok(ScalarReturn::Scalar(ScalarValue::Bool(true)))
    );
}

#[test]
fn allows_pure_internal_lists_but_still_enforces_list_budgets() {
    let program = checked("fn item_count() -> int:\n    len([1, 2, 3])");
    let function = &program.functions()[0];
    let bundle = PureBundle::new(&program, &[function]).unwrap();
    let entry = bundle.entrypoint(function).unwrap();
    let limits = RuntimeLimits {
        max_list_items: 2,
        ..RuntimeLimits::default()
    };
    assert_eq!(
        bundle.invoke(&entry, vec![], limits),
        Err(InvokeError::Runtime(DiagnosticCode::RuntimeLimit))
    );
    assert_eq!(
        bundle.invoke(&entry, vec![], RuntimeLimits::default()),
        Ok(integer(3))
    );
}

#[test]
fn preserves_runtime_errors_and_recovers_on_next_call() {
    let program = checked("fn divide(int n) -> int:\n    100 / n");
    let function = &program.functions()[0];
    let bundle = PureBundle::new(&program, &[function]).unwrap();
    let entry = bundle.entrypoint(function).unwrap();
    let limits = RuntimeLimits::default();
    assert_eq!(
        bundle.invoke(&entry, vec![ScalarValue::Int(0)], limits),
        Err(InvokeError::Runtime(DiagnosticCode::DivisionByZero))
    );
    assert_eq!(
        bundle.invoke(&entry, vec![ScalarValue::Int(4)], limits),
        Ok(integer(25))
    );
    let program = checked(MULTIPLY);
    let function = &program.functions()[0];
    let bundle = PureBundle::new(&program, &[function]).unwrap();
    let entry = bundle.entrypoint(function).unwrap();
    assert_eq!(
        bundle.invoke(&entry, pair(i64::MAX, 2), limits),
        Err(InvokeError::Runtime(DiagnosticCode::ArithmeticOverflow))
    );
    assert_eq!(bundle.invoke(&entry, pair(2, 3), limits), Ok(integer(6)));
}

#[test]
fn shares_the_actual_bundle_and_entrypoint_across_isolated_threads() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<CheckedProgram>();
    assert_send_sync::<PureBundle<'_>>();
    assert_send_sync::<PureEntrypoint<'_>>();
    let program = checked(MULTIPLY);
    let function = &program.functions()[0];
    let bundle = PureBundle::new(&program, &[function]).unwrap();
    let entry = bundle.entrypoint(function).unwrap();
    std::thread::scope(|scope| {
        let (bundle, entry) = (&bundle, &entry);
        let workers: Vec<_> = [i64::MAX, 1, 3, 11, 42]
            .into_iter()
            .map(|n| {
                scope.spawn(move || bundle.invoke(entry, pair(n, 2), RuntimeLimits::default()))
            })
            .collect();
        for (worker, expected) in workers.into_iter().zip([
            Err(InvokeError::Runtime(DiagnosticCode::ArithmeticOverflow)),
            Ok(integer(2)),
            Ok(integer(6)),
            Ok(integer(22)),
            Ok(integer(84)),
        ]) {
            assert_eq!(worker.join().unwrap(), expected);
        }
    });
}
