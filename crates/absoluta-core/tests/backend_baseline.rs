//! F6c.0 / E0: characterize the existing checked-program boundary.
//! These tests intentionally use only the current language and execution API.

use std::sync::Arc;

use absoluta_core::{
    CapabilitySet, CheckedProgram, Condition, Diagnostic, DiagnosticCode, Effect, FileId,
    InputError, ResolvedProgram, RuntimeHost, RuntimeLimits, SourceFile, Type, analyze_effects,
    check_program, check_program_for_simulation, lower_program, parse_program, resolve_program,
    run_program_with_capabilities,
};

const PURE: &str = "fn multiply(int a, int b) -> int:\n    a * b\n";
const EFFECTFUL: &str =
    "fn hidden():\n    show 9\n    return 9\nfn indirect():\n    return hidden()\n";

fn resolved(text: &str) -> Result<ResolvedProgram, Diagnostic> {
    let source = SourceFile::from_bytes(
        FileId::new(1),
        "backend.abs".into(),
        text.as_bytes().to_vec(),
    )
    .unwrap();
    resolve_program(lower_program(parse_program(&source)?))
}

fn checked(text: &str) -> Result<CheckedProgram, Diagnostic> {
    check_program(resolved(text)?)
}

#[derive(Default)]
struct MemoryHost {
    input: Option<Vec<u8>>,
    output: String,
    reads: usize,
}

impl RuntimeHost for MemoryHost {
    fn emit_output(&mut self, text: &str) -> Result<(), String> {
        self.output.push_str(text);
        Ok(())
    }

    fn read_input(&mut self, _max_bytes: usize) -> Result<Option<Vec<u8>>, InputError> {
        self.reads += 1;
        Ok(self.input.take())
    }
}

#[test]
fn checked_function_has_signature_without_executable_top_level() {
    let program = checked(PURE).unwrap();
    assert!(program.statements().is_empty());
    assert!(program.slot_types().is_empty());
    assert_eq!(program.functions().len(), 1);

    let function = &program.functions()[0];
    assert_eq!(function.name(), "multiply");
    assert_eq!(function.parameter_types(), &[Type::Int, Type::Int]);
    assert_eq!(function.return_type(), Type::Int);
    assert_eq!(&function.slot_types()[..2], &[Type::Int, Type::Int]);

    let mut host = MemoryHost::default();
    run_program_with_capabilities(
        &program,
        &mut host,
        RuntimeLimits::default(),
        CapabilitySet::none(),
    )
    .unwrap();
    assert_eq!(host.reads, 0);
    assert!(host.output.is_empty());
}

#[test]
fn legacy_effect_analysis_is_rooted_at_top_level() {
    let unused = checked(&format!("{PURE}{EFFECTFUL}x = multiply(2, 3)")).unwrap();
    assert!(analyze_effects(&unused).unwrap().is_empty());

    let reachable = checked(&format!("{PURE}{EFFECTFUL}x = indirect()")).unwrap();
    let requirements = analyze_effects(&reachable).unwrap();
    assert_eq!(requirements.len(), 1);
    assert_eq!(requirements[0].effect, Effect::ConsoleWrite);
    assert_eq!(requirements[0].condition, Condition::Always);
}

#[test]
fn effect_analysis_includes_a_potential_indirect_call() {
    let program = checked(&format!(
        "{EFFECTFUL}fn choose(flag):\n    if flag:\n        return indirect()\n    return 0\nx = choose(false)"
    ))
    .unwrap();
    let requirements = analyze_effects(&program).unwrap();
    assert_eq!(requirements.len(), 1);
    assert_eq!(requirements[0].effect, Effect::ConsoleWrite);
    assert_eq!(requirements[0].condition, Condition::May);
}

#[test]
fn missing_transitive_grant_denies_before_any_top_level_output() {
    let program = checked(
        "fn read_number():\n    ask int number\n    return number\nfn indirect():\n    return read_number()\nshow 42\nx = indirect()",
    )
    .unwrap();
    let mut host = MemoryHost {
        input: Some(b"17".to_vec()),
        ..MemoryHost::default()
    };
    let error = run_program_with_capabilities(
        &program,
        &mut host,
        RuntimeLimits::default(),
        CapabilitySet::none().with(Effect::ConsoleWrite),
    )
    .unwrap_err();
    assert_eq!(error.code, DiagnosticCode::CapabilityDenied);
    assert!(host.output.is_empty());
    assert_eq!(host.reads, 0);
    assert_eq!(host.input, Some(b"17".to_vec()));
}

#[test]
fn checked_scalar_signature_rejects_wrong_arity_and_type() {
    for (call, code) in [
        ("x = multiply(2)", DiagnosticCode::InvalidSignature),
        ("x = multiply(2, 3, 4)", DiagnosticCode::InvalidSignature),
        ("x = multiply(2, true)", DiagnosticCode::TypeMismatch),
    ] {
        let error = checked(&format!("{PURE}{call}")).unwrap_err();
        assert_eq!(error.code, code);
        assert!(error.primary_span.is_some());
    }
}

#[test]
fn simulation_checked_tables_cannot_use_the_ordinary_runtime() {
    let program = check_program_for_simulation(
        resolved("read data from: \"input.csv\" columns:\n    int quantity\nshow data").unwrap(),
    )
    .unwrap();
    let mut host = MemoryHost::default();
    let error = run_program_with_capabilities(
        &program,
        &mut host,
        RuntimeLimits::default(),
        CapabilitySet::console(),
    )
    .unwrap_err();
    assert_eq!(error.code, DiagnosticCode::UnsupportedFeature);
    assert_eq!(host.reads, 0);
    assert!(host.output.is_empty());
}

#[test]
fn checked_program_is_send_sync_and_legacy_runs_isolate_hosts() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<CheckedProgram>();

    let program = Arc::new(checked(&format!("{PURE}ask int n\nshow multiply(n, 2)")).unwrap());
    let workers: Vec<_> = [1_i64, 3, 11, 42]
        .into_iter()
        .map(|input| {
            let program = Arc::clone(&program);
            std::thread::spawn(move || {
                let mut host = MemoryHost {
                    input: Some(input.to_string().into_bytes()),
                    ..MemoryHost::default()
                };
                run_program_with_capabilities(
                    &program,
                    &mut host,
                    RuntimeLimits::default(),
                    CapabilitySet::console(),
                )
                .unwrap();
                assert_eq!(host.reads, 1);
                host.output
            })
        })
        .collect();
    for (worker, expected) in workers.into_iter().zip(["2\n", "6\n", "22\n", "84\n"]) {
        assert_eq!(worker.join().unwrap(), expected);
    }
}

#[test]
fn a_failed_legacy_run_does_not_poison_the_next_run() {
    let program = checked(&format!("{PURE}ask int n\nshow multiply(n, 2)")).unwrap();
    let mut failed = MemoryHost {
        input: Some(i64::MAX.to_string().into_bytes()),
        ..MemoryHost::default()
    };
    let error = run_program_with_capabilities(
        &program,
        &mut failed,
        RuntimeLimits::default(),
        CapabilitySet::console(),
    )
    .unwrap_err();
    assert_eq!(error.code, DiagnosticCode::ArithmeticOverflow);
    assert!(failed.output.is_empty());

    let mut next = MemoryHost {
        input: Some(b"7".to_vec()),
        ..MemoryHost::default()
    };
    run_program_with_capabilities(
        &program,
        &mut next,
        RuntimeLimits::default(),
        CapabilitySet::console(),
    )
    .unwrap();
    assert_eq!(next.output, "14\n");
}
