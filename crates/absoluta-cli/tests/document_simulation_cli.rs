use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

const PROGRAM: &str = include_str!("../../../examples/data/document_inspection.abs");
const FIXTURES: &str = include_str!("../../../examples/simulations/inspecao.toml");
const REAL: &[u8] = b"REAL FILE MUST NOT BE READ";

struct TestDir(PathBuf);
impl TestDir {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = Self(
            std::env::temp_dir().join(format!("absoluta-document-sim-{}-{id}", std::process::id())),
        );
        fs::create_dir(&dir.0).unwrap();
        fs::create_dir(dir.0.join("entrada")).unwrap();
        for name in ["clientes.xlsx", "clientes.csv", "clientes.json"] {
            fs::write(dir.0.join("entrada").join(name), REAL).unwrap();
        }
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
        for name in ["clientes.xlsx", "clientes.csv", "clientes.json"] {
            assert_eq!(fs::read(self.0.join("entrada").join(name)).unwrap(), REAL);
        }
        assert_eq!(fs::read_dir(self.0.join("entrada")).unwrap().count(), 3);
    }
}
impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn inspection_example_uses_only_virtual_fixtures_and_no_write_grant() {
    let dir = TestDir::new();
    let result = dir.simulate();
    assert!(result.status.success(), "{result:?}");
    let report: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(report["status"], "complete");
    assert_eq!(report["real_script_effects"], false);
    let expected = "[\"Clientes\", \"Outra\"]\n[\"id\", \"nome\", \"idade\", \"ativo\"]\n\"id\"\t\"nome\"\t\"idade\"\t\"ativo\"\n\"00001\"\t\"João & Ana\"\t21\ttrue\nRows: 1 (showing 1)\n[\"id\", \"nome\", \"idade\", \"ativo\"]\n\"id\"\t\"nome\"\t\"idade\"\t\"ativo\"\n\"00001\"\t\"João & Ana\"\t21\ttrue\nRows: 1 (showing 1)\n";
    assert_eq!(report["simulated_output"], expected);
    dir.assert_untouched();
}

#[test]
fn denies_missing_read_grant_before_disclosure() {
    let dir = TestDir::new();
    fs::write(
        dir.0.join("sim.toml"),
        FIXTURES.replace("read = [\"entrada\"]", "read = []"),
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
fn ordinary_execution_cannot_activate_inspection() {
    let dir = TestDir::new();
    for args in [vec!["run", "prog.abs"], vec!["prog.abs"]] {
        assert!(!dir.run(&args).status.success());
        dir.assert_untouched();
    }
}

#[test]
fn inspection_coexists_with_existing_depth_boundaries_on_normal_cli_stack() {
    for (prefix, expected) in [
        (include_str!("fixtures/depth_boundary.abs"), "128\n1\n"),
        (include_str!("fixtures/depth_inference.abs"), "129\n258\n"),
    ] {
        let dir = TestDir::new();
        fs::write(dir.0.join("prog.abs"), format!("{prefix}\n{PROGRAM}")).unwrap();
        let result = dir.simulate();
        assert!(result.status.success(), "{result:?}");
        let report: Value = serde_json::from_slice(&result.stdout).unwrap();
        assert_eq!(report["status"], "complete");
        assert_eq!(report["real_script_effects"], false);
        let output = report["simulated_output"].as_str().unwrap();
        assert!(output.starts_with(expected), "{output}");
        assert!(output.contains("João & Ana"), "{output}");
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
