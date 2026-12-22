use std::process::{Command, Output};

const SOURCE: &str = "tests/fixtures/functions_syntax.abs";

fn invoke(command: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_absoluta"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args([command, SOURCE])
        .output()
        .expect("failed to execute Absoluta CLI")
}

#[test]
fn inspects_both_function_forms_in_surface_ast() {
    let output = invoke("ast");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    let ast = String::from_utf8_lossy(&output.stdout);
    assert!(ast.contains("Function("));
    assert!(ast.contains("ImplicitReturn("));
    assert!(ast.contains("Return("));
}

#[test]
fn inspects_normalized_function_returns() {
    let output = invoke("lowered");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    let ast = String::from_utf8_lossy(&output.stdout);
    assert_eq!(ast.matches("kind: Return(").count(), 2);
    assert!(!ast.contains("ImplicitReturn("));
}

#[test]
fn checks_function_signatures_without_execution() {
    let output = invoke("check");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout.as_slice(), b"Check OK\n");
    assert!(output.stderr.is_empty());
}

#[test]
fn executes_both_function_forms() {
    let output = invoke("run");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        output.stdout.as_slice(),
        "Funções da Absoluta\n12\n12\n".as_bytes()
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn reports_unresolved_function_local_before_any_program_output() {
    for command in ["check", "run"] {
        let output = Command::new(env!("CARGO_BIN_EXE_absoluta"))
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .args([command, "tests/fixtures/functions_unknown_local.abs"])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("ABS-NAME-001"));
    }
}

#[test]
fn rejects_recursive_dependency_before_execution() {
    let output = Command::new(env!("CARGO_BIN_EXE_absoluta"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["check", "tests/fixtures/functions_recursive.abs"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("ABS-SEM-001"));
    assert!(stderr.contains("recursive call"));
}

#[test]
fn reports_function_signature_mismatch_before_any_output() {
    for command in ["check", "run"] {
        let output = Command::new(env!("CARGO_BIN_EXE_absoluta"))
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .args([command, "tests/fixtures/functions_type_error.abs"])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("ABS-TYPE-001"));
    }
}

#[test]
fn reports_ambiguous_signature_in_check() {
    let output = Command::new(env!("CARGO_BIN_EXE_absoluta"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["check", "tests/fixtures/functions_ambiguous.abs"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("ABS-TYPE-001"));
    assert!(stderr.contains("cannot infer"));
}

#[test]
fn executes_function_example_directly_and_with_run() {
    const EXAMPLE: &str = "../../examples/core/functions.abs";
    let expected = "42\n42\nOlá Gabriel!\n3\n0\n[9, 2, 3]\n[1, 2, 3]\n";
    for arguments in [vec![EXAMPLE], vec!["run", EXAMPLE]] {
        let output = Command::new(env!("CARGO_BIN_EXE_absoluta"))
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .args(arguments)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(output.stdout.as_slice(), expected.as_bytes());
        assert!(output.stderr.is_empty());
    }
}

#[test]
fn reports_error_inside_function_and_stops_program() {
    let output = Command::new(env!("CARGO_BIN_EXE_absoluta"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["run", "tests/fixtures/functions_runtime_error.abs"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(3));
    assert_eq!(output.stdout.as_slice(), b"antes\ndentro\n");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("ABS-RUN-002"));
    assert!(stderr.contains(":3:12"));
}
