use std::process::{Command, Output};

fn invoke(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_absoluta"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(args)
        .output()
        .expect("failed to execute Absoluta CLI")
}

#[test]
fn executes_indexing_example() {
    let output = invoke(&["../../examples/core/indexing.abs"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        output.stdout.as_slice(),
        "Gabriel\nMaria\n[\"Gabriel\", \"Ana\", \"Pedro\"]\n50\n[\"Gabriel\", \"Ana\", \"Pedro\"]\n[\"João\", \"Ana\", \"Pedro\"]\n".as_bytes()
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn reports_index_bounds_error_as_runtime_failure() {
    let output = invoke(&["run", "tests/fixtures/runtime_index_error.abs"]);
    assert_eq!(output.status.code(), Some(3));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("ABS-RUN-004"));
    assert!(stderr.contains(":2:14"));
}

#[test]
fn check_validates_index_types_without_executing_bounds_checks() {
    let output = invoke(&["check", "tests/fixtures/runtime_index_error.abs"]);
    assert!(output.status.success());
    assert_eq!(output.stdout.as_slice(), b"Check OK\n");
    assert!(output.stderr.is_empty());
}
