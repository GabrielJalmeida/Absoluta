//! This target imports the actual nondefault library, not the test-only
//! path module. No ambient access except creating our own temporary fixture.
#![cfg(all(feature = "experimental-files", any(windows, unix)))]
#![forbid(unsafe_code)]

use absoluta_cli::file_adapter::{AdapterError, ControlledProject, ExecutionConfig};
use absoluta_core::file_reconcile::{EvidenceComparison, HistoryStatus};
use absoluta_core::file_run::RunId;
use absoluta_core::file_scope::{FileGrants, FileOperation, RelativePath};
use absoluta_core::{CapabilitySet, DiagnosticCode, RuntimeHost, RuntimeLimits};
use cap_std::{ambient_authority, fs::Dir};
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

struct Fixture(PathBuf);

impl Fixture {
    fn new(source: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let base =
            std::env::temp_dir().join(format!("absoluta-adapter-api-{}-{n}", std::process::id()));
        fs::create_dir(&base).unwrap();
        let fixture = Self(base);
        fs::create_dir_all(fixture.0.join("project/entrada")).unwrap();
        fs::create_dir_all(fixture.0.join("project/saida")).unwrap();
        fs::write(fixture.0.join("project/main.abs"), source).unwrap();
        fs::write(fixture.0.join("project/entrada/data.txt"), "synthetic").unwrap();
        fixture
    }

    fn invoke(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_absoluta"))
            .current_dir(&self.0)
            .args(args)
            .output()
            .unwrap()
    }

    fn anchor(&self) -> Dir {
        Dir::open_ambient_dir(&self.0, ambient_authority()).unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[derive(Default)]
struct Console(String);

impl RuntimeHost for Console {
    fn emit_output(&mut self, text: &str) -> Result<(), String> {
        self.0.push_str(text);
        Ok(())
    }
}

fn grant(grants: &mut FileGrants, op: FileOperation, path: &str) {
    grants
        .grant_directory(op, RelativePath::parse(path).unwrap())
        .unwrap();
}

#[test]
fn feature_library_executes_only_explicitly_authorized_fixture_and_reviews() {
    let fixture = Fixture::new(
        "read dados from: \"entrada/data.txt\"\nsave dados to: \"saida/out.txt\"\nshow dados",
    );
    let anchor = fixture.anchor();
    assert!(ControlledProject::open_at(&anchor, "project/main.abs").is_err());
    ControlledProject::initialize_at(&anchor, "project/main.abs").unwrap();
    let project = ControlledProject::open_at(&anchor, "project/main.abs").unwrap();
    let mut grants = FileGrants::default();
    grant(&mut grants, FileOperation::Read, "entrada");
    grant(&mut grants, FileOperation::WriteNew, "saida");
    let mut console = Console::default();
    let report = project
        .run(
            ExecutionConfig {
                grants: &grants,
                ceiling: None,
                capabilities: CapabilitySet::console(),
                limits: RuntimeLimits::default(),
            },
            &mut console,
        )
        .unwrap();
    assert!(report.result.is_ok());
    assert_eq!(console.0, "synthetic\n");
    assert_eq!(
        fs::read(fixture.0.join("project/saida/out.txt"))
            .unwrap()
            .as_slice(),
        b"synthetic"
    );
    let (runs, status) = project.review().unwrap();
    assert_eq!(status, HistoryStatus::Available);
    assert_eq!(runs.len(), 1);
    assert!(runs[0].has_evidence(2));
    let id = RunId::new(1).unwrap();
    assert_eq!(
        project.review_candidate(id, 2, "saida/out.txt", &grants, None),
        Err(AdapterError::Denied)
    );
    grant(&mut grants, FileOperation::Read, "saida");
    assert_eq!(
        project.review_candidate(id, 2, "saida/out.txt", &grants, None),
        Ok(EvidenceComparison::MetadataMatch)
    );
}

#[test]
fn feature_library_policy_ceiling_cannot_expand_authority() {
    let fixture = Fixture::new("show 1\nsave \"synthetic\" to: \"saida/out.txt\"");
    let anchor = fixture.anchor();
    ControlledProject::initialize_at(&anchor, "project/main.abs").unwrap();
    let project = ControlledProject::open_at(&anchor, "project/main.abs").unwrap();
    let mut grants = FileGrants::default();
    grant(&mut grants, FileOperation::WriteNew, "saida");
    let ceiling = FileGrants::default();
    let mut console = Console::default();
    let report = project
        .run(
            ExecutionConfig {
                grants: &grants,
                ceiling: Some(&ceiling),
                capabilities: CapabilitySet::console(),
                limits: RuntimeLimits::default(),
            },
            &mut console,
        )
        .unwrap();
    assert_eq!(
        report.result.unwrap_err().code,
        DiagnosticCode::CapabilityDenied
    );
    assert!(report.records.is_empty());
    assert!(console.0.is_empty());
    assert!(!fixture.0.join("project/saida/out.txt").exists());
}

#[test]
fn even_feature_enabled_binary_requires_explicit_setup_and_flags() {
    let fixture = Fixture::new("save \"synthetic\" to: \"saida/out.txt\"");
    for args in [
        vec!["project/main.abs", "-w", "saida"],
        vec!["project/main.abs", "--write", "saida"],
        vec!["project/main.abs", "-r", "entrada"],
        vec!["project/main.abs", "--read", "entrada"],
        vec!["project/main.abs"],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_absoluta"))
            .current_dir(&fixture.0)
            .args(args)
            .output()
            .unwrap();
        assert!(!out.status.success());
        assert!(out.stdout.is_empty());
        assert!(!fixture.0.join("run-journal").exists());
        assert!(!fixture.0.join("project/saida/out.txt").exists());
    }
}

const SOURCE: &str = "project/main.abs";

fn assert_cli_ok(output: &Output) -> String {
    assert_eq!(output.status.code(), Some(0), "{:?}", output.stderr);
    assert!(output.stderr.is_empty());
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn assert_cli_error(output: &Output, exit: i32, code: &str) {
    assert_eq!(output.status.code(), Some(exit), "{:?}", output.stderr);
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains(code));
}

#[test]
fn feature_cli_prepares_only_explicit_journal_and_reports_empty_history() {
    let fixture =
        Fixture::new("show \"private-payload\"\nsave \"private-payload\" to: \"saida/out.txt\"");
    let store = fixture.0.join("run-journal");
    assert_cli_error(
        &fixture.invoke(&["files", "status", SOURCE]),
        3,
        "ABS-RUN-008",
    );
    assert!(!store.exists());

    let help = assert_cli_ok(&fixture.invoke(&["--help"]));
    assert!(help.contains("files init FILE.abs"));
    assert!(help.contains("files status FILE.abs"));
    let initialized = assert_cli_ok(&fixture.invoke(&["files", "init", SOURCE]));
    assert!(initialized.contains("journal initialized"));
    assert!(!initialized.contains("private-payload"));
    let marker = fs::read(store.join("binding.bin")).unwrap();
    assert_eq!(fs::read_dir(&store).unwrap().count(), 1);

    let status = assert_cli_ok(&fixture.invoke(&["files", "status", SOURCE]));
    assert!(status.contains("History: available"));
    assert!(status.contains("Runs: 0/16"));
    assert!(!status.contains("private-payload"));

    assert_cli_error(
        &fixture.invoke(&["files", "init", SOURCE]),
        3,
        "ABS-RUN-008",
    );
    assert_eq!(fs::read(store.join("binding.bin")).unwrap(), marker);

    // Preparation alone grants nothing. Read grants do not imply writes.
    for flags in [&[SOURCE][..], &[SOURCE, "-r", "entrada"][..]] {
        let denied = fixture.invoke(flags);
        assert!(!denied.status.success());
        assert!(denied.stdout.is_empty());
    }
    assert_eq!(fs::read_dir(&store).unwrap().count(), 1);
    assert!(!fixture.0.join("project/saida/out.txt").exists());
}

#[test]
fn feature_cli_rejects_unsafe_selections_and_extra_arguments_without_setup() {
    let fixture = Fixture::new("show 1");
    fs::write(fixture.0.join("root.abs"), "show 1").unwrap();
    for args in [
        vec!["files"],
        vec!["files", "run", SOURCE],
        vec!["files", "init"],
        vec!["files", "init", SOURCE, "--policy", "anything.toml"],
        vec!["files", "status", SOURCE, "--format", "json"],
        vec!["files", "init", "root.abs"],
        vec!["files", "init", "../project/main.abs"],
        vec!["files", "init", "project/../root.abs"],
        vec!["files", "init", "C:\\project\\main.abs"],
        vec!["files", "init", "/project/main.abs"],
        vec!["files", "init", "project/main.txt"],
        vec!["files", "init", "project//main.abs"],
        vec!["files", "init", "run-journal/main.abs"],
    ] {
        assert_cli_error(&fixture.invoke(&args), 1, "ABS-CLI-001");
        assert!(!fixture.0.join("run-journal").exists());
    }
    assert_cli_error(
        &fixture.invoke(&["files", "init", "project/missing.abs"]),
        3,
        "ABS-RUN-008",
    );
    assert!(!fixture.0.join("run-journal").exists());
}

#[test]
fn feature_cli_rejects_existing_store_and_invalid_binding_without_repair() {
    let fixture = Fixture::new("show \"private-payload\"");
    let store = fixture.0.join("run-journal");
    fs::create_dir(&store).unwrap();
    assert_cli_error(
        &fixture.invoke(&["files", "init", SOURCE]),
        3,
        "ABS-RUN-008",
    );
    assert_cli_error(
        &fixture.invoke(&["files", "status", SOURCE]),
        6,
        "ABS-RUN-009",
    );
    assert_eq!(fs::read_dir(&store).unwrap().count(), 0);

    let marker = store.join("binding.bin");
    fs::write(&marker, "private-marker").unwrap();
    let out = fixture.invoke(&["files", "status", SOURCE]);
    assert_cli_error(&out, 6, "ABS-RUN-009");
    assert!(!String::from_utf8_lossy(&out.stderr).contains("private-marker"));
    assert_eq!(fs::read(&marker).unwrap().as_slice(), b"private-marker");
    assert_cli_error(
        &fixture.invoke(&["files", "init", SOURCE]),
        3,
        "ABS-RUN-008",
    );
    assert_eq!(fs::read(&marker).unwrap().as_slice(), b"private-marker");
}

#[test]
fn feature_cli_status_requires_the_bound_source_parent() {
    let fixture = Fixture::new("show 1");
    assert_cli_ok(&fixture.invoke(&["files", "init", SOURCE]));
    let store = fixture.0.join("run-journal");
    let marker = fs::read(store.join("binding.bin")).unwrap();
    fs::create_dir(fixture.0.join("other")).unwrap();
    fs::write(fixture.0.join("other/main.abs"), "show 1").unwrap();
    assert_cli_error(
        &fixture.invoke(&["files", "status", "other/main.abs"]),
        6,
        "ABS-RUN-009",
    );
    assert_eq!(fs::read(store.join("binding.bin")).unwrap(), marker);
    assert_eq!(fs::read_dir(&store).unwrap().count(), 1);

    // The binding covers the directory, not a permanent particular
    // filename or source-code hash. Another file in the same root works.
    fs::write(fixture.0.join("project/another.abs"), "show 2").unwrap();
    assert_cli_ok(&fixture.invoke(&["files", "status", "project/another.abs"]));
}

#[test]
fn feature_cli_status_observes_real_api_history_without_repeating_effects() {
    let fixture = Fixture::new("save \"private-payload\" to: \"saida/out.txt\"");
    assert_cli_ok(&fixture.invoke(&["files", "init", SOURCE]));
    let anchor = fixture.anchor();
    let project = ControlledProject::open_at(&anchor, SOURCE).unwrap();
    let mut grants = FileGrants::default();
    grant(&mut grants, FileOperation::WriteNew, "saida");
    let report = project
        .run(
            ExecutionConfig {
                grants: &grants,
                ceiling: None,
                capabilities: CapabilitySet::console(),
                limits: RuntimeLimits::default(),
            },
            &mut Console::default(),
        )
        .unwrap();
    assert!(report.result.is_ok());
    drop(project);
    drop(anchor);

    let path = fixture.0.join("run-journal/run-00000001.bin");
    let original = fs::read(&path).unwrap();
    let status = assert_cli_ok(&fixture.invoke(&["files", "status", SOURCE]));
    assert!(status.contains("History: available"));
    assert!(status.contains("Runs: 1/16"));
    assert!(status.contains("Run #1: sealed-completed"));
    assert!(status.contains("fs.write.new: confirmed (metadata evidence)"));
    assert!(!status.contains("private-payload"));
    assert!(!status.contains("saida/out.txt"));
    assert_eq!(fs::read(&path).unwrap(), original);

    // Deliberately synthesize an interruption by removing only the seal.
    let cut = original.len() - absoluta_core::file_journal::EVENT_BYTES;
    fs::write(&path, &original[..cut]).unwrap();
    let blocked = assert_cli_ok(&fixture.invoke(&["files", "status", SOURCE]));
    assert!(blocked.contains("History: needs-review"));
    assert!(blocked.contains("Run #1: interrupted"));
    assert_eq!(fs::read(&path).unwrap().as_slice(), &original[..cut]);
    assert_eq!(
        fs::read(fixture.0.join("project/saida/out.txt"))
            .unwrap()
            .as_slice(),
        b"private-payload"
    );
    assert!(!fixture.0.join("run-journal/run-00000002.bin").exists());
    let denied = fixture.invoke(&[SOURCE, "-w", "saida"]);
    assert_cli_error(&denied, 6, "ABS-RUN-009");
    assert_eq!(fs::read(&path).unwrap().as_slice(), &original[..cut]);
    assert!(!fixture.0.join("run-journal/run-00000002.bin").exists());
}

#[test]
fn feature_cli_status_never_rotates_full_or_corrupt_history() {
    use absoluta_core::file_reconcile::MAX_RETAINED_RUNS;

    let fixture = Fixture::new("show 7");
    assert_cli_ok(&fixture.invoke(&["files", "init", SOURCE]));
    let anchor = fixture.anchor();
    let project = ControlledProject::open_at(&anchor, SOURCE).unwrap();
    for _ in 0..MAX_RETAINED_RUNS {
        let report = project
            .run(
                ExecutionConfig {
                    grants: &FileGrants::default(),
                    ceiling: None,
                    capabilities: CapabilitySet::console(),
                    limits: RuntimeLimits::default(),
                },
                &mut Console::default(),
            )
            .unwrap();
        assert!(report.result.is_ok());
    }
    drop(project);
    drop(anchor);

    let store = fixture.0.join("run-journal");
    let first = store.join("run-00000001.bin");
    let original = fs::read(&first).unwrap();
    let status = assert_cli_ok(&fixture.invoke(&["files", "status", SOURCE]));
    assert!(status.contains("History: full"));
    assert!(status.contains("Runs: 16/16"));
    assert_eq!(fs::read_dir(&store).unwrap().count(), MAX_RETAINED_RUNS + 1);
    assert_eq!(fs::read(&first).unwrap(), original);
    assert_cli_error(
        &fixture.invoke(&[SOURCE, "-r", "entrada"]),
        3,
        "ABS-RUN-003",
    );
    assert_eq!(fs::read_dir(&store).unwrap().count(), MAX_RETAINED_RUNS + 1);

    fs::write(&first, b"corrupt-private-journal").unwrap();
    let corrupt = fixture.invoke(&["files", "status", SOURCE]);
    assert_cli_error(&corrupt, 6, "ABS-RUN-009");
    assert!(!String::from_utf8_lossy(&corrupt.stderr).contains("corrupt-private-journal"));
    assert_eq!(fs::read_dir(&store).unwrap().count(), MAX_RETAINED_RUNS + 1);
    assert_eq!(
        fs::read(&first).unwrap().as_slice(),
        b"corrupt-private-journal"
    );
}

#[test]
fn feature_cli_setup_refuses_aliased_or_oversized_source_before_creating_store() {
    let fixture = Fixture::new("show 1");
    fs::hard_link(fixture.0.join(SOURCE), fixture.0.join("project/alias.abs")).unwrap();
    assert_cli_error(
        &fixture.invoke(&["files", "init", "project/alias.abs"]),
        4,
        "ABS-CAP-001",
    );
    assert!(!fixture.0.join("run-journal").exists());
    fs::write(
        fixture.0.join("project/large.abs"),
        vec![b'a'; absoluta_core::MAX_SOURCE_BYTES + 1],
    )
    .unwrap();
    assert_cli_error(
        &fixture.invoke(&["files", "init", "project/large.abs"]),
        3,
        "ABS-RUN-003",
    );
    assert!(!fixture.0.join("run-journal").exists());
}

fn prepare(source: &str) -> Fixture {
    let fixture = Fixture::new(source);
    assert_cli_ok(&fixture.invoke(&["files", "init", SOURCE]));
    fixture
}

fn assert_empty_history(fixture: &Fixture) {
    let status = assert_cli_ok(&fixture.invoke(&["files", "status", SOURCE]));
    assert!(status.contains("History: available"));
    assert!(status.contains("Runs: 0/16"));
    assert_eq!(
        fs::read_dir(fixture.0.join("run-journal")).unwrap().count(),
        1
    );
}

#[test]
fn feature_cli_runs_authorized_read_write_with_both_grant_spellings() {
    let program = "entrada = \"entrada/data.txt\"\nread dados from: entrada\nsave dados to: \"saida/out.txt\"\nshow dados";
    for args in [
        vec![SOURCE, "-r", "entrada", "-w", "saida"],
        vec!["run", SOURCE, "--read", "entrada", "--write", "saida"],
    ] {
        let fixture = prepare(program);
        let output = assert_cli_ok(&fixture.invoke(&args));
        assert_eq!(output, "synthetic\n");
        assert_eq!(
            fs::read(fixture.0.join("project/saida/out.txt"))
                .unwrap()
                .as_slice(),
            b"synthetic"
        );
        let status = assert_cli_ok(&fixture.invoke(&["files", "status", SOURCE]));
        assert!(status.contains("Run #1: sealed-completed"));
        assert!(status.contains("fs.read: confirmed"));
        assert!(status.contains("fs.write.new: confirmed (metadata evidence)"));
        assert!(!status.contains("synthetic"));
    }
}

#[test]
fn feature_cli_denies_missing_grants_before_output_input_or_run_reservation() {
    let fixture = prepare(
        "show \"before\"\nask nome\nread dados from: \"entrada/data.txt\"\nsave dados to: \"saida/out.txt\"",
    );
    for args in [
        vec![SOURCE],
        vec![SOURCE, "-r", "entrada"],
        vec![SOURCE, "-w", "saida"],
        vec![SOURCE, "-r", "entrada", "-w", "entrada"],
    ] {
        assert_cli_error(&fixture.invoke(&args), 4, "ABS-CAP-001");
        assert_empty_history(&fixture);
        assert!(!fixture.0.join("project/saida/out.txt").exists());
    }
}

#[test]
fn feature_cli_policy_intersects_narrow_roots_and_cannot_expand_cli_grants() {
    let fixture = prepare(
        "read dados from: \"entrada/sub/data.txt\"\nsave dados to: \"saida/sub/out.txt\"\nshow dados",
    );
    fs::create_dir(fixture.0.join("project/entrada/sub")).unwrap();
    fs::create_dir(fixture.0.join("project/saida/sub")).unwrap();
    fs::write(fixture.0.join("project/entrada/sub/data.txt"), "narrow").unwrap();
    let policy = fixture.0.join("policy.toml");
    fs::write(&policy, "policy_version = 1\n[console]\nwrite = true\n[fs]\nread_roots = [\"entrada/sub\"]\nwrite_roots = [\"saida/sub\"]").unwrap();

    // A policy grant without the corresponding CLI grant is insufficient.
    assert_cli_error(
        &fixture.invoke(&[SOURCE, "-r", "entrada", "-p", "policy.toml"]),
        4,
        "ABS-CAP-001",
    );
    assert_empty_history(&fixture);

    let output = assert_cli_ok(&fixture.invoke(&[
        SOURCE,
        "-r",
        "entrada",
        "-w",
        "saida",
        "-p",
        "policy.toml",
    ]));
    assert_eq!(output, "narrow\n");
    assert_eq!(
        fs::read(fixture.0.join("project/saida/sub/out.txt"))
            .unwrap()
            .as_slice(),
        b"narrow"
    );
}

#[test]
fn feature_cli_explicit_policy_omission_and_console_ceiling_fail_closed() {
    let fixture =
        prepare("show 1\nread dados from: \"entrada/data.txt\"\nsave dados to: \"saida/out.txt\"");
    let policy = fixture.0.join("policy.toml");
    for text in [
        "policy_version = 1\n[console]\nwrite = true",
        "policy_version = 1\n[console]\nwrite = true\n[fs]\nread_roots = [\"entrada\"]",
        "policy_version = 1\n[fs]\nread_roots = [\"entrada\"]\nwrite_roots = [\"saida\"]",
        "policy_version = 1\n[console]\nwrite = true\n[fs]\nread_roots = [\"entrada/sub\"]\nwrite_roots = [\"saida\"]",
    ] {
        fs::write(&policy, text).unwrap();
        assert_cli_error(
            &fixture.invoke(&[SOURCE, "-r", "entrada", "-w", "saida", "-p", "policy.toml"]),
            4,
            "ABS-CAP-001",
        );
        assert_empty_history(&fixture);
        assert!(!fixture.0.join("project/saida/out.txt").exists());
    }
    // Neither policy alone nor its conventional presence activates files.
    fs::write(&policy, "policy_version = 1\n[console]\nwrite = true\n[fs]\nread_roots = [\"entrada\"]\nwrite_roots = [\"saida\"]").unwrap();
    assert_cli_error(
        &fixture.invoke(&[SOURCE, "-p", "policy.toml"]),
        4,
        "ABS-CAP-004",
    );
    assert_cli_error(&fixture.invoke(&[SOURCE]), 4, "ABS-CAP-001");
    assert_cli_error(
        &fixture.invoke(&["check", SOURCE, "-p", "policy.toml"]),
        4,
        "ABS-CAP-004",
    );
    assert_empty_history(&fixture);
}

#[test]
fn feature_cli_rejects_malformed_file_policy_without_echo_or_reservation() {
    let fixture = prepare("save \"private\" to: \"saida/out.txt\"");
    let policy = fixture.0.join("policy.toml");
    for contents in [
        "policy_version = 1\n[fs]\nwrite_roots = \"PRIVATE-SENTINEL\"",
        "policy_version = 1\n[fs]\nwrite_roots = [true]",
        "policy_version = 1\n[fs]\nwrite_roots = [\"../PRIVATE-SENTINEL\"]",
        "policy_version = 1\n[fs]\nwrite_roots = [\"saida\"]\nallow_overwrite = true",
        "policy_version = 1\n[fs]\nwrite_roots = [\"saida\"]\nwrite_roots = []",
        "policy_version = 1\n[fs]\nwrite_roots = [\"saida/.Absoluta-Poc-Stage-hidden\"]",
    ] {
        fs::write(&policy, contents).unwrap();
        let output = fixture.invoke(&[
            SOURCE,
            "-w",
            "saida",
            "-p",
            "policy.toml",
            "--format",
            "json",
        ]);
        assert_cli_error(&output, 4, "ABS-CAP-004");
        let report: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
        assert_eq!(report["code"], "ABS-CAP-004");
        assert!(!String::from_utf8_lossy(&output.stderr).contains("PRIVATE-SENTINEL"));
        assert_empty_history(&fixture);
    }
}

#[test]
fn feature_cli_rejects_dynamic_and_reserved_targets_before_any_effect() {
    for program in [
        "show 1\nask caminho\nread dados from: caminho",
        "show 1\nread caminho from: \"entrada/data.txt\"\nread dados from: caminho",
        "show 1\nif false:\n    read dados from: \"entrada/.ABSOLUTA-POC-STAGE-hidden\"",
        "show 1\nsave \"x\" to: \"saida/.absoluta-poc-stage-x\"",
        "show 1\nif false:\n    read dados from: \"entrada/../secret.txt\"",
    ] {
        let fixture = prepare(program);
        fs::write(
            fixture.0.join("project/entrada/.ABSOLUTA-POC-STAGE-hidden"),
            "private",
        )
        .unwrap();
        assert_cli_error(
            &fixture.invoke(&[SOURCE, "-r", "entrada", "-w", "saida"]),
            4,
            "ABS-CAP-001",
        );
        assert_empty_history(&fixture);
        assert_eq!(
            fs::read_dir(fixture.0.join("project/saida"))
                .unwrap()
                .count(),
            0
        );
    }
}

#[test]
fn feature_cli_refuses_invalid_grants_and_simulation_check_combinations() {
    let fixture = prepare("show 1");
    for args in [
        vec![SOURCE, "-r"],
        vec![SOURCE, "-w", "-p", "policy.toml"],
        vec![SOURCE, "-r", "."],
        vec![SOURCE, "-w", "saida/../other"],
        vec![SOURCE, "-r", "C:\\entrada"],
        vec![SOURCE, "-r", "entrada/.absoluta-poc-stage-x"],
        vec!["check", SOURCE, "-r", "entrada"],
        vec!["simulate", SOURCE, "-w", "saida"],
        vec![SOURCE, "--dry-run", "-r", "entrada"],
        vec![SOURCE, "-r", "entrada", "--dry-run"],
        vec![SOURCE, "-r", "entrada", "--with", "sim.toml"],
    ] {
        assert_cli_error(&fixture.invoke(&args), 1, "ABS-CLI-001");
        assert_empty_history(&fixture);
    }
}

#[test]
fn feature_cli_reports_known_conflict_without_overwriting_or_auto_replay() {
    let fixture = prepare("save \"new\" to: \"saida/out.txt\"\nshow 7");
    let target = fixture.0.join("project/saida/out.txt");
    fs::write(&target, "original").unwrap();
    assert_cli_error(&fixture.invoke(&[SOURCE, "-w", "saida"]), 3, "ABS-RUN-008");
    assert_eq!(fs::read(&target).unwrap().as_slice(), b"original");
    let status = assert_cli_ok(&fixture.invoke(&["files", "status", SOURCE]));
    assert!(status.contains("Run #1: sealed-stopped"));
    assert!(status.contains("fs.write.new: failed-known"));
    assert!(!fixture.0.join("run-journal/run-00000002.bin").exists());
    assert_eq!(
        fs::read_dir(fixture.0.join("project/saida"))
            .unwrap()
            .count(),
        1
    );
}

#[test]
fn feature_cli_limits_and_json_positions_use_the_bound_source_snapshot() {
    let fixture = prepare("show 1\nsave \"new\" to: \"saida/out.txt\"");
    let denied = fixture.invoke(&[SOURCE, "-r", "entrada", "--format", "json"]);
    assert_cli_error(&denied, 4, "ABS-CAP-001");
    let report: serde_json::Value = serde_json::from_slice(&denied.stderr).unwrap();
    assert_eq!(report["file"], SOURCE);
    assert_eq!(report["line"], 2);
    assert!(report["span"]["start_byte"].is_number());
    assert_empty_history(&fixture);

    fs::write(fixture.0.join("policy.toml"), "policy_version = 1\n[console]\nwrite = true\n[fs]\nwrite_roots = [\"saida\"]\n[limits]\nmax_steps = 0").unwrap();
    assert_cli_error(
        &fixture.invoke(&[SOURCE, "-w", "saida", "-p", "policy.toml"]),
        3,
        "ABS-RUN-003",
    );
    let status = assert_cli_ok(&fixture.invoke(&["files", "status", SOURCE]));
    assert!(status.contains("Run #1: sealed-stopped"));
    assert!(!fixture.0.join("project/saida/out.txt").exists());
}

#[test]
fn feature_cli_runtime_rejects_hardlinked_input_without_payload() {
    let fixture = prepare("read dados from: \"entrada/alias.txt\"\nshow dados");
    let outside = fixture.0.join("private.txt");
    fs::write(&outside, "private-payload").unwrap();
    fs::hard_link(&outside, fixture.0.join("project/entrada/alias.txt")).unwrap();
    let output = fixture.invoke(&[SOURCE, "-r", "entrada"]);
    assert_cli_error(&output, 3, "ABS-RUN-008");
    assert!(!String::from_utf8_lossy(&output.stderr).contains("private-payload"));
    assert_eq!(fs::read(&outside).unwrap().as_slice(), b"private-payload");
    let status = assert_cli_ok(&fixture.invoke(&["files", "status", SOURCE]));
    assert!(status.contains("Run #1: sealed-stopped"));
    assert!(status.contains("fs.read: failed-known"));
}

// E05.8: real, nondefault CLI and trusted API, synthetic local fixtures.
const ARCHIVE_ONE: &str = "run-journal/archive-00000001.bin";

fn fill_archive_batch(fixture: &Fixture) {
    for _ in 0..absoluta_core::file_reconcile::MAX_RETAINED_RUNS {
        assert_cli_ok(&fixture.invoke(&[SOURCE, "-r", "entrada"]));
    }
}

fn backed_up_fixture() -> Fixture {
    let fixture = prepare("read dados from: \"entrada/data.txt\"");
    fill_archive_batch(&fixture);
    assert_cli_ok(&fixture.invoke(&["files", "archive", SOURCE]));
    fixture
}

#[test]
fn feature_cli_archives_full_batches_without_removing_records_or_reusing_ids() {
    let fixture = prepare("read dados from: \"entrada/data.txt\"");
    let store = fixture.0.join("run-journal");
    fill_archive_batch(&fixture);
    let originals: Vec<_> = (1..=16)
        .map(|id| fs::read(store.join(format!("run-{id:08}.bin"))).unwrap())
        .collect();
    assert_cli_error(
        &fixture.invoke(&[SOURCE, "-r", "entrada"]),
        3,
        "ABS-RUN-003",
    );
    let result = assert_cli_ok(&fixture.invoke(&["files", "archive", SOURCE]));
    assert!(result.contains("batch #1 archived"));
    assert!(result.contains("Original records preserved"));
    let snapshot = fs::read(fixture.0.join(ARCHIVE_ONE)).unwrap();
    assert!(
        !snapshot
            .windows(b"synthetic".len())
            .any(|bytes| bytes == b"synthetic")
    );
    for (index, bytes) in originals.iter().enumerate() {
        assert_eq!(
            &fs::read(store.join(format!("run-{:08}.bin", index + 1))).unwrap(),
            bytes
        );
    }
    let status = assert_cli_ok(&fixture.invoke(&["files", "status", SOURCE]));
    assert!(status.contains("Runs: 0/16"));
    assert!(status.contains("Archived batches: 1/16"));
    assert!(status.contains("Run #1: sealed-completed (archived)"));
    assert_cli_error(&fixture.invoke(&[SOURCE]), 4, "ABS-CAP-001");
    assert_cli_error(
        &fixture.invoke(&["files", "archive", SOURCE]),
        1,
        "ABS-CLI-001",
    );
    fill_archive_batch(&fixture);
    assert_cli_ok(&fixture.invoke(&["files", "archive", SOURCE]));
    assert_eq!(fs::read(fixture.0.join(ARCHIVE_ONE)).unwrap(), snapshot);
    assert_cli_ok(&fixture.invoke(&[SOURCE, "-r", "entrada"]));
    let status = assert_cli_ok(&fixture.invoke(&["files", "status", SOURCE]));
    assert!(status.contains("Runs: 1/16"));
    assert!(status.contains("Archived runs: 32"));
    assert!(status.contains("Run #33: sealed-completed"));
}

#[test]
fn feature_cli_archive_requires_explicit_setup_and_full_batch() {
    let fixture = Fixture::new("show 7");
    assert_cli_error(
        &fixture.invoke(&["files", "archive", SOURCE]),
        3,
        "ABS-RUN-008",
    );
    assert!(!fixture.0.join("run-journal").exists());
    assert_cli_error(
        &fixture.invoke(&["files", "archive", SOURCE, "extra"]),
        1,
        "ABS-CLI-001",
    );
    assert_cli_ok(&fixture.invoke(&["files", "init", SOURCE]));
    assert_cli_error(
        &fixture.invoke(&["files", "archive", SOURCE]),
        1,
        "ABS-CLI-001",
    );
    assert_cli_ok(&fixture.invoke(&[SOURCE, "-r", "entrada"]));
    assert_cli_error(
        &fixture.invoke(&["files", "archive", SOURCE]),
        1,
        "ABS-CLI-001",
    );
    assert!(!fixture.0.join(ARCHIVE_ONE).exists());
    let help = assert_cli_ok(&fixture.invoke(&["--help"]));
    assert!(help.contains("files archive FILE.abs"));
}

#[test]
fn feature_cli_archive_does_not_release_interrupted_full_batch() {
    let fixture = prepare("read dados from: \"entrada/data.txt\"");
    fill_archive_batch(&fixture);
    let last = fixture.0.join("run-journal/run-00000016.bin");
    let mut interrupted = fs::read(&last).unwrap();
    interrupted.truncate(interrupted.len() - absoluta_core::file_journal::EVENT_BYTES);
    fs::write(&last, &interrupted).unwrap();
    assert_cli_error(
        &fixture.invoke(&["files", "archive", SOURCE]),
        6,
        "ABS-RUN-009",
    );
    assert_cli_error(
        &fixture.invoke(&[SOURCE, "-r", "entrada"]),
        6,
        "ABS-RUN-009",
    );
    assert!(
        assert_cli_ok(&fixture.invoke(&["files", "status", SOURCE]))
            .contains("History: needs-review")
    );
    assert!(!fixture.0.join(ARCHIVE_ONE).exists());
    assert_eq!(fs::read(&last).unwrap(), interrupted);
}

#[test]
fn feature_cli_invalid_archive_fails_closed_without_repair() {
    let fixture = backed_up_fixture();
    let path = fixture.0.join(ARCHIVE_ONE);
    let original = fs::read(&path).unwrap();
    let cut = &original[..original.len() - 1];
    fs::write(&path, cut).unwrap();
    for args in [
        vec!["files", "status", SOURCE],
        vec!["files", "archive", SOURCE],
        vec![SOURCE, "-r", "entrada"],
    ] {
        assert_cli_error(&fixture.invoke(&args), 6, "ABS-RUN-009");
        assert_eq!(fs::read(&path).unwrap().as_slice(), cut);
    }
    // Test-only controlled restoration to exercise an aliased snapshot.
    fs::write(&path, &original).unwrap();
    fs::hard_link(&path, fixture.0.join("archive-alias.bin")).unwrap();
    assert_cli_error(
        &fixture.invoke(&["files", "status", SOURCE]),
        6,
        "ABS-RUN-009",
    );
    assert_cli_error(
        &fixture.invoke(&[SOURCE, "-r", "entrada"]),
        6,
        "ABS-RUN-009",
    );
    assert_eq!(fs::read(&path).unwrap(), original);
}

#[test]
fn feature_cli_archive_rejects_missing_marker_or_original_after_new_run() {
    let fixture = backed_up_fixture();
    assert_cli_ok(&fixture.invoke(&[SOURCE, "-r", "entrada"]));
    let path = fixture.0.join(ARCHIVE_ONE);
    let archive = fs::read(&path).unwrap();
    fs::remove_file(&path).unwrap();
    assert_cli_error(
        &fixture.invoke(&["files", "status", SOURCE]),
        6,
        "ABS-RUN-009",
    );
    assert_cli_error(
        &fixture.invoke(&[SOURCE, "-r", "entrada"]),
        6,
        "ABS-RUN-009",
    );
    // Test-only reconstruction of baseline, not a recovery operation.
    fs::write(&path, &archive).unwrap();
    let original = fixture.0.join("run-journal/run-00000001.bin");
    fs::remove_file(original).unwrap();
    assert_cli_error(
        &fixture.invoke(&["files", "status", SOURCE]),
        6,
        "ABS-RUN-009",
    );
    assert_cli_error(
        &fixture.invoke(&["files", "archive", SOURCE]),
        6,
        "ABS-RUN-009",
    );
    assert_eq!(fs::read(path).unwrap(), archive);
}

#[test]
fn feature_cli_archive_retains_known_stopped_runs_and_original_file() {
    let fixture = prepare("save \"synthetic\" to: \"saida/out.txt\"");
    assert_cli_ok(&fixture.invoke(&[SOURCE, "-w", "saida"]));
    for _ in 1..16 {
        assert_cli_error(&fixture.invoke(&[SOURCE, "-w", "saida"]), 3, "ABS-RUN-008");
    }
    assert_cli_ok(&fixture.invoke(&["files", "archive", SOURCE]));
    let status = assert_cli_ok(&fixture.invoke(&["files", "status", SOURCE]));
    assert!(status.contains("Run #16: sealed-stopped (archived)"));
    assert_eq!(
        fs::read(fixture.0.join("project/saida/out.txt"))
            .unwrap()
            .as_slice(),
        b"synthetic"
    );
    let project = ControlledProject::open_at(&fixture.anchor(), SOURCE).unwrap();
    let mut grants = FileGrants::default();
    grant(&mut grants, FileOperation::Read, "saida");
    assert_eq!(
        project.review_candidate(RunId::new(1).unwrap(), 1, "saida/out.txt", &grants, None),
        Ok(EvidenceComparison::MetadataMatch)
    );
}

#[test]
fn feature_cli_archive_rejects_other_store_binding_and_changed_original() {
    let fixture = backed_up_fixture();
    let other = backed_up_fixture();
    let path = fixture.0.join(ARCHIVE_ONE);
    let original = fs::read(&path).unwrap();
    fs::copy(other.0.join(ARCHIVE_ONE), &path).unwrap();
    assert_cli_error(
        &fixture.invoke(&["files", "status", SOURCE]),
        6,
        "ABS-RUN-009",
    );
    assert_cli_error(
        &fixture.invoke(&[SOURCE, "-r", "entrada"]),
        6,
        "ABS-RUN-009",
    );
    // Restore only the fixture snapshot, then change a run to a different
    // structurally valid known stopped record without updating the archive.
    fs::write(&path, &original).unwrap();
    let run_path = fixture.0.join("run-journal/run-00000001.bin");
    let mut run = fs::read(&run_path).unwrap();
    let end = run.len() - 1;
    run[end] = 2;
    fs::write(&run_path, &run).unwrap();
    assert_cli_error(
        &fixture.invoke(&["files", "status", SOURCE]),
        6,
        "ABS-RUN-009",
    );
    assert_cli_error(
        &fixture.invoke(&["files", "archive", SOURCE]),
        6,
        "ABS-RUN-009",
    );
    assert_eq!(fs::read(path).unwrap(), original);
    assert_eq!(fs::read(run_path).unwrap(), run);
}
