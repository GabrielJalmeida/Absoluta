use std::process::{Command, Output};

const VALID_SOURCE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/syntax_only.abs"
);

const INVALID_SOURCE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/invalid_syntax.abs"
);

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_absoluta-cli"))
        .args(args)
        .output()
        .expect("failed to execute Absoluta CLI")
}

#[test]
fn displays_original_ast() {
    let output = run(&["ast", VALID_SOURCE]);

    assert!(output.status.success());
    assert!(output.stderr.is_empty());

    let stdout = String::from_utf8_lossy(&output.stdout);

    assert!(stdout.starts_with("Program {"));
    assert!(stdout.contains("style: Command"));
    assert!(stdout.contains("style: Regular"));
    assert!(stdout.contains("Group("));
}

#[test]
fn displays_lowered_ast() {
    let output = run(&["lowered", VALID_SOURCE]);

    assert!(output.status.success());
    assert!(output.stderr.is_empty());

    let stdout = String::from_utf8_lossy(&output.stdout);

    assert!(stdout.starts_with("LoweredProgram {"));
    assert_eq!(stdout.matches("callee: \"show\"").count(), 2);
    assert!(!stdout.contains("style:"));
    assert!(!stdout.contains("Group("));
}

#[test]
fn checks_semantics_without_execution() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_absoluta-cli"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["check", "../../examples/core/first_program.abs"])
        .output()
        .unwrap();

    assert!(output.status.success());

    assert_eq!(output.stdout.as_slice(), b"Check OK\n");

    assert!(output.stderr.is_empty());
}

#[test]
fn reports_multiple_syntax_errors() {
    for command in ["ast", "lowered", "check"] {
        let output = run(&[command, INVALID_SOURCE]);

        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());

        let stderr = String::from_utf8_lossy(&output.stderr);

        assert_eq!(stderr.matches("error[ABS-PAR-001]").count(), 2);

        assert!(stderr.contains(":1:8"));
        assert!(stderr.contains(":2:13"));
    }
}

#[test]
fn rejects_invalid_syntax_arguments() {
    for command in ["ast", "lowered", "check"] {
        let missing = run(&[command]);

        assert_eq!(missing.status.code(), Some(1));

        let stderr = String::from_utf8_lossy(&missing.stderr);

        assert!(stderr.contains("missing source file"));

        let extra = run(&[command, VALID_SOURCE, "extra"]);

        assert_eq!(extra.status.code(), Some(1));

        let stderr = String::from_utf8_lossy(&extra.stderr);

        assert!(stderr.contains("unexpected argument"));

        let wrong_extension = run(&[command, "Cargo.toml"]);

        assert_eq!(wrong_extension.status.code(), Some(1));

        let stderr = String::from_utf8_lossy(&wrong_extension.stderr);

        assert!(stderr.contains("expected .abs file"));
    }
}

#[test]
fn documents_syntax_commands_in_help() {
    let output = run(&["--help"]);

    assert!(output.status.success());

    let stdout = String::from_utf8_lossy(&output.stdout);

    assert!(stdout.contains("ast FILE"));
    assert!(stdout.contains("lowered FILE"));
    assert!(stdout.contains("check FILE"));
    assert!(stdout.contains("Validate without execution"));
    assert!(!stdout.contains("syntax only"));
}
