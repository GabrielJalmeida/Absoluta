use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

const SOURCE: &str = include_str!("../../../examples/data/ai_classify_simulation.abs");
const FIXTURE: &str = include_str!("../../../examples/simulations/chamados-ai.toml");

struct TestDir(PathBuf);

impl TestDir {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("absoluta-ai-replay-{}-{id}", std::process::id()));
        fs::create_dir(&path).unwrap();
        fs::create_dir(path.join("entrada")).unwrap();
        fs::create_dir(path.join("saida")).unwrap();
        fs::write(
            path.join("entrada/chamados.csv"),
            b"REAL FILE MUST NOT BE READ",
        )
        .unwrap();
        fs::write(path.join("prog.abs"), SOURCE).unwrap();
        fs::write(path.join("sim.toml"), FIXTURE).unwrap();
        Self(path)
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_absoluta"))
            .current_dir(&self.0)
            .env("APPDATA", &self.0)
            .env("XDG_CONFIG_HOME", &self.0)
            .env("HOME", &self.0)
            .env("GEMINI_API_KEY", "SYNTHETIC_KEY_MUST_NOT_APPEAR")
            .args(args)
            .output()
            .unwrap()
    }

    fn fixture(&self, text: &str) {
        fs::write(self.0.join("sim.toml"), text).unwrap();
    }

    fn simulate(&self) -> (Output, Value) {
        let output = self.run(&[
            "simulate", "prog.abs", "--with", "sim.toml", "--format", "json",
        ]);
        let report =
            serde_json::from_slice(&output.stdout).unwrap_or_else(|_| panic!("{output:?}"));
        (output, report)
    }

    fn no_real_effects(&self) {
        assert_eq!(
            fs::read(self.0.join("entrada/chamados.csv")).unwrap(),
            b"REAL FILE MUST NOT BE READ"
        );
        assert!(!self.0.join("saida/classificados.csv").exists());
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn explicit_ai_replay_is_offline_and_deterministic() {
    let d = TestDir::new();
    let (a, report) = d.simulate();
    assert!(a.status.success(), "{a:?}");
    assert!(a.stderr.is_empty());
    assert_eq!(report["status"], "complete");
    assert_eq!(report["real_script_effects"], false);
    assert_eq!(report["ai_replay"]["consumed"], 3);
    assert_eq!(report["ai_replay"]["calls"], 3);
    assert_eq!(report["ai_replay"]["remaining"], 0);
    assert_eq!(report["file_records"].as_array().unwrap().len(), 2);
    assert_eq!(report["requirements"].as_array().unwrap().len(), 4);
    assert!(
        report["requirements"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["kind"] == "ai.invoke" && r["target"] == "classify@1")
    );
    assert!(
        report["simulated_output"]
            .as_str()
            .unwrap()
            .contains("Chamados financeiros: 1\n")
    );
    assert!(
        report["simulated_output"]
            .as_str()
            .unwrap()
            .contains("\"abstained\"")
    );
    assert!(
        report["simulated_output"]
            .as_str()
            .unwrap()
            .contains("\"empty_input\"")
    );
    let (b, _) = d.simulate();
    assert_eq!(a.stdout, b.stdout);
    d.no_real_effects();
}

#[test]
fn saved_provider_does_not_grant_live_execution_or_change_replay() {
    let d = TestDir::new();
    let (baseline, _) = d.simulate();
    assert!(baseline.status.success(), "{baseline:?}");

    for profile in ["local", "gemini"] {
        let configured = d.run(&["set", "ai", profile]);
        assert!(configured.status.success(), "{configured:?}");
        assert!(!String::from_utf8_lossy(&configured.stdout).contains("SYNTHETIC_KEY"));
        let (replayed, _) = d.simulate();
        assert!(replayed.status.success(), "{replayed:?}");
        assert_eq!(baseline.stdout, replayed.stdout);
        let live = d.run(&["run", "prog.abs"]);
        assert_eq!(live.status.code(), Some(2), "{live:?}");
        assert!(live.stdout.is_empty());
        assert!(String::from_utf8_lossy(&live.stderr).contains("ABS-SEM-001"));
        d.no_real_effects();
    }

    // A replay must not even depend on a valid live-provider preference.
    fs::write(d.0.join("absoluta/ai-profile.toml"), b"invalid TOML").unwrap();
    let (replayed, _) = d.simulate();
    assert!(replayed.status.success(), "{replayed:?}");
    assert_eq!(baseline.stdout, replayed.stdout);
    d.no_real_effects();
}

#[test]
fn deny_without_grant_even_if_responses_supplied() {
    // Strip the grant as a whole line regardless of checkout line endings.
    let grant = "ai = [\"classify@1\"]";
    assert_eq!(FIXTURE.lines().filter(|line| *line == grant).count(), 1);
    let without_grant = FIXTURE
        .lines()
        .filter(|line| *line != grant)
        .collect::<Vec<_>>()
        .join("\n");

    // Exercise the denial on both Unix and Windows fixture line endings.
    let crlf = without_grant.replace('\n', "\r\n");
    for fixture in [&without_grant, &crlf] {
        let d = TestDir::new();
        d.fixture(fixture);
        let (output, report) = d.simulate();
        assert_eq!(output.status.code(), Some(4), "{output:?}");
        assert_eq!(report["ai_replay"]["calls"], 0);
        assert_eq!(report["simulated_output"], "");
        assert!(report["file_records"].as_array().unwrap().is_empty());
        d.no_real_effects();
    }
}

#[test]
fn mismatch_and_missing_do_not_fabricate_result() {
    let d = TestDir::new();
    // Replace only the expected text, not the virtual file payload.
    d.fixture(&FIXTURE.replace(
        "text = \"Preciso da segunda via do boleto\"",
        "text = \"PRIVATE_SENTINEL\"",
    ));
    let (out, report) = d.simulate();
    assert_eq!(out.status.code(), Some(6));
    assert_eq!(report["status"], "incomplete");
    assert_eq!(report["ai_replay"]["mismatched"], true);
    assert_eq!(report["ai_replay"]["consumed"], 0);
    assert_eq!(report["file_records"].as_array().unwrap().len(), 1);
    assert!(!String::from_utf8_lossy(&out.stdout).contains("PRIVATE_SENTINEL"));
    let last = FIXTURE.rfind("[[ai.steps]]").unwrap();
    d.fixture(&FIXTURE[..last]);
    let (out, report) = d.simulate();
    assert_eq!(out.status.code(), Some(6));
    assert_eq!(report["ai_replay"]["missing"], true);
    assert_eq!(report["ai_replay"]["consumed"], 2);
    assert_eq!(report["simulated_output"], "");
    d.no_real_effects();
}

#[test]
fn malformed_replay_config_is_denied_without_echo() {
    let d = TestDir::new();
    for bad in [
        FIXTURE.replace("replay_version = 1", "replay_version = 2"),
        FIXTURE.replace("intent = \"classify@1\"", "intent = \"PRIVATE_SENTINEL\""),
        FIXTURE.replace("abstain = true", "abstain = false"),
        FIXTURE.replace(
            "abstain = true",
            "abstain = true\nresponse = \"PRIVATE_SENTINEL\"",
        ),
        format!("{FIXTURE}\n[ai.limits]\ncalls = 129\n"),
        format!("{FIXTURE}\n[ai.limits]\nprovider = \"PRIVATE_SENTINEL\"\n"),
    ] {
        d.fixture(&bad);
        let (out, report) = d.simulate();
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        assert_eq!(report["simulated_output"], "");
        assert!(report["file_records"].as_array().unwrap().is_empty());
        assert!(!String::from_utf8_lossy(&out.stdout).contains("PRIVATE_SENTINEL"));
        assert!(!String::from_utf8_lossy(&out.stderr).contains("PRIVATE_SENTINEL"));
    }
    d.no_real_effects();
}

#[test]
fn narrowed_budget_and_provider_failure_do_not_use_semantic_fallback() {
    let d = TestDir::new();
    d.fixture(&format!("{FIXTURE}\n[ai.limits]\ncalls = 2\n"));
    let (out, report) = d.simulate();
    assert_eq!(out.status.code(), Some(3));
    assert_eq!(report["ai_replay"]["calls"], 0);
    assert_eq!(report["file_records"].as_array().unwrap().len(), 1);
    d.fixture(&FIXTURE.replace("abstain = true", "failure = \"timeout\""));
    let (out, report) = d.simulate();
    assert_eq!(out.status.code(), Some(3));
    assert_eq!(report["ai_replay"]["calls"], 3);
    assert_eq!(report["diagnostics"][0]["code"], "ABS-RUN-010");
    assert_eq!(report["simulated_output"], "");
    d.no_real_effects();
}

#[test]
fn no_implicit_replay_or_live_execution() {
    let d = TestDir::new();
    for args in [
        vec!["run", "prog.abs"],
        vec!["simulate", "prog.abs"],
        vec!["prog.abs"],
    ] {
        let out = d.run(&args);
        assert_eq!(out.status.code(), Some(2), "{out:?}");
        assert!(String::from_utf8_lossy(&out.stderr).contains("ABS-SEM-001"));
    }
    let grant_without_replay = FIXTURE.split("[ai]").next().unwrap();
    d.fixture(grant_without_replay);
    let (out, report) = d.simulate();
    assert_eq!(out.status.code(), Some(4));
    assert!(report["file_records"].as_array().unwrap().is_empty());
    d.no_real_effects();
}

#[test]
fn policy_remains_a_ceiling_not_an_ai_grant() {
    let d = TestDir::new();
    fs::write(
        d.0.join("policy.toml"),
        "policy_version = 1\n[console]\nwrite = true\n",
    )
    .unwrap();
    let out = d.run(&[
        "simulate",
        "prog.abs",
        "--with",
        "sim.toml",
        "--policy",
        "policy.toml",
        "--format",
        "json",
    ]);
    assert_eq!(out.status.code(), Some(4), "{out:?}");
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["ai_replay"]["calls"], 0);
    assert!(report["file_records"].as_array().unwrap().is_empty());
    d.no_real_effects();
}

#[test]
fn static_check_reports_ai_without_execution_or_provider_configuration() {
    let d = TestDir::new();
    let configured = d.run(&["set", "ai", "gemini"]);
    assert!(configured.status.success());
    fs::write(d.0.join("absoluta/ai-profile.toml"), b"invalid TOML").unwrap();
    let out = d.run(&["check", "prog.abs", "--format", "json"]);
    assert!(out.status.success(), "{out:?}");
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(
        report["requirements"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["kind"] == "ai.invoke" && r["target"] == "classify@1")
    );
    assert!(!String::from_utf8_lossy(&out.stdout).contains("SYNTHETIC_KEY"));
    d.no_real_effects();
}

#[test]
fn static_check_with_policy_still_denies_missing_permissions() {
    let d = TestDir::new();
    fs::write(
        d.0.join("policy.toml"),
        "policy_version = 1\n[console]\nwrite = true\n",
    )
    .unwrap();
    let out = d.run(&["check", "prog.abs", "--policy", "policy.toml"]);
    assert_eq!(out.status.code(), Some(4), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stderr).contains("ABS-CAP-001"));
    d.no_real_effects();
}
