//! Approved local optional/result syntax with scalar payloads.
use absoluta_core::{
    Diagnostic, DiagnosticCode, Effect, FileId, RuntimeHost, RuntimeLimits, SourceFile,
    analyze_effects, check_program, lower_program, parse_program, resolve_program, run_program,
};
#[derive(Default)]
struct Host(String);
impl RuntimeHost for Host {
    fn emit_output(&mut self, text: &str) -> Result<(), String> {
        self.0.push_str(text);
        Ok(())
    }
}

fn checked(text: &str) -> Result<absoluta_core::CheckedProgram, Diagnostic> {
    let source = SourceFile::from_bytes(
        FileId::new(1),
        "wrappers.abs".into(),
        text.as_bytes().to_vec(),
    )
    .unwrap();
    check_program(resolve_program(lower_program(parse_program(&source)?))?)
}
fn output(text: &str) -> Result<String, Diagnostic> {
    let mut host = Host::default();
    run_program(&checked(text)?, &mut host, RuntimeLimits::default())?;
    Ok(host.0)
}

#[test]
fn optional_present_and_absent_and_guarded_access() {
    let input = "optional text telefone = none\noptional text outro = \"123\"\nshow has(telefone)\nshow has(outro)\nif has(outro):\n    show value(outro)";
    assert_eq!(output(input).unwrap(), "false\ntrue\n123\n");
    assert_eq!(
        output("optional text telefone = none\nshow value(telefone)")
            .unwrap_err()
            .code,
        DiagnosticCode::InvalidInput
    );
}

#[test]
fn result_success_and_failure_and_guarded_access() {
    let input = "result int text resposta = ok(10)\nresult int text falha = fail(\"Sem estoque\")\nshow is_ok(resposta)\nshow value(resposta)\nshow is_ok(falha)\nshow error(falha)";
    assert_eq!(output(input).unwrap(), "true\n10\nfalse\nSem estoque\n");
    for input in [
        "result int text resposta = fail(\"Sem estoque\")\nshow value(resposta)",
        "result int text resposta = ok(10)\nshow error(resposta)",
    ] {
        assert_eq!(
            output(input).unwrap_err().code,
            DiagnosticCode::InvalidInput
        );
    }
}

#[test]
fn scalar_payload_type_mismatch_and_bad_inspection_are_rejected() {
    for input in [
        "optional int n = \"text\"",
        "result int text resposta = ok(\"text\")",
        "result int text resposta = fail(10)",
        "result int text resposta = err(\"Sem estoque\")",
        "result int text resposta = 10",
        "result int text resposta = ok(1, 2)",
        "optional int n = 1\nshow is_ok(n)",
        "result int text r = ok(1)\nshow has(r)",
        "optional int n = 1\nshow error(n)",
        "optional int n = 1\nn = 2",
        "result int text r = ok(1)\nshow r",
        "optional int n = value(n)",
    ] {
        assert!(checked(input).is_err(), "unexpectedly accepted {input}");
    }
}

#[test]
fn local_wrappers_inside_functions_and_loops_are_isolated() {
    let input = "fn dobrar(int n) -> int:\n    optional int quantidade = n\n    result int text resposta = ok(value(quantidade) * 2)\n    value(resposta)\nfor n in [1, 2, 3]:\n    optional int q = dobrar(n)\n    show value(q)";
    assert_eq!(output(input).unwrap(), "2\n4\n6\n");
}

#[test]
fn initializer_effects_are_not_hidden_by_wrappers() {
    let program = checked("optional text x = read(\"dados.txt\")\nshow has(x)").unwrap();
    let effects = analyze_effects(&program).unwrap();
    assert!(
        effects
            .iter()
            .any(|requirement| requirement.effect == Effect::FileRead)
    );
}

#[test]
fn inspection_names_stay_contextual_for_existing_scalar_functions() {
    let input =
        "fn value(int n) -> int:\n    n + 1\nshow value(2)\noptional int n = 5\nshow value(n)";
    assert_eq!(output(input).unwrap(), "3\n5\n");
}
