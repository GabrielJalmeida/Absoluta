use serde_json::Value;
use std::process::{Command, Output};

const FIRST_PROGRAM: &str = "../../examples/core/first_program.abs";

fn invoke(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_absoluta"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(args)
        .output()
        .unwrap()
}

fn parse_report(output: &Output, expected_exit: i32) -> Value {
    assert_eq!(output.status.code(), Some(expected_exit));
    assert!(output.stderr.is_empty());

    let report: Value = serde_json::from_slice(&output.stdout).unwrap();

    assert_eq!(report["schema_version"], 1);
    assert!(report["diagnostics"].is_array());
    assert!(report["requirements"].is_array());

    report
}

#[test]
fn reports_valid_program_as_json() {
    let output = invoke(&["check", FIRST_PROGRAM, "--format", "json"]);

    let report = parse_report(&output, 0);

    assert_eq!(report["ok"], true);
    assert_eq!(report["file"], FIRST_PROGRAM);
    assert_eq!(report["truncated"], false);

    assert!(report["diagnostics"].as_array().unwrap().is_empty());
}

#[test]
fn reports_semantic_error_with_span() {
    let output = invoke(&[
        "check",
        "tests/fixtures/runtime_unknown_name.abs",
        "--format",
        "json",
    ]);

    let report = parse_report(&output, 2);

    assert_eq!(report["ok"], false);
    assert_eq!(report["requirements"], serde_json::json!([]));

    let diagnostics = report["diagnostics"].as_array().unwrap();

    assert_eq!(diagnostics.len(), 1);

    let diagnostic = &diagnostics[0];

    assert_eq!(diagnostic["code"], "ABS-NAME-001");
    assert_eq!(diagnostic["severity"], "error");
    assert_eq!(diagnostic["line"], 2);
    assert_eq!(diagnostic["column"], 6);

    let start = diagnostic["span"]["start_byte"].as_u64().unwrap();

    let end = diagnostic["span"]["end_byte"].as_u64().unwrap();

    assert!(end > start);
}

#[test]
fn reports_multiple_syntax_errors_as_json() {
    let output = invoke(&[
        "check",
        "tests/fixtures/invalid_syntax.abs",
        "--format",
        "json",
    ]);

    let report = parse_report(&output, 2);

    assert_eq!(report["ok"], false);

    let diagnostics = report["diagnostics"].as_array().unwrap();

    assert_eq!(diagnostics.len(), 2);

    for diagnostic in diagnostics {
        assert_eq!(diagnostic["code"], "ABS-PAR-001");
    }
}

#[test]
fn reports_missing_source_as_json() {
    let output = invoke(&[
        "check",
        "tests/fixtures/nonexistent_json_test.abs",
        "--format",
        "json",
    ]);

    let report = parse_report(&output, 1);

    assert_eq!(report["ok"], false);

    let diagnostic = &report["diagnostics"][0];

    assert_eq!(diagnostic["code"], "ABS-SRC-001");
    assert!(diagnostic["span"].is_null());
    assert!(diagnostic["line"].is_null());
    assert!(diagnostic["column"].is_null());
}

#[test]
fn preserves_unicode_and_special_characters_in_json() {
    let filename = r#"arquivo com "aspas" e ação.toml"#;

    let output = invoke(&["check", filename, "--format", "json"]);

    let report = parse_report(&output, 1);

    assert_eq!(report["file"], filename);
    assert_eq!(report["ok"], false);
    assert_eq!(report["diagnostics"][0]["code"], "ABS-CLI-001");
}

#[test]
fn json_check_does_not_execute_program() {
    let output = invoke(&[
        "check",
        "tests/fixtures/runtime_division_by_zero.abs",
        "--format",
        "json",
    ]);

    let report = parse_report(&output, 0);

    assert_eq!(report["ok"], true);

    assert!(report["diagnostics"].as_array().unwrap().is_empty());
}

#[test]
fn accepts_explicit_human_format() {
    let output = invoke(&["check", FIRST_PROGRAM, "--format", "human"]);

    assert!(output.status.success());
    assert!(output.stderr.is_empty());

    assert_eq!(output.stdout.as_slice(), b"Check OK\n");
}

#[test]
fn rejects_invalid_diagnostic_formats() {
    let output = invoke(&["check", FIRST_PROGRAM, "--format", "invalid"]);

    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());

    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(stderr.contains("ABS-CLI-001"));
    assert!(stderr.contains("expected diagnostic format"));
}

fn parse_runtime_diagnostics(output: &Output, expected_exit: i32) -> Vec<Value> {
    assert_eq!(output.status.code(), Some(expected_exit));

    let stderr = std::str::from_utf8(&output.stderr).unwrap();

    assert!(!stderr.is_empty());

    stderr
        .lines()
        .map(|line| {
            let diagnostic: Value = serde_json::from_str(line).unwrap();

            assert_eq!(diagnostic["schema_version"], 1);

            diagnostic
        })
        .collect()
}

#[test]
fn json_run_preserves_program_output() {
    let output = invoke(&["run", FIRST_PROGRAM, "--format", "json"]);

    assert!(output.status.success());
    assert!(output.stderr.is_empty());

    assert_eq!(
        output.stdout.as_slice(),
        "Hello, World!\n\
         Minha primeira linguagem de programação\n\
         20\n\
         30\n\
         true\n"
            .as_bytes()
    );
}

#[test]
fn accepts_direct_json_execution() {
    let output = invoke(&[FIRST_PROGRAM, "--format", "json"]);

    let regular = invoke(&["run", FIRST_PROGRAM]);

    assert!(output.status.success());
    assert!(output.stderr.is_empty());

    assert_eq!(output.stdout, regular.stdout);
}

#[test]
fn reports_runtime_failure_as_json() {
    let output = invoke(&[
        "run",
        "tests/fixtures/runtime_division_by_zero.abs",
        "--format",
        "json",
    ]);

    assert_eq!(output.stdout.as_slice(), b"antes\n");

    let diagnostics = parse_runtime_diagnostics(&output, 3);

    assert_eq!(diagnostics.len(), 1);

    assert_eq!(diagnostics[0]["code"], "ABS-RUN-002");
}

#[test]
fn json_run_rejects_semantic_errors_before_output() {
    let output = invoke(&[
        "run",
        "tests/fixtures/runtime_unknown_name.abs",
        "--format",
        "json",
    ]);

    assert!(output.stdout.is_empty());

    let diagnostics = parse_runtime_diagnostics(&output, 2);

    assert_eq!(diagnostics.len(), 1);

    assert_eq!(diagnostics[0]["code"], "ABS-NAME-001");
}

#[test]
fn json_run_reports_multiple_syntax_errors() {
    let output = invoke(&[
        "run",
        "tests/fixtures/invalid_syntax.abs",
        "--format",
        "json",
    ]);

    assert!(output.stdout.is_empty());

    let diagnostics = parse_runtime_diagnostics(&output, 2);

    assert_eq!(diagnostics.len(), 2);

    for diagnostic in diagnostics {
        assert_eq!(diagnostic["code"], "ABS-PAR-001");
    }
}

#[test]
fn json_run_reports_missing_source() {
    let output = invoke(&[
        "run",
        "tests/fixtures/nonexistent_json_test.abs",
        "--format",
        "json",
    ]);

    assert!(output.stdout.is_empty());

    let diagnostics = parse_runtime_diagnostics(&output, 1);

    assert_eq!(diagnostics.len(), 1);

    assert_eq!(diagnostics[0]["code"], "ABS-SRC-001");
}
#[test]
fn limits_json_diagnostics() {
    let source = "tests/fixtures/json_many_errors.abs";

    let check = invoke(&["check", source, "--format", "json"]);

    let report = parse_report(&check, 2);

    assert_eq!(report["ok"], false);
    assert_eq!(report["truncated"], true);

    assert_eq!(report["diagnostics"].as_array().unwrap().len(), 32);

    let run = invoke(&["run", source, "--format", "json"]);

    assert!(run.stdout.is_empty());

    let diagnostics = parse_runtime_diagnostics(&run, 2);

    assert_eq!(diagnostics.len(), 32);

    assert_eq!(diagnostics.last().unwrap()["truncated"], true);

    for diagnostic in &diagnostics[..31] {
        assert_eq!(diagnostic["truncated"], false);
    }
}

#[test]
fn rejects_invalid_run_diagnostic_formats() {
    for args in [
        vec!["run", FIRST_PROGRAM, "--format", "invalid"],
        vec![FIRST_PROGRAM, "--format", "invalid"],
    ] {
        let output = invoke(&args);

        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());

        assert!(String::from_utf8_lossy(&output.stderr).contains("ABS-CLI-001"));
    }
}

#[test]
fn reports_index_bounds_error_with_json_span() {
    let output = invoke(&[
        "run",
        "tests/fixtures/runtime_index_error.abs",
        "--format",
        "json",
    ]);
    assert!(output.stdout.is_empty());
    let diagnostics = parse_runtime_diagnostics(&output, 3);
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0]["code"], "ABS-RUN-004");
    assert_eq!(diagnostics[0]["line"], 2);
    assert_eq!(diagnostics[0]["column"], 14);
}

#[test]
fn json_run_reports_errors_with_spans_inside_function_bodies() {
    let output = invoke(&[
        "run",
        "tests/fixtures/functions_runtime_error.abs",
        "--format",
        "json",
    ]);
    assert_eq!(output.stdout.as_slice(), b"antes\ndentro\n");
    let diagnostics = parse_runtime_diagnostics(&output, 3);
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0]["code"], "ABS-RUN-002");
    assert_eq!(diagnostics[0]["line"], 3);
    assert_eq!(diagnostics[0]["column"], 12);
}

#[test]
fn reports_console_requirements_without_executing_output() {
    let report = parse_report(&invoke(&["check", FIRST_PROGRAM, "--format", "json"]), 0);
    let requirements = report["requirements"].as_array().unwrap();
    assert_eq!(requirements.len(), 1);
    assert_eq!(requirements[0]["kind"], "console.write");
    assert_eq!(requirements[0]["target"], "stdout");
    assert_eq!(requirements[0]["target_kind"], "known");
    assert_eq!(requirements[0]["condition"], "always");
    assert_eq!(requirements[0]["origin"]["line"], 1);
    assert_eq!(requirements[0]["origin"]["column"], 1);
}

#[test]
fn reports_conditional_transitive_requirements_without_prompt_or_stdin() {
    let output = invoke(&[
        "check",
        "tests/fixtures/effects_conditional.abs",
        "--format",
        "json",
    ]);
    let report = parse_report(&output, 0);
    assert!(report["ok"].as_bool().unwrap());
    let requirements = report["requirements"].as_array().unwrap();
    assert_eq!(requirements.len(), 2);
    assert_eq!(requirements[0]["kind"], "console.read");
    assert_eq!(requirements[0]["target"], "stdin");
    assert_eq!(requirements[0]["origin"]["line"], 2);
    assert_eq!(requirements[1]["kind"], "console.write");
    assert_eq!(requirements[1]["target"], "stdout");
    assert!(
        requirements
            .iter()
            .all(|requirement| requirement["condition"] == "may")
    );
    assert!(!String::from_utf8_lossy(&output.stdout).contains("Prompt nao executado"));
}

#[test]
fn reports_unconditional_ask_requirements_without_reading_stdin() {
    let output = invoke(&["check", "tests/fixtures/ask_int.abs", "--format", "json"]);
    let report = parse_report(&output, 0);
    let requirements = report["requirements"].as_array().unwrap();
    assert_eq!(requirements.len(), 2);
    assert_eq!(requirements[0]["kind"], "console.read");
    assert_eq!(requirements[0]["origin"]["line"], 2);
    assert_eq!(requirements[1]["kind"], "console.write");
    assert!(
        requirements
            .iter()
            .all(|requirement| requirement["condition"] == "always")
    );
}

#[test]
fn reports_zero_requirements_for_pure_programs() {
    let report = parse_report(
        &invoke(&[
            "check",
            "tests/fixtures/effects_pure.abs",
            "--format",
            "json",
        ]),
        0,
    );
    assert_eq!(report["requirements"], serde_json::json!([]));
}
