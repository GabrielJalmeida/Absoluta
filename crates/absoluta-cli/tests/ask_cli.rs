use std::io::Write;
use std::process::{Command, Output, Stdio};

const EXAMPLE: &str = "../../examples/core/ask.abs";
const INT_INPUT: &str = "tests/fixtures/ask_int.abs";

fn invoke(args: &[&str], input: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_absoluta"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // Close the writer so the program observes EOF for missing responses.
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(input).unwrap();
    drop(stdin);
    child.wait_with_output().unwrap()
}

#[test]
fn executes_interactive_example_with_piped_utf8_and_crlf() {
    let output = invoke(&[EXAMPLE], "Gabriel\r\n25\r\n1.75\r\ntrue\r\n".as_bytes());
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    assert_eq!(
        output.stdout.as_slice(),
        "Qual seu nome? Qual sua idade? Qual sua altura? Você está ativo? (true/false) Olá, Gabriel!\nIdade: 25\nAltura: 1.75\ntrue\n".as_bytes()
    );
    let output = invoke(&["run", EXAMPLE], "José\n42\n2\nfalse".as_bytes());
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        String::from_utf8_lossy(&output.stdout)
            .ends_with("Olá, José!\nIdade: 42\nAltura: 2.0\nfalse\n")
    );
}

#[test]
fn check_never_reads_stdin_or_emits_prompts() {
    let output = invoke(&["check", EXAMPLE], b"");
    assert!(output.status.success());
    assert_eq!(output.stdout.as_slice(), b"Check OK\n");
    assert!(output.stderr.is_empty());
    let output = invoke(&["run", "tests/fixtures/ask_invalid_prompt.abs"], b"");
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("ABS-TYPE-001"));
}

#[test]
fn reports_invalid_input_and_eof_as_runtime_errors() {
    for (input, code) in [
        (b"texto\n".as_slice(), "ABS-RUN-005"),
        (b"".as_slice(), "ABS-RUN-006"),
        (b"\n".as_slice(), "ABS-RUN-005"),
        (b"\xff\n".as_slice(), "ABS-RUN-005"),
    ] {
        let output = invoke(&["run", INT_INPUT], input);
        assert_eq!(output.status.code(), Some(3));
        assert_eq!(output.stdout.as_slice(), b"antes\nIdade: ");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(code), "{stderr}");
        assert!(!stderr.contains("texto"));
    }
}

#[test]
fn keeps_input_errors_on_stderr_in_json_mode() {
    let output = invoke(&[INT_INPUT, "--format", "json"], b"private-input\n");
    assert_eq!(output.status.code(), Some(3));
    assert_eq!(output.stdout.as_slice(), b"antes\nIdade: ");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("ABS-RUN-005"));
    assert!(!stderr.contains("private-input"));
    let _: serde_json::Value = serde_json::from_str(&stderr).unwrap();
}
