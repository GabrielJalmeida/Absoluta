use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

struct TestDir(PathBuf);

impl TestDir {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("absoluta-policy-{}-{id}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn write(&self, file: &str, data: impl AsRef<[u8]>) {
        fs::write(self.0.join(file), data).unwrap();
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_absoluta"))
            .current_dir(&self.0)
            .args(args)
            .output()
            .expect("CLI should start")
    }

    fn source(&self, source: &str) {
        self.write("test.abs", source);
    }

    fn policy(&self, policy: &str) {
        self.write("policy.toml", policy);
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn assert_failure(output: &Output, exit: i32, code: &str) {
    assert_eq!(output.status.code(), Some(exit), "{:?}", output);
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(code), "{stderr}");
}

fn check_json(output: &Output, exit: i32) -> Value {
    assert_eq!(output.status.code(), Some(exit), "{:?}", output);
    assert!(output.stderr.is_empty());
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["schema_version"], 1);
    report
}

#[test]
fn permits_normal_console_without_implicitly_loading_policy() {
    let d = TestDir::new();
    d.source("show 42");
    d.policy("this is not valid TOML");
    let out = d.run(&["test.abs"]);
    assert!(out.status.success());
    assert_eq!(out.stdout.as_slice(), b"42\n");
    assert!(out.stderr.is_empty());
}

#[test]
fn explicit_policy_grants_only_ceiling_and_supports_direct_execution() {
    let d = TestDir::new();
    d.source("show 42");
    d.policy("policy_version = 1\n[console]\nwrite = true");
    for args in [
        vec!["test.abs", "--policy", "policy.toml"],
        vec!["run", "test.abs", "-p", "policy.toml"],
    ] {
        let out = d.run(&args);
        assert!(out.status.success(), "{:?}", out);
        assert_eq!(out.stdout.as_slice(), b"42\n");
        assert!(out.stderr.is_empty());
    }
}

#[test]
fn selected_policy_without_console_section_denies_output() {
    let d = TestDir::new();
    d.source("show 1");
    d.policy("policy_version = 1");
    assert_failure(&d.run(&["test.abs", "-p", "policy.toml"]), 4, "ABS-CAP-001");
    d.source("x = 1 + 2");
    let out = d.run(&["test.abs", "-p", "policy.toml"]);
    assert!(out.status.success());
    assert!(out.stdout.is_empty());
    assert!(out.stderr.is_empty());
}

#[test]
fn missing_input_permission_rejects_before_even_allowed_output() {
    let d = TestDir::new();
    d.source("show 1\nask nome = \"Nome? \"");
    d.policy("policy_version = 1\n[console]\nwrite = true\nread = false");
    let out = d.run(&["run", "test.abs", "--policy", "policy.toml"]);
    assert_failure(&out, 4, "ABS-CAP-001");
    assert!(String::from_utf8_lossy(&out.stderr).contains("console.read"));
}

#[test]
fn check_policy_denial_keeps_complete_requirements_without_execution() {
    let d = TestDir::new();
    d.source("show 1\nif false:\n    ask nome");
    d.policy("policy_version = 1\n[console]\nwrite = true");
    let out = d.run(&[
        "check",
        "test.abs",
        "--policy",
        "policy.toml",
        "--format",
        "json",
    ]);
    let report = check_json(&out, 4);
    assert_eq!(report["ok"], false);
    assert_eq!(report["diagnostics"][0]["code"], "ABS-CAP-001");
    assert_eq!(report["requirements"].as_array().unwrap().len(), 2);
    assert_eq!(report["requirements"][0]["kind"], "console.read");
    assert_eq!(report["requirements"][0]["condition"], "may");
}

#[test]
fn check_policy_does_not_evaluate_runtime_limits_or_read_input() {
    let d = TestDir::new();
    d.source("ask nome");
    d.policy("policy_version = 1\n[console]\nread = true\n[limits]\nmax_steps = 0");
    let out = d.run(&["check", "test.abs", "--format", "json", "-p", "policy.toml"]);
    let report = check_json(&out, 0);
    assert_eq!(report["ok"], true);
    assert_eq!(report["requirements"][0]["kind"], "console.read");
}

#[test]
fn run_enforces_policy_steps_and_output_limits() {
    let d = TestDir::new();
    d.source("show 1");
    for config in ["max_steps = 0", "max_output_bytes = 1"] {
        d.policy(&format!(
            "policy_version = 1\n[console]\nwrite = true\n[limits]\n{config}"
        ));
        assert_failure(&d.run(&["test.abs", "-p", "policy.toml"]), 3, "ABS-RUN-003");
    }
}

#[test]
fn missing_invalid_and_oversized_policies_stop_before_output() {
    let d = TestDir::new();
    d.source("show 42");
    assert_failure(&d.run(&["test.abs", "-p", "policy.toml"]), 4, "ABS-CAP-004");
    let oversized = vec![b' '; 16 * 1024 + 1];
    for data in [
        b"policy_version = 2".as_slice(),
        b"policy_version = 1\n[fs]\nread_roots = []".as_slice(),
        &[0xff],
        oversized.as_slice(),
    ] {
        d.write("policy.toml", data);
        assert_failure(&d.run(&["test.abs", "-p", "policy.toml"]), 4, "ABS-CAP-004");
    }
}

#[test]
fn invalid_policy_preserves_json_diagnostics_and_does_not_reveal_values() {
    let d = TestDir::new();
    d.source("show 42");
    d.policy("policy_version = 1\n[console]\nwrite = \"SENSITIVE_SENTINEL\"");
    let out = d.run(&["check", "test.abs", "--format", "json", "-p", "policy.toml"]);
    let report = check_json(&out, 4);
    assert_eq!(report["diagnostics"][0]["code"], "ABS-CAP-004");
    assert_eq!(report["requirements"], serde_json::json!([]));
    assert!(!String::from_utf8_lossy(&out.stdout).contains("SENSITIVE_SENTINEL"));

    let out = d.run(&["test.abs", "-p", "policy.toml", "--format", "json"]);
    assert_eq!(out.status.code(), Some(4));
    assert!(out.stdout.is_empty());
    let diagnostic: Value = serde_json::from_slice(&out.stderr).unwrap();
    assert_eq!(diagnostic["code"], "ABS-CAP-004");
    assert!(!String::from_utf8_lossy(&out.stderr).contains("SENSITIVE_SENTINEL"));
}

#[test]
fn duplicate_missing_and_unimplemented_flags_fail_closed() {
    let d = TestDir::new();
    d.source("show 1");
    d.policy("policy_version = 1\n[console]\nwrite = true");
    for args in [
        vec!["test.abs", "-p"],
        vec!["test.abs", "-p", "--format", "json"],
        vec!["test.abs", "-p", "policy.toml", "--policy", "policy.toml"],
        vec!["test.abs", "--format", "human", "--format", "json"],
        vec!["test.abs", "--read", "entrada"],
        vec!["test.abs", "-r", "entrada"],
        vec!["test.abs", "--write", "saida"],
        vec!["test.abs", "-w", "saida"],
        vec!["ast", "test.abs", "-p", "policy.toml"],
    ] {
        assert_failure(&d.run(&args), 1, "ABS-CLI-001");
    }
}

#[test]
fn policy_path_with_unicode_and_space_is_supported() {
    let d = TestDir::new();
    d.source("show 42");
    d.write(
        "política local.toml",
        b"policy_version = 1\n[console]\nwrite = true",
    );
    let out = d.run(&["test.abs", "-p", "política local.toml"]);
    assert!(out.status.success(), "{:?}", out);
    assert_eq!(out.stdout.as_slice(), b"42\n");
}

#[test]
fn policy_path_is_not_guessed_or_reused_between_invocations() {
    let d = TestDir::new();
    d.source("show 42");
    d.policy("policy_version = 1\n[console]\nwrite = true");
    let first = d.run(&["check", "test.abs", "-p", "policy.toml"]);
    assert!(first.status.success());
    d.policy("policy_version = 1\n[console]\nwrite = false");
    let second = d.run(&["test.abs", "-p", "policy.toml"]);
    assert_failure(&second, 4, "ABS-CAP-001");
    let third = d.run(&["test.abs"]);
    assert!(third.status.success());
    assert_eq!(third.stdout.as_slice(), b"42\n");
}

#[test]
fn requires_toml_extension_and_regular_file() {
    let d = TestDir::new();
    d.source("show 42");
    d.write("policy.txt", b"policy_version = 1\n[console]\nwrite = true");
    fs::create_dir(d.0.join("folder.toml")).unwrap();
    for file in ["policy.txt", "folder.toml"] {
        assert_failure(&d.run(&["test.abs", "-p", file]), 4, "ABS-CAP-004");
    }
}

#[test]
fn checks_file_commands_without_opening_paths_or_echoing_them() {
    let d = TestDir::new();
    d.source("read conteudo from: \"entrada/PRIVATE_READ_SENTINEL.txt\"\nsave conteudo to: \"saida/PRIVATE_WRITE_SENTINEL.txt\"");
    let out = d.run(&["check", "test.abs", "--format", "json"]);
    let report = check_json(&out, 0);
    assert_eq!(report["ok"], true);
    let requirements = report["requirements"].as_array().unwrap();
    assert_eq!(requirements.len(), 2);
    assert_eq!(requirements[0]["kind"], "fs.read");
    assert_eq!(requirements[1]["kind"], "fs.write.new");
    for requirement in requirements {
        assert_eq!(requirement["target"], "unresolved-file-path");
        assert_eq!(requirement["target_kind"], "dynamic");
    }
    assert!(!String::from_utf8_lossy(&out.stdout).contains("SENTINEL"));
    assert!(!d.0.join("saida").exists());
}

#[test]
fn run_denies_files_before_show_or_ask_and_never_creates_output() {
    let d = TestDir::new();
    fs::create_dir(d.0.join("saida")).unwrap();
    d.source("show \"before\"\nask nome\nsave \"new\" to: \"saida/data.txt\"");
    let out = d.run(&["test.abs"]);
    assert_failure(&out, 4, "ABS-CAP-001");
    assert!(!d.0.join("saida/data.txt").exists());
}

#[test]
fn file_commands_never_overwrite_existing_fixture() {
    let d = TestDir::new();
    fs::create_dir(d.0.join("saida")).unwrap();
    d.write("saida/data.txt", "original");
    d.source("save \"changed\" to: \"saida/data.txt\"");
    assert_failure(&d.run(&["run", "test.abs"]), 4, "ABS-CAP-001");
    assert_eq!(
        fs::read(d.0.join("saida/data.txt")).unwrap().as_slice(),
        b"original"
    );
    assert_failure(&d.run(&["test.abs", "-w", "saida"]), 1, "ABS-CLI-001");
    assert_eq!(
        fs::read(d.0.join("saida/data.txt")).unwrap().as_slice(),
        b"original"
    );
}

#[test]
fn strict_dry_run_does_not_claim_file_execution_or_simulate_preview() {
    let d = TestDir::new();
    d.source("show \"before\"\nread value from: \"entrada/absent.txt\"\nsave value to: \"saida/data.txt\"");
    let out = d.run(&["test.abs", "--dry-run", "--format", "json"]);
    let report = check_json(&out, 4);
    assert_eq!(report["status"], "failed");
    assert_eq!(report["real_script_effects"], false);
    assert_eq!(report["simulated_output"], "");
    assert_eq!(report["diagnostics"][0]["code"], "ABS-CAP-001");
    assert!(!d.0.join("saida").exists());
}

#[test]
fn check_with_explicit_console_policy_denies_file_effects() {
    let d = TestDir::new();
    d.source("save \"x\" to: \"saida/data.txt\"");
    d.policy("policy_version = 1\n[console]\nwrite = true");
    let report = check_json(
        &d.run(&["check", "test.abs", "-p", "policy.toml", "--format", "json"]),
        4,
    );
    assert_eq!(report["ok"], false);
    assert_eq!(report["requirements"][0]["kind"], "fs.write.new");
    assert_eq!(report["diagnostics"][0]["code"], "ABS-CAP-001");
}

#[test]
fn read_binding_with_path_variables_is_checked_but_not_executed() {
    let d = TestDir::new();
    d.source("origem = \"entrada/a.txt\"\ndestino = \"saida/a.txt\"\nread dados from: origem\nsave dados to: destino");
    let report = check_json(&d.run(&["check", "test.abs", "--format", "json"]), 0);
    assert_eq!(report["ok"], true);
    assert_eq!(report["requirements"][0]["kind"], "fs.read");
    assert_eq!(report["requirements"][1]["kind"], "fs.write.new");
    assert_failure(&d.run(&["test.abs"]), 4, "ABS-CAP-001");
    assert!(!d.0.join("saida").exists());
}
