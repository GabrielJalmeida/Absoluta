use std::process::Command;

#[test]
fn executes_homogeneous_lists() {
    let output = Command::new(env!("CARGO_BIN_EXE_absoluta"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["../../examples/core/lists.abs"])
        .output()
        .expect("failed to execute Absoluta CLI");

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        output.stdout.as_slice(),
        b"true\nfalse\ntrue\ntrue\ntrue\ntrue\n25\n"
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn displays_homogeneous_lists() {
    let output = Command::new(env!("CARGO_BIN_EXE_absoluta"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["../../examples/core/list_display.abs"])
        .output()
        .expect("failed to execute Absoluta CLI");

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        output.stdout.as_slice(),
        b"[10, 20, 30]\n[\"Gabriel\", \"Maria\"]\n[true, false]\n[]\n"
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn executes_len_and_for_loops() {
    let output = Command::new(env!("CARGO_BIN_EXE_absoluta"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["../../examples/core/iteration.abs"])
        .output()
        .expect("failed to execute Absoluta CLI");

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        output.stdout.as_slice(),
        b"3\n10\n20\n30\n60\nGabriel\nMaria\n0\n"
    );
    assert!(output.stderr.is_empty());
}
