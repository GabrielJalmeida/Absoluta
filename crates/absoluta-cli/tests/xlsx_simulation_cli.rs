use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

const PROGRAM: &str = include_str!("../../../examples/data/xlsx_simulation.abs");
const FIXTURES: &str = include_str!("../../../examples/simulations/clientes-xlsx.toml");
const REAL: &[u8] = b"REAL FILE MUST NOT BE READ";

struct TestDir(PathBuf);
impl TestDir {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = Self(
            std::env::temp_dir().join(format!("absoluta-xlsx-sim-{}-{id}", std::process::id())),
        );
        fs::create_dir(&dir.0).unwrap();
        fs::create_dir(dir.0.join("entrada")).unwrap();
        fs::create_dir(dir.0.join("saida")).unwrap();
        fs::write(dir.0.join("entrada/clientes.xlsx"), REAL).unwrap();
        fs::write(dir.0.join("prog.abs"), PROGRAM).unwrap();
        fs::write(dir.0.join("sim.toml"), FIXTURES).unwrap();
        dir
    }
    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_absoluta"))
            .current_dir(&self.0)
            .args(args)
            .output()
            .unwrap()
    }
    fn simulate(&self) -> Output {
        self.run(&[
            "simulate", "prog.abs", "--with", "sim.toml", "--format", "json",
        ])
    }
    fn assert_untouched(&self) {
        assert_eq!(
            fs::read(self.0.join("entrada/clientes.xlsx")).unwrap(),
            REAL
        );
        assert!(!self.0.join("saida/ativos.json").exists());
    }
}
impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn binary_fixture_not_real_file_is_read() {
    let dir = TestDir::new();
    let result = dir.simulate();
    assert!(result.status.success(), "{result:?}");
    let report: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(report["status"], "complete");
    assert_eq!(report["real_script_effects"], false);
    assert_eq!(
        report["simulated_output"],
        "id\tnome\tidade\tativo\n\"00001\"\t\"João & Ana\"\t21\ttrue\nRows: 1 (showing 1)\nClientes ativos: 1\n"
    );
    dir.assert_untouched();
}

#[test]
fn malformed_hex_cannot_fall_back_to_real_paths() {
    let dir = TestDir::new();
    for invalid in ["0", "gg", "50 4b", "entrada/clientes.xlsx", "é"] {
        let config = format!(
            "simulation_version = 1\ndirectories = [\"entrada\", \"saida\"]\n[files_hex]\n\"entrada/clientes.xlsx\" = \"{invalid}\"\n"
        );
        fs::write(dir.0.join("sim.toml"), config).unwrap();
        assert!(!dir.simulate().status.success());
        dir.assert_untouched();
    }
}

#[test]
fn duplicate_virtual_path_rejected() {
    let dir = TestDir::new();
    fs::write(
        dir.0.join("sim.toml"),
        format!("{FIXTURES}\n[files]\n\"entrada/clientes.xlsx\" = \"not a workbook\"\n"),
    )
    .unwrap();
    assert!(!dir.simulate().status.success());
    dir.assert_untouched();
}

#[test]
fn missing_write_grant_denied_before_output() {
    let dir = TestDir::new();
    fs::write(
        dir.0.join("sim.toml"),
        FIXTURES.replace("write = [\"saida\"]", "write = []"),
    )
    .unwrap();
    let result = dir.simulate();
    assert_eq!(result.status.code(), Some(4), "{result:?}");
    let report: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(report["status"], "failed");
    assert_eq!(report["simulated_output"], "");
    dir.assert_untouched();
}

#[test]
fn ordinary_execution_cannot_activate_xlsx() {
    let dir = TestDir::new();
    for args in [vec!["run", "prog.abs"], vec!["prog.abs"]] {
        assert!(!dir.run(&args).status.success());
        dir.assert_untouched();
    }
}

#[test]
fn static_check_reports_read_requirement_without_decoding_documents() {
    let dir = TestDir::new();
    let result = dir.run(&["check", "prog.abs", "--format", "json"]);
    assert!(result.status.success(), "{result:?}");
    assert!(result.stderr.is_empty());
    let report: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(report["ok"], true);
    let requirements = report["requirements"].as_array().unwrap();
    assert!(requirements.iter().any(|r| r["kind"] == "fs.read"));
    dir.assert_untouched();
}
