use std::process::{Command, Output};

const FIRST_PROGRAM: &str = "../../examples/core/first_program.abs";

const EXPECTED_OUTPUT: &str = "Hello, World!\n\
     Minha primeira linguagem de programação\n\
     20\n\
     30\n\
     true\n";

fn invoke(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_absoluta-cli"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(args)
        .output()
        .unwrap()
}

fn assert_error(output: &Output, exit_code: i32, diagnostic: &str, expected_stdout: &str) {
    assert_eq!(output.status.code(), Some(exit_code));

    assert_eq!(output.stdout.as_slice(), expected_stdout.as_bytes());

    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        stderr.contains(diagnostic),
        "expected {diagnostic}, got {stderr}"
    );
}

#[test]
fn runs_first_program() {
    let output = invoke(&["run", FIRST_PROGRAM]);

    assert!(output.status.success());

    assert_eq!(output.stdout.as_slice(), EXPECTED_OUTPUT.as_bytes());

    assert!(output.stderr.is_empty());
}

#[test]
fn accepts_direct_execution() {
    let output = invoke(&[FIRST_PROGRAM]);

    assert!(output.status.success());

    assert_eq!(output.stdout.as_slice(), EXPECTED_OUTPUT.as_bytes());

    assert!(output.stderr.is_empty());
}

#[test]
fn rejects_semantic_errors_before_any_output() {
    for command in ["check", "run"] {
        let output = invoke(&[command, "tests/fixtures/runtime_unknown_name.abs"]);

        assert_error(&output, 2, "ABS-NAME-001", "");

        let output = invoke(&[command, "tests/fixtures/runtime_type_error.abs"]);

        assert_error(&output, 2, "ABS-TYPE-001", "");
    }
}

#[test]
fn rejects_syntax_error_before_execution() {
    let output = invoke(&["run", "tests/fixtures/invalid_syntax.abs"]);

    assert_error(&output, 2, "ABS-PAR-001", "");
}

#[test]
fn reports_division_by_zero() {
    let output = invoke(&["run", "tests/fixtures/runtime_division_by_zero.abs"]);

    assert_error(&output, 3, "ABS-RUN-002", "antes\n");
}

#[test]
fn reports_arithmetic_overflow() {
    let output = invoke(&["run", "tests/fixtures/runtime_overflow.abs"]);

    assert_error(&output, 3, "ABS-RUN-001", "");
}

#[test]
fn enforces_runtime_limits() {
    let output = invoke(&["run", "tests/fixtures/runtime_limit.abs"]);

    assert_error(&output, 3, "ABS-RUN-003", "");
}

#[test]
fn rejects_invalid_run_arguments() {
    let output = invoke(&["run"]);

    assert_error(&output, 1, "ABS-CLI-001", "");

    let output = invoke(&["run", FIRST_PROGRAM, "extra"]);

    assert_error(&output, 1, "ABS-CLI-001", "");
}

#[test]
fn check_does_not_execute_runtime_operations() {
    let output = invoke(&["check", "tests/fixtures/runtime_division_by_zero.abs"]);

    assert!(output.status.success());

    assert_eq!(output.stdout.as_slice(), b"Check OK\n");

    assert!(output.stderr.is_empty());
}
