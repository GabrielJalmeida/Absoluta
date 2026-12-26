//! Public Core dry-run API; integration tests compile the library without cfg(test).
use absoluta_core::file_budget::{MAX_POC_FILE_BYTES, MAX_POC_TOTAL_READ_BYTES};
use absoluta_core::file_journal::FileOutcome;
use absoluta_core::file_scope::{FileGrants, FileOperation, RelativePath};
use absoluta_core::{
    CapabilitySet, CheckedProgram, DiagnosticCode, DryRunStatus, Effect, FileDryRunConfig,
    FileDryRunReport, FileFixture, FileFixtureEntry, FileId, RuntimeHost, RuntimeLimits,
    SourceFile, check_program, dry_run_program, dry_run_program_with_files, lower_program,
    parse_program, resolve_program, run_program,
};

const fn fixture<'a>(path: &'a str, entry: FileFixtureEntry<'a>) -> FileFixture<'a> {
    FileFixture { path, entry }
}

const SNAPSHOT: &[FileFixture<'static>] = &[
    fixture("entrada", FileFixtureEntry::Directory),
    fixture(
        "entrada/a.txt",
        FileFixtureEntry::File("Olá\r\n".as_bytes()),
    ),
    fixture("saida", FileFixtureEntry::Directory),
    fixture("saida/b.txt", FileFixtureEntry::Absent),
];

fn checked(text: &str) -> CheckedProgram {
    let source = SourceFile::from_bytes(
        FileId::new(1),
        "dry-run.abs".into(),
        text.as_bytes().to_vec(),
    )
    .unwrap();
    check_program(resolve_program(lower_program(parse_program(&source).unwrap())).unwrap()).unwrap()
}

fn grant(grants: &mut FileGrants, operation: FileOperation, root: &str) {
    grants
        .grant_directory(operation, RelativePath::parse(root).unwrap())
        .unwrap();
}

fn grants() -> FileGrants {
    let mut grants = FileGrants::default();
    grant(&mut grants, FileOperation::Read, "entrada");
    grant(&mut grants, FileOperation::Read, "saida");
    grant(&mut grants, FileOperation::WriteNew, "saida");
    grants
}

fn simulate(text: &str, fixtures: &[FileFixture<'_>]) -> FileDryRunReport {
    dry_run_program_with_files(
        &checked(text),
        &[],
        RuntimeLimits::default(),
        CapabilitySet::console(),
        FileDryRunConfig {
            fixtures,
            grants: &grants(),
            ceiling: None,
        },
    )
}

fn assert_failure(report: &FileDryRunReport, status: DryRunStatus, code: DiagnosticCode) {
    assert_eq!(report.dry_run.status, status);
    assert_eq!(report.dry_run.diagnostic.as_ref().unwrap().code, code);
    assert!(report.dry_run.requirements_complete);
}

#[test]
fn public_api_reads_saves_and_reads_virtual_bytes_without_implicit_output() {
    let report = simulate(
        "origem = \"entrada/a.txt\"\nread dados from: origem\nsave dados + \"fim\" to: \"saida/b.txt\"\nread resultado from: \"saida/b.txt\"\nshow resultado",
        SNAPSHOT,
    );
    assert_eq!(report.dry_run.status, DryRunStatus::Complete);
    assert_eq!(report.dry_run.simulated_output, "Olá\r\nfim\n");
    assert_eq!(report.dry_run.simulated_writes, 1);
    assert!(!report.missing_file_fixture);
    assert_eq!(report.file_records.len(), 3);
    assert!(
        report
            .file_records
            .iter()
            .all(|r| r.outcome == Some(FileOutcome::Confirmed))
    );
    assert_eq!(
        report
            .file_records
            .iter()
            .map(|r| r.operation)
            .collect::<Vec<_>>(),
        [
            FileOperation::Read,
            FileOperation::WriteNew,
            FileOperation::Read
        ]
    );
    // Each call uses a fresh snapshot, not the previous virtual writes.
    assert_eq!(
        simulate("read dados from: \"saida/b.txt\"", SNAPSHOT)
            .dry_run
            .status,
        DryRunStatus::Failed
    );
}

#[test]
fn unknown_read_stops_without_fabricating_absence_or_output() {
    let report = simulate(
        "show \"antes\"\nread dados from: \"entrada/missing.txt\"\nshow dados",
        SNAPSHOT,
    );
    assert_failure(
        &report,
        DryRunStatus::Incomplete,
        DiagnosticCode::DryRunIncomplete,
    );
    assert!(report.missing_file_fixture);
    assert!(!report.dry_run.missing_input);
    assert_eq!(report.dry_run.simulated_output, "antes\n");
    assert_eq!(report.file_records.len(), 1);
    assert_eq!(report.file_records[0].outcome, Some(FileOutcome::Unknown));
}

#[test]
fn explicit_absence_and_directories_are_known_read_failures() {
    for path in ["saida/b.txt", "entrada/sub"] {
        let mut fixtures = SNAPSHOT.to_vec();
        fixtures.push(fixture("entrada/sub", FileFixtureEntry::Directory));
        let report = simulate(&format!("read dados from: \"{path}\""), &fixtures);
        assert_failure(
            &report,
            DryRunStatus::Failed,
            DiagnosticCode::FileOperationFailed,
        );
        assert!(!report.missing_file_fixture);
        assert_eq!(
            report.file_records[0].outcome,
            Some(FileOutcome::FailedKnown)
        );
    }
}

#[test]
fn unknown_destination_and_unknown_parent_are_incomplete() {
    for path in ["saida/unknown.txt", "saida/sub/a.txt"] {
        let report = simulate(&format!("save \"ok\" to: \"{path}\"\nshow 1"), SNAPSHOT);
        assert_failure(
            &report,
            DryRunStatus::Incomplete,
            DiagnosticCode::DryRunIncomplete,
        );
        assert!(report.missing_file_fixture);
        assert!(report.dry_run.simulated_output.is_empty());
        assert_eq!(report.file_records[0].outcome, Some(FileOutcome::Unknown));
    }
}

#[test]
fn unavailable_ancestors_are_known_failures() {
    for text in [
        "read dados from: \"saida/b.txt/nested/file.txt\"",
        "read dados from: \"entrada/a.txt/nested/file.txt\"",
        "save \"ok\" to: \"saida/b.txt/nested/file.txt\"",
    ] {
        let report = simulate(text, SNAPSHOT);
        assert_failure(
            &report,
            DryRunStatus::Failed,
            DiagnosticCode::FileOperationFailed,
        );
        assert!(!report.missing_file_fixture);
        assert_eq!(
            report.file_records[0].outcome,
            Some(FileOutcome::FailedKnown)
        );
    }
}

#[test]
fn simulation_never_clobbers_existing_or_newly_created_files() {
    let mut fixtures = SNAPSHOT.to_vec();
    fixtures.push(fixture(
        "saida/existing.txt",
        FileFixtureEntry::File(b"original"),
    ));
    for path in ["saida/existing.txt", "saida/b.txt"] {
        let report = simulate(
            &format!("save \"primeiro\" to: \"{path}\"\nsave \"segundo\" to: \"{path}\"\nshow 1"),
            &fixtures,
        );
        assert_failure(
            &report,
            DryRunStatus::Failed,
            DiagnosticCode::FileOperationFailed,
        );
        assert!(report.dry_run.simulated_output.is_empty());
        assert_eq!(
            report.file_records.last().unwrap().outcome,
            Some(FileOutcome::FailedKnown)
        );
        assert_eq!(
            report.file_records.len(),
            if path == "saida/b.txt" { 2 } else { 1 }
        );
    }
}

#[test]
fn skipped_operations_need_grants_but_not_fixtures() {
    let report = simulate(
        "if false:\n    read dados from: \"entrada/unknown.txt\"\nshow 7",
        &[],
    );
    assert_eq!(report.dry_run.status, DryRunStatus::Complete);
    assert_eq!(report.dry_run.simulated_output, "7\n");
    assert!(report.file_records.is_empty());
    assert!(!report.missing_file_fixture);
    assert!(
        report
            .dry_run
            .requirements
            .iter()
            .any(|r| r.effect == Effect::FileRead)
    );
    let denied = simulate(
        "show 1\nif false:\n    read dados from: \"outside/a.txt\"",
        &[],
    );
    assert_failure(
        &denied,
        DryRunStatus::Failed,
        DiagnosticCode::CapabilityDenied,
    );
    assert!(denied.dry_run.simulated_output.is_empty());
    assert!(denied.file_records.is_empty());
}

#[test]
fn fixture_presence_never_grants_read_or_write_and_ceiling_only_restricts() {
    let program = checked("show 1\nsave \"ok\" to: \"saida/b.txt\"");
    let mut reads_only = FileGrants::default();
    grant(&mut reads_only, FileOperation::Read, "saida");
    let full_grants = grants();
    for (granted, ceiling) in [(&reads_only, None), (&full_grants, Some(&reads_only))] {
        let report = dry_run_program_with_files(
            &program,
            &[],
            RuntimeLimits::default(),
            CapabilitySet::console(),
            FileDryRunConfig {
                fixtures: SNAPSHOT,
                grants: granted,
                ceiling,
            },
        );
        assert_failure(
            &report,
            DryRunStatus::Failed,
            DiagnosticCode::CapabilityDenied,
        );
        assert!(report.dry_run.simulated_output.is_empty());
        assert!(report.file_records.is_empty());
    }
}

#[test]
fn imported_path_is_not_authority_even_if_bytes_name_an_allowed_fixture() {
    let report = dry_run_program_with_files(
        &checked("ask caminho\nread dados from: caminho\nshow dados"),
        &[b"entrada/a.txt".to_vec()],
        RuntimeLimits::default(),
        CapabilitySet::console(),
        FileDryRunConfig {
            fixtures: SNAPSHOT,
            grants: &grants(),
            ceiling: None,
        },
    );
    assert_failure(
        &report,
        DryRunStatus::Failed,
        DiagnosticCode::CapabilityDenied,
    );
    assert_eq!(report.dry_run.fixture_responses, 0);
    assert!(report.file_records.is_empty());
}

#[test]
fn malformed_fixture_names_and_topology_fail_before_execution() {
    for fixtures in [
        vec![fixture("/absolute", FileFixtureEntry::Directory)],
        vec![fixture("entrada/a.txt", FileFixtureEntry::File(b"x"))],
        vec![
            fixture("entrada", FileFixtureEntry::Absent),
            fixture("entrada/a.txt", FileFixtureEntry::File(b"x")),
        ],
        vec![
            fixture("entrada", FileFixtureEntry::Directory),
            fixture("entrada/a.txt", FileFixtureEntry::File(b"x")),
            fixture("entrada\\a.txt", FileFixtureEntry::Absent),
        ],
    ] {
        let report = simulate("show 1", &fixtures);
        assert_failure(
            &report,
            DryRunStatus::Failed,
            DiagnosticCode::InvalidArgument,
        );
        assert!(report.dry_run.simulated_output.is_empty());
        assert!(report.file_records.is_empty());
        assert!(!report.missing_file_fixture);
    }
}

#[test]
fn fixture_count_size_and_aggregate_are_bounded_before_execution() {
    let names: Vec<_> = (0..129).map(|i| format!("dir{i}")).collect();
    let too_many: Vec<_> = names
        .iter()
        .map(|name| fixture(name, FileFixtureEntry::Directory))
        .collect();
    let too_big = vec![0; MAX_POC_FILE_BYTES + 1];
    let big = vec![0; MAX_POC_FILE_BYTES];
    let mut aggregate = vec![fixture("entrada", FileFixtureEntry::Directory)];
    let paths: Vec<_> = (0..=MAX_POC_TOTAL_READ_BYTES / MAX_POC_FILE_BYTES)
        .map(|i| format!("entrada/file{i}"))
        .collect();
    aggregate.extend(
        paths
            .iter()
            .map(|name| fixture(name, FileFixtureEntry::File(&big))),
    );
    for fixtures in [
        too_many,
        vec![fixture("big", FileFixtureEntry::File(&too_big))],
        aggregate,
    ] {
        let report = simulate("show 1", &fixtures);
        assert_failure(&report, DryRunStatus::Failed, DiagnosticCode::RuntimeLimit);
        assert!(report.dry_run.simulated_output.is_empty());
        assert!(report.file_records.is_empty());
    }
}

#[test]
fn invalid_utf8_fails_when_reached_not_at_fixture_construction() {
    let fixtures = [
        fixture("entrada", FileFixtureEntry::Directory),
        fixture("entrada/a.txt", FileFixtureEntry::File(&[0xff])),
    ];
    assert_eq!(
        simulate("show 1", &fixtures).dry_run.status,
        DryRunStatus::Complete
    );
    let report = simulate("read dados from: \"entrada/a.txt\"", &fixtures);
    assert_failure(
        &report,
        DryRunStatus::Failed,
        DiagnosticCode::FileOperationFailed,
    );
    assert!(!report.missing_file_fixture);
    assert_eq!(
        report.file_records[0].outcome,
        Some(FileOutcome::FailedKnown)
    );
}

#[test]
fn normal_run_and_console_dry_run_still_deny_all_file_effects() {
    struct NoEffects;
    impl RuntimeHost for NoEffects {
        fn emit_output(&mut self, _: &str) -> Result<(), String> {
            panic!("ordinary execution emitted output before denial");
        }
    }
    let program = checked("show 1\nread dados from: \"entrada/a.txt\"");
    let result = run_program(&program, &mut NoEffects, RuntimeLimits::default());
    assert_eq!(result.unwrap_err().code, DiagnosticCode::CapabilityDenied);
    let report = dry_run_program(
        &program,
        &[],
        RuntimeLimits::default(),
        CapabilitySet::console(),
    );
    assert_eq!(report.status, DryRunStatus::Failed);
    assert_eq!(
        report.diagnostic.unwrap().code,
        DiagnosticCode::CapabilityDenied
    );
    assert!(report.simulated_output.is_empty());
}

#[test]
fn file_and_console_unknown_states_are_separate() {
    let report = simulate(
        "read dados from: \"entrada/a.txt\"\nask nome\nshow nome",
        SNAPSHOT,
    );
    assert_failure(
        &report,
        DryRunStatus::Incomplete,
        DiagnosticCode::DryRunIncomplete,
    );
    assert!(report.dry_run.missing_input);
    assert!(!report.missing_file_fixture);
    assert_eq!(report.file_records[0].outcome, Some(FileOutcome::Confirmed));
}

#[test]
fn runtime_text_budget_and_console_ceiling_still_apply() {
    let program = checked("read dados from: \"entrada/a.txt\"\nshow dados");
    let fixtures = [
        fixture("entrada", FileFixtureEntry::Directory),
        fixture(
            "entrada/a.txt",
            FileFixtureEntry::File(b"012345678901234567890123456789"),
        ),
    ];
    let report = dry_run_program_with_files(
        &program,
        &[],
        RuntimeLimits {
            max_text_bytes: 20,
            ..RuntimeLimits::default()
        },
        CapabilitySet::console(),
        FileDryRunConfig {
            fixtures: &fixtures,
            grants: &grants(),
            ceiling: None,
        },
    );
    assert_failure(&report, DryRunStatus::Failed, DiagnosticCode::RuntimeLimit);
    assert!(report.dry_run.simulated_output.is_empty());
    assert_eq!(
        report.file_records[0].outcome,
        Some(FileOutcome::FailedKnown)
    );
    let report = dry_run_program_with_files(
        &program,
        &[],
        RuntimeLimits::default(),
        CapabilitySet::none(),
        FileDryRunConfig {
            fixtures: SNAPSHOT,
            grants: &grants(),
            ceiling: None,
        },
    );
    assert_failure(
        &report,
        DryRunStatus::Failed,
        DiagnosticCode::CapabilityDenied,
    );
    assert!(report.file_records.is_empty());
}
