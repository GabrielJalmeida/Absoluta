use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use absoluta_cli::module_adapter::load_module_project;
use absoluta_core::backend_compound::{DataReturn, DataValue};
use absoluta_core::backend_contract::ScalarValue;
use absoluta_core::backend_control::{CancellationToken, InvocationControl};
use absoluta_core::{DiagnosticCode, RuntimeLimits};

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static NEXT_ID: AtomicU64 = AtomicU64::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "absoluta-module-project-{}-{id}",
            std::process::id()
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn write(&self, name: &str, contents: impl AsRef<[u8]>) -> PathBuf {
        let path = self.0.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(&path, contents).unwrap();
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn cli(args: &[&Path]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_absoluta"))
        .args(args)
        .output()
        .unwrap()
}

fn check(path: &Path) -> Output {
    cli(&[Path::new("check"), path])
}

fn run(path: &Path) -> Output {
    cli(&[Path::new("run"), path])
}

fn write_valid_project(dir: &TempDir) -> PathBuf {
    dir.write(
        "estoque.abs",
        "model Produto:\r\n    int quantidade\r\n\r\npub fn consultar(int quantidade) -> int:\r\n    Produto produto:\r\n        quantidade: quantidade\r\n    interna(produto.quantidade)\r\n\r\nfn interna(int quantidade) -> int:\r\n    quantidade + 2\r\n",
    );
    dir.write(
        "app.abs",
        "use estoque\r\n\r\npub fn consultar(int quantidade) -> int:\r\n    estoque.consultar(quantidade)\r\n",
    )
}

#[test]
fn check_loads_contained_sibling_modules_and_adapter_invokes_export() {
    let dir = TempDir::new();
    let app = write_valid_project(&dir);

    let output = check(&app);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "Check OK");
    assert!(output.stderr.is_empty());

    let loaded = load_module_project(&app, &["consultar"]).unwrap();
    assert_eq!(
        loaded
            .sources
            .iter()
            .map(|source| source.name())
            .collect::<Vec<_>>(),
        ["app.abs", "estoque.abs"]
    );
    let control = InvocationControl::new(
        CancellationToken::new(),
        Instant::now() + Duration::from_secs(60),
    );
    let report = loaded
        .project
        .invoke_export(
            "app",
            "app",
            "consultar",
            vec![DataValue::Scalar(ScalarValue::Int(10))],
            RuntimeLimits::default(),
            &control,
        )
        .unwrap();
    assert_eq!(
        report.outcome.unwrap(),
        DataReturn::Value(DataValue::Scalar(ScalarValue::Int(12)))
    );
}

#[test]
fn versioned_multi_file_example_checks_and_runs_root_top_level() {
    let app = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/projects/modulos/app.abs");
    let output = check(&app);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "Check OK");
    let output = run(&app);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "12");
    assert!(output.stderr.is_empty());
}

#[test]
fn run_executes_only_root_top_level_and_check_does_not_execute() {
    let dir = TempDir::new();
    dir.write(
        "estoque.abs",
        "pub fn total() -> int:\r\n    40\r\n\r\nfn interna() -> int:\r\n    2\r\n",
    );
    let app = dir.write("app.abs", "use estoque\r\nshow estoque.total() + 2\r\n");
    let output = check(&app);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "Check OK");
    let output = run(&app);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "42");

    // Private imported functions stay private from the root top level.
    let private = dir.write("app.abs", "use estoque\nshow estoque.interna()\n");
    let output = run(&private);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(output.stdout.is_empty());

    // An explicit policy without console write denies the effect before
    // any root statement executes.
    let app = dir.write("app.abs", "use estoque\nshow estoque.total()\n");
    let policy = dir.write("policy.toml", "policy_version = 1\n");
    let output = cli(&[Path::new("run"), &app, Path::new("--policy"), &policy]);
    assert_eq!(output.status.code(), Some(4), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    let output = cli(&[Path::new("check"), &app, Path::new("--policy"), &policy]);
    assert_eq!(output.status.code(), Some(4), "{output:?}");
}

#[test]
fn check_json_reports_module_diagnostic_without_absolute_path() {
    let dir = TempDir::new();
    dir.write("estoque.abs", "fn privada() -> int:\n    3\n");
    let app = dir.write(
        "app.abs",
        "use estoque\npub fn consultar() -> int:\n    estoque.privada()\n",
    );

    let output = cli(&[
        Path::new("check"),
        &app,
        Path::new("--format"),
        Path::new("json"),
    ]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"file\":\"app.abs\""), "{stdout}");
    assert!(stdout.contains("\"line\":3"), "{stdout}");
    assert!(
        !stdout.contains(dir.0.to_string_lossy().as_ref()),
        "{stdout}"
    );
}

#[test]
fn missing_cycle_private_top_level_and_subdirectory_imports_are_rejected() {
    let dir = TempDir::new();
    let missing = dir.write("app.abs", "use estoque\npub fn f() -> int:\n    1\n");
    let output = check(&missing);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stderr).contains("estoque.abs"));

    dir.write("sub/estoque.abs", "pub fn total() -> int:\n    1\n");
    let output = check(&missing);
    assert_eq!(output.status.code(), Some(1), "{output:?}");

    dir.write("estoque.abs", "use app\npub fn total() -> int:\n    1\n");
    let cycle = dir.write(
        "app.abs",
        "use estoque\npub fn f() -> int:\n    estoque.total()\n",
    );
    let output = check(&cycle);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stderr).contains("cycle"));

    // Root top level is valid; imported top level is not, and importing
    // never executes the imported module.
    dir.write("estoque.abs", "pub fn total() -> int:\n    1\n");
    let top_level = dir.write("app.abs", "use estoque\nshow estoque.total()\n");
    let output = check(&top_level);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    dir.write(
        "estoque.abs",
        "pub fn total() -> int:\n    1\n\nshow total()\n",
    );
    let output = run(&top_level);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("only declarations"),
        "{output:?}"
    );
}

#[test]
fn exact_case_invalid_root_utf8_and_oversized_module_are_rejected() {
    let dir = TempDir::new();
    dir.write("Estoque.abs", "pub fn total() -> int:\n    1\n");
    let app = dir.write(
        "app.abs",
        "use estoque\npub fn f() -> int:\n    estoque.total()\n",
    );
    assert_eq!(
        load_module_project(&app, &[])
            .err()
            .unwrap()
            .diagnostic
            .code,
        DiagnosticCode::SourceUnavailable
    );

    let invalid_root = dir.write("meu-app.abs", "use estoque\n");
    assert_eq!(
        load_module_project(&invalid_root, &[])
            .err()
            .unwrap()
            .diagnostic
            .code,
        DiagnosticCode::InvalidArgument
    );

    // On case-insensitive filesystems, writing through the lowercase path
    // would retain the existing `Estoque.abs` directory entry.
    fs::remove_file(dir.0.join("Estoque.abs")).unwrap();
    dir.write("estoque.abs", [0xff, 0xfe]);
    assert_eq!(
        load_module_project(&app, &[])
            .err()
            .unwrap()
            .diagnostic
            .code,
        DiagnosticCode::InvalidUtf8
    );

    dir.write("estoque.abs", vec![b' '; 1024 * 1024 + 1]);
    assert_eq!(
        load_module_project(&app, &[])
            .err()
            .unwrap()
            .diagnostic
            .code,
        DiagnosticCode::SourceTooLarge
    );
}

#[test]
fn hardlinked_module_is_rejected() {
    let dir = TempDir::new();
    let outside = TempDir::new();
    let target = outside.write("estoque.abs", "pub fn total() -> int:\n    1\n");
    fs::hard_link(&target, dir.0.join("estoque.abs")).unwrap();
    let app = dir.write(
        "app.abs",
        "use estoque\npub fn f() -> int:\n    estoque.total()\n",
    );

    let error = load_module_project(&app, &[]).err().unwrap();
    assert_eq!(error.diagnostic.code, DiagnosticCode::SourceUnavailable);
    assert!(error.diagnostic.message.contains("contained regular file"));
}

#[cfg(unix)]
#[test]
fn symlinked_module_is_rejected_even_when_target_is_inside() {
    let dir = TempDir::new();
    dir.write("real.abs", "pub fn total() -> int:\n    1\n");
    std::os::unix::fs::symlink(dir.0.join("real.abs"), dir.0.join("estoque.abs")).unwrap();
    let app = dir.write(
        "app.abs",
        "use estoque\npub fn f() -> int:\n    estoque.total()\n",
    );

    let error = load_module_project(&app, &[]).err().unwrap();
    assert_eq!(error.diagnostic.code, DiagnosticCode::SourceUnavailable);
    assert!(error.diagnostic.message.contains("contained regular file"));
}

#[cfg(windows)]
#[test]
#[ignore = "run separately with Windows Developer Mode or symlink privilege"]
fn symlinked_module_is_rejected_on_windows() {
    let dir = TempDir::new();
    let target = dir.write("real.abs", "pub fn total() -> int:\n    1\n");
    std::os::windows::fs::symlink_file(&target, dir.0.join("estoque.abs"))
        .expect("requires Windows symlink privilege");
    let app = dir.write(
        "app.abs",
        "use estoque\npub fn f() -> int:\n    estoque.total()\n",
    );

    let error = load_module_project(&app, &[]).err().unwrap();
    assert_eq!(error.diagnostic.code, DiagnosticCode::SourceUnavailable);
    assert!(error.diagnostic.message.contains("contained regular file"));
}
