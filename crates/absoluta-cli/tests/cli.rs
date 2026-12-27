use absoluta_core::MAX_SOURCE_BYTES;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

fn cli() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_absoluta"));

    command.current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."));

    command
}

fn run(args: &[&str]) -> Output {
    cli().args(args).output().expect("CLI should start")
}

fn run_source(path: &Path) -> Output {
    cli()
        .arg("source")
        .arg(path)
        .output()
        .expect("CLI should start")
}

fn assert_success(output: &Output) {
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stderr.is_empty());
}

fn assert_error(output: &Output, code: &str) {
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());

    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(stderr.contains(code), "{stderr}");
}

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static NEXT_ID: AtomicU64 = AtomicU64::new(0);

        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);

        let path =
            std::env::temp_dir().join(format!("absoluta-test-{}-{}", std::process::id(), id));

        fs::create_dir(&path).expect("temporary directory should be created");

        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn shows_help() {
    for args in [&[][..], &["--help"][..]] {
        let output = run(args);

        assert_success(&output);

        let stdout = String::from_utf8_lossy(&output.stdout);

        assert!(stdout.contains("--help"));
        assert!(stdout.contains("--version"));
        assert!(stdout.contains("source FILE"));
    }
}

#[test]
fn shows_versions() {
    let output = run(&["--version"]);

    assert_success(&output);

    let stdout = String::from_utf8_lossy(&output.stdout);

    assert!(stdout.contains(env!("CARGO_PKG_VERSION")));
    assert!(stdout.contains(absoluta_core::VERSION));
    assert!(stdout.contains("Absoluta Core"));
    assert!(stdout.contains("Absoluta CLI"));
}

#[test]
fn rejects_invalid_arguments() {
    assert_error(&run(&["--teste"]), "ABS-CLI-001");

    assert_error(&run(&["--help", "--version"]), "ABS-CLI-001");

    assert_error(&run(&["source"]), "ABS-CLI-001");
}

#[test]
fn reads_hello_source() {
    let output = run(&["source", "examples/core/hello.abs"]);

    assert_success(&output);

    let expected = include_bytes!("../../../examples/core/hello.abs").len();

    let stdout = String::from_utf8_lossy(&output.stdout);

    assert_eq!(
        stdout.trim_end(),
        format!("Source loaded: {expected} bytes")
    );
}

#[test]
fn rejects_wrong_extension() {
    let output = run(&["source", "Cargo.toml"]);

    assert_error(&output, "ABS-CLI-001");
}

#[test]
fn reads_unicode_path() {
    let directory = TempDir::new();
    let path = directory.0.join("código de teste.abs");

    let content = "\u{feff}show \"Olá\"\r\n";

    fs::write(&path, content.as_bytes()).unwrap();

    let output = run_source(&path);

    assert_success(&output);

    let stdout = String::from_utf8_lossy(&output.stdout);

    assert_eq!(
        stdout.trim_end(),
        format!("Source loaded: {} bytes", content.len())
    );
}

#[test]
fn rejects_missing_source() {
    let directory = TempDir::new();
    let path = directory.0.join("missing.abs");

    assert_error(&run_source(&path), "ABS-SRC-001");
}

#[test]
fn rejects_invalid_utf8() {
    let directory = TempDir::new();
    let path = directory.0.join("invalid.abs");

    fs::write(&path, [0xFF, 0xFE]).unwrap();

    assert_error(&run_source(&path), "ABS-SRC-002");
}

#[test]
fn validates_source_size_limits() {
    let directory = TempDir::new();
    let path = directory.0.join("limit.abs");

    fs::write(&path, b"").unwrap();
    assert_success(&run_source(&path));

    fs::write(&path, vec![b'a'; MAX_SOURCE_BYTES]).unwrap();
    assert_success(&run_source(&path));

    fs::write(&path, vec![b'a'; MAX_SOURCE_BYTES + 1]).unwrap();

    assert_error(&run_source(&path), "ABS-SRC-003");
}

#[test]
fn dumps_arithmetic_tokens() {
    let directory = TempDir::new();
    let path = directory.0.join("tokens.abs");

    fs::write(&path, b"total = 10 + 5").unwrap();

    let output = cli()
        .arg("tokens")
        .arg(&path)
        .output()
        .expect("CLI should start");

    assert_success(&output);

    let stdout = String::from_utf8_lossy(&output.stdout);

    let expected = [
        "Identifier [0, 5) \"total\"",
        "Assign [6, 7) \"=\"",
        "Integer [8, 10) \"10\"",
        "Plus [11, 12) \"+\"",
        "Integer [13, 14) \"5\"",
        "Eof [14, 14) \"\"",
    ];

    assert_eq!(stdout.lines().collect::<Vec<_>>(), expected);
}

#[test]
fn reports_lexical_error_with_position() {
    let directory = TempDir::new();
    let path = directory.0.join("invalid.abs");

    fs::write(&path, "nome = \"Gabriel\"\r\nshow @").unwrap();

    let output = cli()
        .arg("tokens")
        .arg(&path)
        .output()
        .expect("CLI should start");

    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());

    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(stderr.contains("ABS-LEX-002"));
    assert!(stderr.contains(":2:6"));
}

#[test]
fn rejects_invalid_token_arguments() {
    assert_error(&run(&["tokens"]), "ABS-CLI-001");

    assert_error(&run(&["tokens", "Cargo.toml"]), "ABS-CLI-001");
}

#[cfg(not(all(feature = "experimental-files", any(windows, unix))))]
#[test]
fn experimental_files_administration_is_absent_in_default_binary() {
    let temp = TempDir::new();
    fs::create_dir(temp.0.join("project")).unwrap();
    fs::write(temp.0.join("project/main.abs"), "show 1").unwrap();
    for action in ["init", "status", "archive"] {
        let output = cli()
            .current_dir(&temp.0)
            .args(["files", action, "project/main.abs"])
            .output()
            .unwrap();
        assert_error(&output, "ABS-CLI-001");
        assert!(!temp.0.join("run-journal").exists());
    }
    for flag in ["-r", "--read", "-w", "--write"] {
        let output = cli()
            .current_dir(&temp.0)
            .args(["project/main.abs", flag, "entrada"])
            .output()
            .unwrap();
        assert_error(&output, "ABS-CLI-001");
        assert!(!temp.0.join("run-journal").exists());
    }
    let help = run(&["--help"]);
    assert_success(&help);
    assert!(!String::from_utf8_lossy(&help.stdout).contains("files init"));
    assert!(!String::from_utf8_lossy(&help.stdout).contains("files archive"));
}
