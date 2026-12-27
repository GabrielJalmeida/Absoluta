use std::process::Command;

#[test]
fn executes_existing_depth_boundary_on_the_normal_cli_stack() {
    let output = Command::new(env!("CARGO_BIN_EXE_absoluta"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["run", "tests/fixtures/depth_boundary.abs"])
        .output()
        .expect("failed to run Absoluta CLI");
    assert!(
        output.status.success(),
        "status: {:?}; stderr: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout.as_slice(), b"128\n1\n");
    assert!(output.stderr.is_empty());
}

#[test]
fn executes_depth_boundary_with_function_inference_and_left_associativity() {
    let output = Command::new(env!("CARGO_BIN_EXE_absoluta"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["run", "tests/fixtures/depth_inference.abs"])
        .output()
        .expect("failed to run Absoluta CLI");
    assert!(
        output.status.success(),
        "status: {:?}; stdout: {}; stderr: {}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout.as_slice(), b"129\n258\n");
    assert!(output.stderr.is_empty());
}

#[test]
fn reports_type_error_for_deep_invalid_index_instead_of_crashing() {
    let output = Command::new(env!("CARGO_BIN_EXE_absoluta"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["run", "tests/fixtures/depth_invalid_index.abs"])
        .output()
        .expect("failed to run Absoluta CLI");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "stderr: {stderr}");
    assert!(output.stdout.is_empty());
    assert!(stderr.contains("ABS-TYPE-001"), "stderr: {stderr}");
    assert!(
        stderr.contains("indexing requires a list"),
        "stderr: {stderr}"
    );
}
