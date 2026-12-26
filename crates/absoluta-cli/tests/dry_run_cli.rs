use serde_json::Value;
use std::fs::{self, File};
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

struct TestDir(PathBuf);

impl TestDir {
    fn new(source: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("absoluta-dry-run-{}-{id}", std::process::id()));
        fs::create_dir(&path).unwrap();
        let dir = Self(path);
        dir.write("test.abs", source);
        dir
    }

    fn write(&self, name: &str, contents: &str) {
        fs::write(self.0.join(name), contents).unwrap();
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_absoluta"));
        command.current_dir(&self.0).args(args);
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().unwrap()
    }

    fn json(&self, exit: i32) -> Value {
        report(
            self.run(&["simulate", "test.abs", "--format", "json"]),
            exit,
        )
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn report(output: Output, exit: i32) -> Value {
    assert_eq!(output.status.code(), Some(exit), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    let json: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(json["schema_version"], 1);
    assert_eq!(json["mode"], "dry-run");
    assert_eq!(json["real_script_effects"], false);
    assert_eq!(json["ok"], exit == 0);
    json
}

#[test]
fn direct_and_explicit_run_emit_only_simulation_report() {
    let dir = TestDir::new("show 10 + 10\nshow \"Olá\"");
    for args in [
        vec!["simulate", "test.abs", "--format", "json"],
        vec!["test.abs", "--dry-run", "--format", "json"],
        vec!["run", "test.abs", "--format", "json", "--dry-run"],
    ] {
        let r = report(dir.run(&args), 0);
        assert_eq!(r["status"], "complete");
        assert_eq!(r["simulated_output"], "20\nOlá\n");
        assert_eq!(r["simulated_writes"], 2);
        assert_eq!(r["fixture_responses"], 0);
        assert_eq!(r["missing_input"], false);
        assert_eq!(r["requirements_complete"], true);
        assert_eq!(r["requirements"][0]["kind"], "console.write");
        assert_eq!(r["diagnostics"].as_array().unwrap().len(), 0);
    }
}

#[test]
fn pure_program_has_complete_empty_plan() {
    let dir = TestDir::new("total = 10 + 5");
    let r = dir.json(0);
    assert_eq!(r["status"], "complete");
    assert_eq!(r["requirements_complete"], true);
    assert_eq!(r["requirements"].as_array().unwrap().len(), 0);
    assert_eq!(r["simulated_output"], "");
    assert_eq!(r["simulated_writes"], 0);
}

#[test]
fn actual_stdin_is_not_used_even_when_a_response_is_available() {
    let dir = TestDir::new("ask nome = \"Nome? \"\nshow nome");
    dir.write("stdin.txt", "REAL_INPUT_MUST_NOT_APPEAR\n");
    let input = File::open(dir.0.join("stdin.txt")).unwrap();
    let output = dir
        .command(&["test.abs", "--dry-run", "--format", "json"])
        .stdin(Stdio::from(input))
        .output()
        .unwrap();

    let r = report(output, 6);
    assert_eq!(r["status"], "incomplete");
    assert_eq!(r["missing_input"], true);
    assert_eq!(r["fixture_responses"], 0);
    assert_eq!(r["simulated_output"], "Nome? ");
    assert_eq!(r["simulated_writes"], 1);
    assert_eq!(r["diagnostics"][0]["code"], "ABS-DRY-001");
    assert_eq!(r["diagnostics"][0]["line"], 1);
    assert_eq!(r["requirements"].as_array().unwrap().len(), 2);
    assert!(!r.to_string().contains("REAL_INPUT_MUST_NOT_APPEAR"));
}

#[test]
fn incomplete_report_preserves_prefix_and_stops_before_later_effects() {
    let dir = TestDir::new("show \"antes\"\nask nome\nshow nome\nshow \"depois\"");
    let r = dir.json(6);
    assert_eq!(r["status"], "incomplete");
    assert_eq!(r["simulated_output"], "antes\n");
    assert_eq!(r["simulated_writes"], 1);
    assert!(r["requirements_complete"].as_bool().unwrap());
    assert!(!r.to_string().contains("depois"));
}

#[test]
fn unknown_in_unselected_branch_does_not_make_run_incomplete() {
    let dir = TestDir::new("if false:\n    ask nome\nshow 1");
    let r = dir.json(0);
    assert_eq!(r["simulated_output"], "1\n");
    assert_eq!(r["missing_input"], false);
    assert_eq!(r["requirements"][0]["kind"], "console.read");
    assert_eq!(r["requirements"][0]["condition"], "may");
}

#[test]
fn policy_denies_potential_input_before_simulation() {
    let dir = TestDir::new("show 1\nif false:\n    ask nome");
    dir.write("policy.toml", "policy_version = 1\n[console]\nwrite = true");
    let r = report(
        dir.run(&[
            "test.abs",
            "--dry-run",
            "-p",
            "policy.toml",
            "--format",
            "json",
        ]),
        4,
    );
    assert_eq!(r["status"], "failed");
    assert_eq!(r["simulated_output"], "");
    assert_eq!(r["simulated_writes"], 0);
    assert_eq!(r["missing_input"], false);
    assert_eq!(r["requirements_complete"], true);
    assert_eq!(r["requirements"].as_array().unwrap().len(), 2);
    assert_eq!(r["diagnostics"][0]["code"], "ABS-CAP-001");
}

#[test]
fn permissive_read_policy_does_not_convert_unknown_fixture_into_real_read() {
    let dir = TestDir::new("ask nome");
    dir.write("policy.toml", "policy_version = 1\n[console]\nread = true");
    let r = report(
        dir.run(&[
            "test.abs",
            "--dry-run",
            "--policy",
            "policy.toml",
            "--format",
            "json",
        ]),
        6,
    );
    assert_eq!(r["status"], "incomplete");
    assert_eq!(r["fixture_responses"], 0);
    assert_eq!(r["diagnostics"][0]["code"], "ABS-DRY-001");
}

#[test]
fn early_failures_do_not_claim_complete_requirements() {
    let dir = TestDir::new("x =");
    let r = dir.json(2);
    assert_eq!(r["status"], "failed");
    assert_eq!(r["requirements_complete"], false);
    assert_eq!(r["simulated_output"], "");
    assert_eq!(r["diagnostics"][0]["code"], "ABS-PAR-001");
    dir.write("test.abs", "show desconhecido");
    let r = dir.json(2);
    assert_eq!(r["diagnostics"][0]["code"], "ABS-NAME-001");
    assert_eq!(r["requirements_complete"], false);
    let r = report(
        dir.run(&["missing.abs", "--dry-run", "--format", "json"]),
        1,
    );
    assert_eq!(r["diagnostics"][0]["code"], "ABS-SRC-001");
    assert_eq!(r["requirements_complete"], false);
}

#[test]
fn invalid_policy_fails_without_evaluating_source() {
    let dir = TestDir::new("show 42");
    dir.write("policy.toml", "policy_version = 999");
    let r = report(
        dir.run(&[
            "test.abs",
            "--dry-run",
            "-p",
            "policy.toml",
            "--format",
            "json",
        ]),
        4,
    );
    assert_eq!(r["status"], "failed");
    assert_eq!(r["requirements_complete"], false);
    assert_eq!(r["simulated_output"], "");
    assert_eq!(r["diagnostics"][0]["code"], "ABS-CAP-004");
}

#[test]
fn runtime_failures_and_limits_keep_their_existing_exit_codes() {
    let dir = TestDir::new("show 1\nshow 1 / 0\nshow 2");
    let r = dir.json(3);
    assert_eq!(r["status"], "failed");
    assert_eq!(r["simulated_output"], "1\n");
    assert_eq!(r["diagnostics"][0]["code"], "ABS-RUN-002");
    dir.write("test.abs", "show \"abcdef\"");
    dir.write(
        "policy.toml",
        "policy_version = 1\n[console]\nwrite = true\n[limits]\nmax_output_bytes = 3",
    );
    let r = report(
        dir.run(&[
            "test.abs",
            "--dry-run",
            "-p",
            "policy.toml",
            "--format",
            "json",
        ]),
        3,
    );
    assert_eq!(r["simulated_output"], "");
    assert_eq!(r["simulated_writes"], 0);
    assert_eq!(r["diagnostics"][0]["code"], "ABS-RUN-003");
}

#[test]
fn human_report_labels_and_escapes_simulated_output() {
    let dir = TestDir::new("show \"linha\\nmais\"");
    let output = dir.run(&["test.abs", "--dry-run"]);
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.starts_with("Simulation: complete"));
    assert!(stdout.contains("Simulated output (escaped): linha\\nmais\\n"));
    assert!(!stdout.contains("\nmais\n"));
}

#[test]
fn human_incomplete_report_separates_diagnostic_from_simulated_output() {
    let dir = TestDir::new("ask nome = \"Nome? \"");
    let output = dir.run(&["test.abs", "--dry-run"]);
    assert_eq!(output.status.code(), Some(6));
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stdout.starts_with("Simulation: incomplete"));
    assert!(stdout.contains("Simulated output (escaped): Nome? "));
    assert!(stderr.contains("ABS-DRY-001"));
}

#[test]
fn rejects_duplicate_dry_run_check_combination_and_filesystem_flags() {
    let dir = TestDir::new("show 42");
    for args in [
        vec!["test.abs", "--dry-run", "--dry-run"],
        vec!["check", "test.abs", "--dry-run"],
        vec!["test.abs", "--dry-run", "--read", "entrada"],
        vec!["test.abs", "--dry-run", "--write", "saida"],
    ] {
        let out = dir.run(&args);
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty());
        assert!(String::from_utf8_lossy(&out.stderr).contains("ABS-CLI-001"));
    }
}

#[test]
fn help_documents_dry_run_and_normal_run_still_emits_raw_output() {
    let dir = TestDir::new("show 42");
    let help = dir.run(&["--help"]);
    let stdout = String::from_utf8_lossy(&help.stdout);
    assert!(stdout.contains("simulate FILE"));
    assert!(stdout.contains("--with FILE.toml"));
    assert!(stdout.contains("--dry-run"));
    let run = dir.run(&["test.abs"]);
    assert!(run.status.success());
    assert_eq!(run.stdout.as_slice(), b"42\n");
}

const VIRTUAL_FILES: &str = r#"
simulation_version = 1
directories = ["entrada", "saida"]
absent = ["saida/resultado.txt"]
[files]
"entrada/dados.txt" = "dados virtuais"
[grants]
read = ["entrada", "saida"]
write = ["saida"]
"#;

fn with_simulation(dir: &TestDir, contents: &str, exit: i32) -> Value {
    dir.write("simulacao.toml", contents);
    report(
        dir.run(&[
            "simulate",
            "test.abs",
            "--with",
            "simulacao.toml",
            "--format",
            "json",
        ]),
        exit,
    )
}

#[test]
fn simulate_read_and_save_use_only_virtual_state_even_when_real_paths_exist() {
    let dir = TestDir::new(
        "read dados from: \"entrada/dados.txt\"\nsave dados to: \"saida/resultado.txt\"\nread resultado from: \"saida/resultado.txt\"\nshow resultado",
    );
    fs::create_dir(dir.0.join("entrada")).unwrap();
    fs::create_dir(dir.0.join("saida")).unwrap();
    dir.write("entrada/dados.txt", "REAL_DATA");
    dir.write("saida/resultado.txt", "REAL_DESTINATION");
    let r = with_simulation(&dir, VIRTUAL_FILES, 0);
    assert_eq!(r["simulated_output"], "dados virtuais\n");
    assert_eq!(r["file_records"].as_array().unwrap().len(), 3);
    assert_eq!(r["file_records"][0]["operation"], "fs.read");
    assert_eq!(r["file_records"][1]["operation"], "fs.write.new");
    assert_eq!(r["file_records"][1]["outcome"], "confirmed");
    assert_eq!(r["missing_file_fixture"], false);
    assert!(!r.to_string().contains("REAL_DATA"));
    assert_eq!(
        fs::read(dir.0.join("saida/resultado.txt"))
            .unwrap()
            .as_slice(),
        b"REAL_DESTINATION"
    );
    assert_eq!(
        fs::read(dir.0.join("entrada/dados.txt"))
            .unwrap()
            .as_slice(),
        b"REAL_DATA"
    );
}

#[test]
fn simulated_write_never_creates_a_real_file_or_directory() {
    let dir = TestDir::new("save \"virtual\" to: \"saida/resultado.txt\"");
    let r = with_simulation(&dir, VIRTUAL_FILES, 0);
    assert_eq!(r["file_records"][0]["outcome"], "confirmed");
    assert_eq!(r["simulated_output"], "");
    assert!(!dir.0.join("saida").exists());
}

#[test]
fn missing_virtual_state_is_incomplete_even_if_real_file_exists() {
    let dir = TestDir::new("show 1\nread dados from: \"entrada/dados.txt\"\nshow dados");
    fs::create_dir(dir.0.join("entrada")).unwrap();
    dir.write("entrada/dados.txt", "REAL_DATA");
    let r = with_simulation(
        &dir,
        "simulation_version = 1\ndirectories = [\"entrada\"]\n[grants]\nread = [\"entrada\"]",
        6,
    );
    assert_eq!(r["status"], "incomplete");
    assert_eq!(r["missing_file_fixture"], true);
    assert_eq!(r["missing_input"], false);
    assert_eq!(r["file_records"][0]["outcome"], "unknown");
    assert_eq!(r["simulated_output"], "1\n");
    assert_eq!(r["diagnostics"][0]["code"], "ABS-DRY-001");
    assert!(!r.to_string().contains("REAL_DATA"));
}

#[test]
fn explicitly_absent_virtual_file_is_a_known_failure() {
    let dir = TestDir::new("read dados from: \"entrada/dados.txt\"");
    let r = with_simulation(
        &dir,
        "simulation_version = 1\ndirectories = [\"entrada\"]\nabsent = [\"entrada/dados.txt\"]\n[grants]\nread = [\"entrada\"]",
        3,
    );
    assert_eq!(r["status"], "failed");
    assert_eq!(r["missing_file_fixture"], false);
    assert_eq!(r["file_records"][0]["outcome"], "failed-known");
    assert_eq!(r["diagnostics"][0]["code"], "ABS-RUN-008");
}

#[test]
fn simulated_save_requires_known_absence_and_never_overwrites() {
    let dir = TestDir::new(
        "save \"one\" to: \"saida/resultado.txt\"\nsave \"two\" to: \"saida/resultado.txt\"",
    );
    let r = with_simulation(&dir, VIRTUAL_FILES, 3);
    assert_eq!(r["file_records"][0]["outcome"], "confirmed");
    assert_eq!(r["file_records"][1]["outcome"], "failed-known");
    let r = with_simulation(
        &dir,
        "simulation_version = 1\ndirectories = [\"saida\"]\n[grants]\nwrite = [\"saida\"]",
        6,
    );
    assert_eq!(r["file_records"][0]["outcome"], "unknown");
    assert!(!dir.0.join("saida").exists());
}

#[test]
fn with_supplies_console_responses_in_order() {
    let dir = TestDir::new("ask nome\nask int idade\nshow \"{nome}: {idade}\"");
    let r = with_simulation(
        &dir,
        "simulation_version = 1\ninput = [\"Gabriel\", \"22\"]",
        0,
    );
    assert_eq!(r["simulated_output"], "Gabriel: 22\n");
    assert_eq!(r["fixture_responses"], 2);
    assert_eq!(r["missing_input"], false);
    assert_eq!(r["file_records"].as_array().unwrap().len(), 0);
}

#[test]
fn with_does_not_fall_back_to_stdin_after_last_response() {
    let dir = TestDir::new("ask primeiro\nshow primeiro\nask segundo\nshow segundo");
    dir.write(
        "simulacao.toml",
        "simulation_version = 1\ninput = [\"virtual\"]",
    );
    dir.write("stdin.txt", "REAL_INPUT\n");
    let output = dir
        .command(&[
            "simulate",
            "test.abs",
            "--with",
            "simulacao.toml",
            "--format",
            "json",
        ])
        .stdin(Stdio::from(File::open(dir.0.join("stdin.txt")).unwrap()))
        .output()
        .unwrap();
    let r = report(output, 6);
    assert_eq!(r["simulated_output"], "virtual\n");
    assert_eq!(r["missing_input"], true);
    assert_eq!(r["missing_file_fixture"], false);
    assert!(!r.to_string().contains("REAL_INPUT"));
}

#[test]
fn fixture_configuration_without_grants_never_creates_authority() {
    let dir = TestDir::new("show 1\nif false:\n    read dados from: \"entrada/dados.txt\"");
    let r = with_simulation(
        &dir,
        "simulation_version = 1\ndirectories = [\"entrada\"]\n[files]\n\"entrada/dados.txt\" = \"data\"",
        4,
    );
    assert_eq!(r["diagnostics"][0]["code"], "ABS-CAP-001");
    assert_eq!(r["simulated_output"], "");
    assert!(r["file_records"].as_array().unwrap().is_empty());
}

#[test]
fn explicit_console_policy_does_not_allow_virtual_file_grants() {
    let dir = TestDir::new("show 1\nread dados from: \"entrada/dados.txt\"");
    dir.write("simulacao.toml", VIRTUAL_FILES);
    dir.write(
        "policy.toml",
        "policy_version = 1\n[console]\nread = true\nwrite = true",
    );
    let r = report(
        dir.run(&[
            "simulate",
            "test.abs",
            "--with",
            "simulacao.toml",
            "-p",
            "policy.toml",
            "--format",
            "json",
        ]),
        4,
    );
    assert_eq!(r["diagnostics"][0]["code"], "ABS-CAP-001");
    assert_eq!(r["simulated_output"], "");
    assert!(r["file_records"].as_array().unwrap().is_empty());
    dir.write("test.abs", "ask nome\nshow nome");
    dir.write(
        "simulacao.toml",
        "simulation_version = 1\ninput = [\"virtual\"]",
    );
    let r = report(
        dir.run(&[
            "simulate",
            "test.abs",
            "--with",
            "simulacao.toml",
            "-p",
            "policy.toml",
            "--format",
            "json",
        ]),
        0,
    );
    assert_eq!(r["simulated_output"], "virtual\n");
}

#[test]
fn imported_console_value_cannot_be_used_as_file_authority() {
    let dir = TestDir::new("ask caminho\nread dados from: caminho");
    let config = VIRTUAL_FILES.replace(
        "simulation_version = 1",
        "simulation_version = 1\ninput = [\"entrada/dados.txt\"]",
    );
    let r = with_simulation(&dir, &config, 4);
    assert_eq!(r["diagnostics"][0]["code"], "ABS-CAP-001");
    assert_eq!(r["fixture_responses"], 0);
    assert!(r["file_records"].as_array().unwrap().is_empty());
}

#[test]
fn invalid_simulation_config_is_redacted_and_stops_before_execution() {
    let dir = TestDir::new("show 1");
    for config in [
        "simulation_version = 2",
        "simulation_version = 1\nunknown = \"SECRET_DATA\"",
        "simulation_version = 1\ninput = [1]",
        "simulation_version = 1\ninput = [\"a\\nb\"]",
        "simulation_version = 1\n[files]\n\"entrada/a.txt\" = { path = \"SECRET_DATA\" }",
        "simulation_version = 1\n[grants]\nread = [\"../SECRET_DATA\"]",
        "simulation_version = 1\n[files]\n\"entrada/a.txt\" = \"SECRET_DATA\"",
        "simulation_version = 1\ndirectories = [\"entrada\"]\nabsent = [\"entrada/a.txt\"]\n[files]\n\"entrada/a.txt\" = \"SECRET_DATA\"",
        "simulation_version = 1\nsimulation_version = 1",
    ] {
        let r = with_simulation(&dir, config, 1);
        assert_eq!(r["status"], "failed");
        assert_eq!(r["simulated_output"], "");
        assert_eq!(r["diagnostics"][0]["code"], "ABS-CLI-001");
        assert!(!r.to_string().contains("SECRET_DATA"));
    }
}

#[test]
fn simulation_manifest_is_bounded_and_missing_or_wrong_extension_fails_cleanly() {
    let dir = TestDir::new("show 1");
    dir.write("simulacao.toml", &"x".repeat(1024 * 1024 + 1));
    for manifest in ["simulacao.toml", "missing.toml", "test.abs"] {
        let r = report(
            dir.run(&[
                "simulate", "test.abs", "--with", manifest, "--format", "json",
            ]),
            1,
        );
        assert_eq!(r["status"], "failed");
        assert_eq!(r["simulated_output"], "");
        assert_eq!(r["requirements_complete"], false);
    }
    fs::write(dir.0.join("simulacao.toml"), [0xff_u8]).unwrap();
    let r = report(
        dir.run(&[
            "simulate",
            "test.abs",
            "--with",
            "simulacao.toml",
            "--format",
            "json",
        ]),
        1,
    );
    assert_eq!(r["diagnostics"][0]["code"], "ABS-CLI-001");
}

#[test]
fn no_simulation_file_is_loaded_implicitly_and_run_never_accepts_with() {
    let dir = TestDir::new("read dados from: \"entrada/dados.txt\"");
    dir.write("simulacao.toml", VIRTUAL_FILES);
    let r = dir.json(4);
    assert_eq!(r["diagnostics"][0]["code"], "ABS-CAP-001");
    for args in [
        vec!["test.abs", "--with", "simulacao.toml"],
        vec!["run", "test.abs", "--with", "simulacao.toml"],
        vec!["check", "test.abs", "--with", "simulacao.toml"],
        vec!["simulate", "test.abs", "--with"],
        vec!["simulate", "test.abs", "--with", "--format", "json"],
        vec![
            "simulate",
            "test.abs",
            "--with",
            "simulacao.toml",
            "--with",
            "simulacao.toml",
        ],
        vec!["simulate", "test.abs", "--dry-run"],
        vec!["simulate", "test.abs", "-r", "entrada"],
        vec!["simulate", "test.abs", "-w", "saida"],
        vec!["simulate"],
    ] {
        let output = dir.run(&args);
        assert_eq!(output.status.code(), Some(1), "{args:?}: {output:?}");
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("ABS-CLI-001"));
    }
}

#[test]
fn human_simulation_reports_file_outcomes_without_paths_or_payloads() {
    let dir = TestDir::new(
        "read dados from: \"entrada/dados.txt\"\nsave dados to: \"saida/resultado.txt\"",
    );
    dir.write("simulacao.toml", VIRTUAL_FILES);
    let output = dir.run(&["simulate", "test.abs", "--with", "simulacao.toml"]);
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.starts_with("Simulation: complete"));
    assert!(stdout.contains("No real script effects executed."));
    assert!(stdout.contains("#1 fs.read: confirmed"));
    assert!(stdout.contains("#2 fs.write.new: confirmed"));
    assert!(!stdout.contains("entrada/dados.txt"));
    assert!(!stdout.contains("dados virtuais"));
}

#[test]
fn simulation_accepts_utf8_bom_and_rejects_excess_entries() {
    let dir = TestDir::new("show 7");
    let r = with_simulation(&dir, "\u{feff}simulation_version = 1", 0);
    assert_eq!(r["simulated_output"], "7\n");
    let many = (0..129)
        .map(|i| format!("\"dir{i}\""))
        .collect::<Vec<_>>()
        .join(",");
    let r = with_simulation(
        &dir,
        &format!("simulation_version = 1\ndirectories = [{many}]"),
        1,
    );
    assert_eq!(r["diagnostics"][0]["code"], "ABS-CLI-001");
    let many = vec!["\"\""; 129].join(",");
    let r = with_simulation(
        &dir,
        &format!("simulation_version = 1\ninput = [{many}]"),
        1,
    );
    assert_eq!(r["diagnostics"][0]["code"], "ABS-CLI-001");
}
