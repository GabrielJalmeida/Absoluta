use std::process::{Command, Output};

const PREVIEW: &str = "../../examples/data/f4c_preview.abs";

fn invoke(command: &str, path: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_absoluta"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args([command, path])
        .output()
        .expect("failed to execute Absoluta CLI")
}

#[test]
fn inspects_new_table_syntax_without_executing() {
    for (command, expected) in [("ast", "ReadTable"), ("lowered", "TableRead")] {
        let output = invoke(command, PREVIEW);
        assert!(output.status.success());
        assert!(output.stderr.is_empty());
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert!(stdout.contains(expected));
        assert!(stdout.contains("Filter"));
    }
}

#[test]
fn table_execution_and_simulation_remain_blocked() {
    for command in ["run", "simulate"] {
        let output = invoke(command, PREVIEW);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(2), "{command}: {stderr}");
        assert!(stderr.contains("ABS-SEM-001"), "{command}: {stderr}");
        if command == "simulate" {
            // Analysis failures have a status report, but no simulated
            // program output or operations; no checked program reached the host.
            assert!(
                stdout.lines().eq([
                    "Simulation: failed",
                    "No real script effects executed.",
                    "Potential requirements: unknown",
                ]),
                "unexpected simulation report: {stdout}"
            );
        } else {
            assert!(stdout.is_empty(), "{command}: {stdout}");
        }
    }
}

#[test]
fn reports_column_errors_before_execution_gate_or_host() {
    for command in ["check", "run", "simulate"] {
        let output = invoke(command, "tests/fixtures/table_unknown_column.abs");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(2), "{command}: {stderr}");
        assert!(stderr.contains("ABS-NAME-001"), "{command}: {stderr}");
        assert!(stderr.contains(":6:28"), "{command}: {stderr}");
        assert!(!stderr.contains("ABS-SRC-001"), "{command}: {stderr}");
        if command == "simulate" {
            assert!(String::from_utf8_lossy(&output.stdout).lines().eq([
                "Simulation: failed",
                "No real script effects executed.",
                "Potential requirements: unknown",
            ]));
        } else {
            assert!(output.stdout.is_empty(), "{command}");
        }
    }
}

#[test]
fn table_preview_passes_static_check_without_running() {
    let output = invoke("check", PREVIEW);
    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty());
    assert_eq!(output.stdout.as_slice(), b"Check OK\n");
}
