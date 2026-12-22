use std::process::Command;

#[test]
fn executes_text_interpolation() {
    let output = Command::new(env!("CARGO_BIN_EXE_absoluta"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["../../examples/core/interpolation.abs"])
        .output()
        .expect("failed to execute Absoluta CLI");

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        output.stdout.as_slice(),
        "Gabriel é Menor de idade\nOlá Gabriel!\nOlá Maria!\nTotal: 2\n{texto entre chaves}\n"
            .as_bytes()
    );
    assert!(output.stderr.is_empty());
}
