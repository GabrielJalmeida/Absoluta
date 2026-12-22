use std::process::{Command, Output};

fn invoke(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_absoluta"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn executes_float_example() {
    let output = invoke(&["../../examples/core/float.abs"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    assert_eq!(
        output.stdout.as_slice(),
        "1.75\n2\n2.5\n3.0\n4.0\n6.5\nMédia: 1.75\n[1.5, 2.0, 3.25]\n0.0\n0.30000000000000004\n"
            .as_bytes()
    );
}

#[test]
fn rejects_mixed_numeric_types_before_execution() {
    for command in ["check", "run"] {
        let output = invoke(&[command, "tests/fixtures/float_mixed.abs"]);
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("ABS-TYPE-001"));
    }
}

#[test]
fn checks_float_arithmetic_without_running_and_reports_runtime_failures() {
    for (file, code) in [
        ("tests/fixtures/float_division_by_zero.abs", "ABS-RUN-002"),
        ("tests/fixtures/float_overflow.abs", "ABS-RUN-001"),
    ] {
        let checked = invoke(&["check", file]);
        assert!(checked.status.success());
        assert_eq!(checked.stdout.as_slice(), b"Check OK\n");
        let output = invoke(&["run", file]);
        assert_eq!(output.status.code(), Some(3));
        assert_eq!(output.stdout.as_slice(), b"1\n");
        assert!(String::from_utf8_lossy(&output.stderr).contains(code));
    }
}
