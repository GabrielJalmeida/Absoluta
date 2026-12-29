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
        let dir = Self(
            std::env::temp_dir().join(format!("absoluta-json-sim-{}-{id}", std::process::id())),
        );
        fs::create_dir(&dir.0).unwrap();
        fs::create_dir(dir.0.join("entrada")).unwrap();
        fs::create_dir(dir.0.join("saida")).unwrap();
        fs::write(
            dir.0.join("entrada/clientes.json"),
            b"REAL FILE MUST NOT BE READ",
        )
        .unwrap();
        fs::write(
            dir.0.join("prog.abs"),
            include_str!("../../../examples/data/json_simulation.abs"),
        )
        .unwrap();
        fs::write(
            dir.0.join("sim.toml"),
            include_str!("../../../examples/simulations/clientes-json.toml"),
        )
        .unwrap();
        dir
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_absoluta"))
            .current_dir(&self.0)
            .args(args)
            .output()
            .unwrap()
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn explicit_simulation_uses_virtual_data_and_never_touches_real_json() {
    let dir = TestDir::new();
    let result = dir.run(&[
        "simulate", "prog.abs", "--with", "sim.toml", "--format", "json",
    ]);
    assert!(result.status.success(), "{result:?}");
    assert!(result.stderr.is_empty());
    let report: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(report["status"], "complete");
    assert_eq!(report["real_script_effects"], false);
    assert_eq!(
        report["simulated_output"],
        "id\tnome\tidade\tativo\n\"0001\"\t\"Gabriel\"\t22\ttrue\n\"0003\"\t\"Ana\"\t26\ttrue\nRows: 2 (showing 2)\nClientes ativos: 2\n"
    );
    assert!(!dir.0.join("saida/ativos.csv").exists());
    assert_eq!(
        fs::read(dir.0.join("entrada/clientes.json")).unwrap(),
        b"REAL FILE MUST NOT BE READ"
    );
}

#[test]
fn real_execution_and_implicit_simulation_remain_blocked() {
    let dir = TestDir::new();
    for args in [
        vec!["run", "prog.abs"],
        vec!["simulate", "prog.abs"],
        vec!["prog.abs"],
    ] {
        let result = dir.run(&args);
        assert_eq!(result.status.code(), Some(2), "{result:?}");
        assert!(String::from_utf8_lossy(&result.stderr).contains("ABS-SEM-001"));
        assert!(!dir.0.join("saida/ativos.csv").exists());
    }

    // An installed default binary cannot opt into the real port even
    // when the workspace's dev-dependencies enable Core test features.
    #[cfg(not(all(feature = "experimental-files", any(windows, unix))))]
    {
        let result = dir.run(&["prog.abs", "-r", "entrada", "-w", "saida"]);
        assert_eq!(result.status.code(), Some(1), "{result:?}");
        assert!(result.stdout.is_empty());
        assert!(String::from_utf8_lossy(&result.stderr).contains("ABS-CLI-001"));
        assert!(!dir.0.join("saida/ativos.csv").exists());
    }

    let result = dir.run(&[
        "simulate", "prog.abs", "--with", "sim.toml", "-r", "entrada",
    ]);
    assert_eq!(result.status.code(), Some(1), "{result:?}");
    assert!(result.stdout.is_empty());
    assert!(!dir.0.join("saida/ativos.csv").exists());
}

#[test]
fn explicit_simulation_rejects_missing_write_grant_before_output() {
    let dir = TestDir::new();
    let config = include_str!("../../../examples/simulations/clientes-json.toml")
        .replace("write = [\"saida\"]", "write = []");
    fs::write(dir.0.join("sim.toml"), config).unwrap();
    let result = dir.run(&[
        "simulate", "prog.abs", "--with", "sim.toml", "--format", "json",
    ]);
    assert_eq!(result.status.code(), Some(4), "{result:?}");
    let report: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(report["status"], "failed");
    assert_eq!(report["real_script_effects"], false);
    assert_eq!(report["simulated_output"], "");
    assert!(!dir.0.join("saida/ativos.csv").exists());
}

#[test]
fn static_check_reports_file_requirements_without_reading_documents() {
    let dir = TestDir::new();
    fs::remove_file(dir.0.join("entrada/clientes.json")).unwrap();
    let result = dir.run(&["check", "prog.abs", "--format", "json"]);
    assert!(result.status.success(), "{result:?}");
    assert!(result.stderr.is_empty());
    let report: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(report["ok"], true);
    let requirements = report["requirements"].as_array().unwrap();
    for kind in ["fs.read", "fs.write.new", "console.write"] {
        assert!(requirements.iter().any(|r| r["kind"] == kind));
    }
    assert!(!dir.0.join("entrada/clientes.json").exists());
    assert_eq!(fs::read_dir(dir.0.join("saida")).unwrap().count(), 0);
}
