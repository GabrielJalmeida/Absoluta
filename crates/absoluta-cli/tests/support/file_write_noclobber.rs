use super::*;
use absoluta_core::check_program;

fn execute_bound_source(
    project: &BoundProject,
    grants: &FileGrants,
    ceiling: Option<&FileGrants>,
    console: &mut TestConsole,
) -> Result<FilePortReport, WriteFailure> {
    project.run(
        ExecutionConfig {
            grants,
            ceiling,
            capabilities: CapabilitySet::console(),
            limits: RuntimeLimits::default(),
        },
        console,
    )
}

fn session(fixture: &Fixture) -> WriteSession {
    let grants = grant(FileOperation::WriteNew, "entrada");
    WriteSession::pin(fixture, &FileScope::new(&grants, None)).unwrap()
}

fn assert_no_stage(fixture: &Fixture, path: &str) {
    for entry in fs::read_dir(fixture.project().join(path)).unwrap() {
        assert!(
            !entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with(STAGE_PREFIX)
        );
    }
}

#[test]
fn publishes_complete_utf8_and_empty_outputs_without_staging_residue() {
    let f = Fixture::new();
    let mut writer = session(&f);
    let text = "Absoluta — São Paulo\r\n";
    writer.write("entrada/sub/saída.txt", text).unwrap();
    writer.write("entrada/empty.txt", "").unwrap();
    assert_eq!(
        fs::read(f.project().join("entrada/sub/saída.txt"))
            .unwrap()
            .as_slice(),
        text.as_bytes()
    );
    assert_eq!(
        fs::read(f.project().join("entrada/empty.txt"))
            .unwrap()
            .as_slice(),
        b""
    );
    assert_no_stage(&f, "entrada");
    assert_no_stage(&f, "entrada/sub");
}

#[test]
fn read_grants_and_restrictive_ceiling_do_not_authorize_writes() {
    let f = Fixture::new();
    let read = grant(FileOperation::Read, "entrada");
    let write = grant(FileOperation::WriteNew, "entrada");
    let narrow = grant(FileOperation::WriteNew, "entrada/sub");
    let mut read_only = WriteSession::pin(&f, &FileScope::new(&read, None)).unwrap();
    assert_eq!(
        read_only.write("entrada/file.txt", "no"),
        Err(WriteFailure::Denied)
    );
    let mut limited = WriteSession::pin(&f, &FileScope::new(&write, Some(&narrow))).unwrap();
    assert_eq!(
        limited.write("entrada/file.txt", "no"),
        Err(WriteFailure::Denied)
    );
    limited.write("entrada/sub/file.txt", "yes").unwrap();
    assert!(!f.project().join("entrada/file.txt").exists());
}

#[test]
fn denies_invalid_paths_reserved_stage_and_missing_parents() {
    let f = Fixture::new();
    let mut writer = session(&f);
    for path in ["../fora.txt", "entrada/.ABSOLUTA-POC-STAGE-other"] {
        assert_eq!(writer.write(path, "no"), Err(WriteFailure::InvalidPath));
    }
    assert_eq!(
        writer.write("entrada_extra/file.txt", "no"),
        Err(WriteFailure::Denied)
    );
    assert_eq!(
        writer.write("entrada/missing/file.txt", "no"),
        Err(WriteFailure::Unavailable)
    );
    assert!(!f.project().join("entrada/missing").exists());
    assert_no_stage(&f, "entrada");
}

#[test]
fn existing_destination_is_never_overwritten() {
    let f = Fixture::new();
    f.write("entrada/data.txt", "original");
    let mut writer = session(&f);
    assert_eq!(
        writer.write("entrada/data.txt", "replacement"),
        Err(WriteFailure::Conflict)
    );
    assert_eq!(
        fs::read(f.project().join("entrada/data.txt"))
            .unwrap()
            .as_slice(),
        b"original"
    );
    assert_no_stage(&f, "entrada");
}

#[test]
fn late_destination_collision_leaves_other_file_untouched() {
    let f = Fixture::new();
    let mut writer = session(&f);
    let result = writer.write_at_boundaries("entrada/data.txt", "payload", |stage| {
        if stage == Boundary::BeforePublish {
            assert!(!f.project().join("entrada/data.txt").exists());
            f.write("entrada/data.txt", "other writer");
        }
        Ok(())
    });
    assert_eq!(result, Err(WriteFailure::Conflict));
    assert_eq!(
        fs::read(f.project().join("entrada/data.txt"))
            .unwrap()
            .as_slice(),
        b"other writer"
    );
    assert_no_stage(&f, "entrada");
}

#[test]
fn prepublication_failure_cleans_stage_without_returning_payload() {
    let f = Fixture::new();
    let mut writer = session(&f);
    let result = writer.write_at_boundaries("entrada/data.txt", "payload", |stage| {
        if stage == Boundary::BeforePublish {
            Err(WriteFailure::Unavailable)
        } else {
            Ok(())
        }
    });
    assert_eq!(result, Err(WriteFailure::Unavailable));
    assert!(!f.project().join("entrada/data.txt").exists());
    assert_no_stage(&f, "entrada");
    assert_eq!(writer.remaining_bytes, MAX_TOTAL_BYTES - "payload".len());
}

#[test]
fn postpublication_failure_is_unknown_and_keeps_final_file() {
    let f = Fixture::new();
    let mut writer = session(&f);
    let result = writer.write_at_boundaries("entrada/data.txt", "payload", |stage| {
        if stage == Boundary::AfterPublish {
            Err(WriteFailure::Unavailable)
        } else {
            Ok(())
        }
    });
    assert_eq!(result, Err(WriteFailure::Unknown));
    assert_eq!(
        fs::read(f.project().join("entrada/data.txt"))
            .unwrap()
            .as_slice(),
        b"payload"
    );
    assert_no_stage(&f, "entrada");
    assert_eq!(
        writer.write("entrada/data.txt", "retry"),
        Err(WriteFailure::Unknown)
    );
    assert_eq!(
        writer.write("entrada/other.txt", "blocked"),
        Err(WriteFailure::Unknown)
    );
    assert!(!f.project().join("entrada/other.txt").exists());
    assert_eq!(
        fs::read(f.project().join("entrada/data.txt"))
            .unwrap()
            .as_slice(),
        b"payload"
    );
}

#[test]
fn write_limits_apply_before_creating_files() {
    let f = Fixture::new();
    let mut writer = session(&f);
    assert_eq!(
        writer.write("entrada/large.txt", &"x".repeat(MAX_FILE_BYTES + 1)),
        Err(WriteFailure::Limit)
    );
    writer.remaining_bytes = 4;
    writer.write("entrada/a.txt", "é").unwrap();
    assert_eq!(writer.remaining_bytes, 2);
    assert_eq!(
        writer.write("entrada/b.txt", "abc"),
        Err(WriteFailure::Limit)
    );
    assert_eq!(writer.remaining_bytes, 2);
    writer.remaining_attempts = 0;
    assert_eq!(writer.write("entrada/b.txt", ""), Err(WriteFailure::Limit));
    assert!(!f.project().join("entrada/large.txt").exists());
    assert!(!f.project().join("entrada/b.txt").exists());
    assert_no_stage(&f, "entrada");
}

#[test]
fn existing_hardlink_destination_does_not_change_either_name() {
    let f = Fixture::new();
    let outside = f.external_file();
    let destination = f.project().join("entrada/link.txt");
    fs::hard_link(&outside, &destination).unwrap();
    let mut writer = session(&f);
    assert_eq!(
        writer.write("entrada/link.txt", "replacement"),
        Err(WriteFailure::Conflict)
    );
    assert_eq!(fs::read(&outside).unwrap().as_slice(), b"OUTSIDE_FIXTURE");
    assert_eq!(
        fs::read(&destination).unwrap().as_slice(),
        b"OUTSIDE_FIXTURE"
    );
    assert_no_stage(&f, "entrada");
}

#[test]
fn substituted_stage_is_not_published_or_deleted_by_cleanup() {
    let f = Fixture::new();
    let mut writer = session(&f);
    let mut replaced = None;
    let parent = f.project().join("entrada");
    let displaced = parent.join("displaced.txt");
    let result = writer.write_at_boundaries("entrada/data.txt", "payload", |stage| {
        if stage == Boundary::BeforePublish {
            let staging_path = fs::read_dir(&parent)
                .unwrap()
                .map(|entry| entry.unwrap().path())
                .find(|path| {
                    path.file_name()
                        .unwrap()
                        .to_string_lossy()
                        .starts_with(STAGE_PREFIX)
                })
                .unwrap();
            // The original was closed before this callback. Only mutate the
            // synthetic directory, never an actual user's data.
            fs::rename(&staging_path, &displaced).unwrap();
            fs::write(&staging_path, b"replacement").unwrap();
            replaced = Some(staging_path);
        }
        Ok(())
    });
    assert_eq!(result, Err(WriteFailure::Unknown));
    assert!(!parent.join("data.txt").exists());
    assert_eq!(
        fs::read(replaced.unwrap()).unwrap().as_slice(),
        b"replacement"
    );
    assert_eq!(fs::read(displaced).unwrap().as_slice(), b"payload");
    assert_eq!(
        writer.write("entrada/new.txt", "blocked"),
        Err(WriteFailure::Unknown)
    );
}

#[test]
fn journal_records_begin_before_publication_and_known_outcomes() {
    let f = Fixture::new();
    let mut writer = session(&f);
    let path = writer.journal.path.clone();
    writer
        .write_at_boundaries("entrada/data.txt", "payload", |boundary| {
            if boundary == Boundary::BeforePublish {
                let journal = FileJournal::recover(&fs::read(&path).unwrap()).unwrap();
                assert_eq!(journal.records().len(), 1);
                assert_eq!(journal.records()[0].outcome, None);
                assert!(!f.project().join("entrada/data.txt").exists());
            }
            Ok(())
        })
        .unwrap();
    assert_eq!(
        writer.write("entrada_extra/denied.txt", "no"),
        Err(WriteFailure::Denied)
    );
    assert_eq!(
        writer.write("entrada/data.txt", "no"),
        Err(WriteFailure::Conflict)
    );
    let journal = writer.journal.recovered();
    let outcomes: Vec<_> = journal
        .records()
        .iter()
        .map(|record| record.outcome)
        .collect();
    assert_eq!(
        outcomes,
        [
            Some(FileOutcome::Confirmed),
            Some(FileOutcome::Denied),
            Some(FileOutcome::FailedKnown)
        ]
    );
}

#[test]
fn journal_failure_before_effect_blocks_writes() {
    let f = Fixture::new();
    let mut writer = session(&f);
    writer.journal.fail_before = true;
    assert_eq!(
        writer.write("entrada/data.txt", "payload"),
        Err(WriteFailure::Unknown)
    );
    assert!(writer.journal.recovered().records().is_empty());
    writer.journal.fail_before = false;
    assert_eq!(
        writer.write("entrada/data.txt", "retry"),
        Err(WriteFailure::Unknown)
    );
    assert!(!f.project().join("entrada/data.txt").exists());
    assert_no_stage(&f, "entrada");
}

#[test]
fn journal_failure_after_effect_preserves_pending_record_and_final_file() {
    let f = Fixture::new();
    let mut writer = session(&f);
    writer.journal.fail_after = true;
    assert_eq!(
        writer.write("entrada/data.txt", "payload"),
        Err(WriteFailure::Unknown)
    );
    let mut recovered = writer.journal.recovered();
    assert_eq!(recovered.records()[0].outcome, None);
    assert_eq!(
        recovered.begin(FileOperation::WriteNew),
        Err(JournalError::Pending)
    );
    writer.journal.fail_after = false;
    assert_eq!(
        writer.write("entrada/new.txt", "blocked"),
        Err(WriteFailure::Unknown)
    );
    assert_eq!(
        fs::read(f.project().join("entrada/data.txt"))
            .unwrap()
            .as_slice(),
        b"payload"
    );
    assert!(!f.project().join("entrada/new.txt").exists());
}

#[test]
fn journal_remembers_uncertain_publication_and_blocks_replay() {
    let f = Fixture::new();
    let mut writer = session(&f);
    assert_eq!(
        writer.write_at_boundaries("entrada/data.txt", "payload", |boundary| {
            if boundary == Boundary::AfterPublish {
                Err(WriteFailure::Unavailable)
            } else {
                Ok(())
            }
        }),
        Err(WriteFailure::Unknown)
    );
    let mut recovered = writer.journal.recovered();
    assert_eq!(recovered.records()[0].outcome, Some(FileOutcome::Unknown));
    assert_eq!(
        recovered.begin(FileOperation::WriteNew),
        Err(JournalError::Uncertain)
    );
    assert_no_stage(&f, "entrada");
}

#[test]
fn journal_does_not_store_names_or_content() {
    let f = Fixture::new();
    let mut writer = session(&f);
    let name = "entrada/private-marker.txt";
    let payload = "SECRET_SYNTHETIC_DATA";
    writer.write(name, payload).unwrap();
    let bytes = fs::read(&writer.journal.path).unwrap();
    assert_eq!(
        bytes.len(),
        JOURNAL_HEADER.len() + 2 * absoluta_core::file_journal::EVENT_BYTES
    );
    for marker in [
        name.as_bytes(),
        b"private-marker.txt".as_slice(),
        payload.as_bytes(),
    ] {
        assert!(!bytes.windows(marker.len()).any(|window| window == marker));
    }
}

// E05.1: glue confined to this integration test binary. Both operations
// share one persistent fixture journal; the interpreter receives neither
// ambient paths nor raw OS errors. No production adapter is installed.
#[derive(Default)]
struct TestConsole(String);

impl RuntimeHost for TestConsole {
    fn emit_output(&mut self, text: &str) -> Result<(), String> {
        self.0.push_str(text);
        Ok(())
    }
}

fn port_grants() -> FileGrants {
    let mut grants = grant(FileOperation::Read, "entrada");
    grants
        .grant_directory(
            FileOperation::WriteNew,
            RelativePath::parse("saida").unwrap(),
        )
        .unwrap();
    grants
}

fn port_fixture(f: &Fixture, grants: &FileGrants) -> FilePort {
    fs::create_dir(f.project().join("saida")).unwrap();
    let scope = FileScope::new(grants, None);
    FilePort {
        reader: super::super::identity::ReadSession::pin(f.root(), &scope).unwrap(),
        writer: WriteSession::pin(f, &scope).unwrap(),
    }
}

fn execute_fixture_port(
    script: &str,
    grants: &FileGrants,
    port: &mut FilePort,
    console: &mut TestConsole,
) -> FilePortReport {
    let source = SourceFile::from_bytes(
        FileId::new(1),
        "fixture.abs".into(),
        script.as_bytes().to_vec(),
    )
    .unwrap();
    let program =
        check_program(resolve_program(lower_program(parse_program(&source).unwrap())).unwrap())
            .unwrap();
    run_program_with_file_port(
        &program,
        console,
        RuntimeLimits::default(),
        CapabilitySet::console(),
        FilePortConfig {
            port,
            grants,
            ceiling: None,
        },
    )
}

#[test]
fn experimental_port_reads_and_writes_real_synthetic_files_with_one_journal() {
    let fixture = Fixture::new();
    let grants = port_grants();
    fixture.write("entrada/dados.txt", "Absoluta — São Paulo");
    let mut port = port_fixture(&fixture, &grants);
    let mut console = TestConsole::default();
    let report = execute_fixture_port(
        "read dados from: \"entrada/dados.txt\"\nsave dados to: \"saida/copia.txt\"\nshow dados",
        &grants,
        &mut port,
        &mut console,
    );
    assert!(report.result.is_ok(), "{:?}", report.result);
    assert_eq!(console.0, "Absoluta — São Paulo\n");
    assert_eq!(
        fs::read(fixture.project().join("saida/copia.txt"))
            .unwrap()
            .as_slice(),
        "Absoluta — São Paulo".as_bytes()
    );
    assert_eq!(
        report.records.as_slice(),
        port.writer.journal.recovered().records()
    );
    assert_eq!(report.records.len(), 2);
    assert_eq!(report.records[0].operation, FileOperation::Read);
    assert_eq!(report.records[1].operation, FileOperation::WriteNew);
    assert!(
        report
            .records
            .iter()
            .all(|record| record.outcome == Some(FileOutcome::Confirmed))
    );
    assert_no_stage(&fixture, "saida");
}

#[test]
fn experimental_port_preserves_existing_file_and_stops_execution() {
    let fixture = Fixture::new();
    let grants = port_grants();
    let mut port = port_fixture(&fixture, &grants);
    fixture.write("saida/existing.txt", "original");
    let mut console = TestConsole::default();
    let report = execute_fixture_port(
        "save \"replacement\" to: \"saida/existing.txt\"\nshow \"unexpected\"\nsave \"x\" to: \"saida/new.txt\"",
        &grants,
        &mut port,
        &mut console,
    );
    assert_eq!(
        report.result.unwrap_err().code,
        DiagnosticCode::FileOperationFailed
    );
    assert!(console.0.is_empty());
    assert_eq!(
        fs::read(fixture.project().join("saida/existing.txt"))
            .unwrap()
            .as_slice(),
        b"original"
    );
    assert!(!fixture.project().join("saida/new.txt").exists());
    assert_eq!(report.records.len(), 1);
    assert_eq!(report.records[0].outcome, Some(FileOutcome::FailedKnown));
    assert_eq!(
        report.records.as_slice(),
        port.writer.journal.recovered().records()
    );
    assert_no_stage(&fixture, "saida");
}

#[test]
fn experimental_port_unknown_journal_blocks_following_read_and_write() {
    let fixture = Fixture::new();
    let grants = port_grants();
    fixture.write("entrada/dados.txt", "data");
    let mut port = port_fixture(&fixture, &grants);
    port.writer.journal.fail_after = true;
    let mut console = TestConsole::default();
    let report = execute_fixture_port(
        "save \"payload\" to: \"saida/first.txt\"\nread dados from: \"entrada/dados.txt\"\nsave dados to: \"saida/second.txt\"\nshow dados",
        &grants,
        &mut port,
        &mut console,
    );
    let error = report.result.unwrap_err();
    assert_eq!(error.code, DiagnosticCode::FileOutcomeUnknown);
    assert_eq!(report.records.len(), 1);
    assert_eq!(report.records[0].outcome, Some(FileOutcome::Unknown));
    assert_eq!(port.writer.journal.recovered().records()[0].outcome, None);
    assert_eq!(port.writer.journal.recovered().records().len(), 1);
    assert!(console.0.is_empty());
    assert_eq!(
        fs::read(fixture.project().join("saida/first.txt"))
            .unwrap()
            .as_slice(),
        b"payload"
    );
    assert!(!fixture.project().join("saida/second.txt").exists());
}

#[test]
fn experimental_port_read_finish_failure_never_releases_payload() {
    let fixture = Fixture::new();
    let grants = port_grants();
    fixture.write("entrada/dados.txt", "private fixture");
    let mut port = port_fixture(&fixture, &grants);
    port.writer.journal.fail_after = true;
    let mut console = TestConsole::default();
    let report = execute_fixture_port(
        "read dados from: \"entrada/dados.txt\"\nshow dados\nsave dados to: \"saida/never.txt\"",
        &grants,
        &mut port,
        &mut console,
    );
    assert_eq!(
        report.result.unwrap_err().code,
        DiagnosticCode::FileOutcomeUnknown
    );
    assert!(console.0.is_empty());
    assert!(!fixture.project().join("saida/never.txt").exists());
    assert_eq!(report.records.len(), 1);
    assert_eq!(report.records[0].operation, FileOperation::Read);
    assert_eq!(report.records[0].outcome, Some(FileOutcome::Unknown));
    let recovered = port.writer.journal.recovered();
    assert_eq!(recovered.records()[0].operation, FileOperation::Read);
    assert_eq!(recovered.records()[0].outcome, None);
}

// E05.2: a single trusted, explicitly initialized store per synthetic
// project. A restart reads old run files; it never opens them for append,
// repairs them, deletes them or retries their effects.
fn initialize_recovery_fixture(fixture: &Fixture) {
    // Explicit host setup. A missing store on restart is never recreated.
    fs::create_dir(fixture.0.join(RUN_STORE)).unwrap();
    fs::create_dir(fixture.project().join("saida")).unwrap();
}

fn recoverable_port(fixture: &Fixture, grants: &FileGrants) -> Result<FilePort, WriteFailure> {
    let scope = FileScope::new(grants, None);
    Ok(FilePort {
        reader: super::super::identity::ReadSession::pin(fixture.root(), &scope)?,
        writer: WriteSession::pin_with_journal(fixture, &scope, true)?,
    })
}

fn execute_recoverable_port(
    script: &str,
    grants: &FileGrants,
    mut port: FilePort,
    console: &mut TestConsole,
) -> FilePortReport {
    // Consume the session. Never resume this run, even if a seal fails.
    let mut report = execute_fixture_port(script, grants, &mut port, console);
    let end = match &report.result {
        Ok(()) => RunEnd::Completed,
        Err(error)
            if matches!(
                error.code,
                DiagnosticCode::FileOutcomeUnknown | DiagnosticCode::InternalError
            ) =>
        {
            return report;
        }
        Err(_) => RunEnd::Stopped,
    };
    if port.writer.journal.seal(end).is_err() {
        report.result = Err(absoluta_core::Diagnostic::error(
            DiagnosticCode::FileOutcomeUnknown,
            "run completion could not be recorded; do not retry automatically",
            None,
        ));
    }
    report
}

fn read_run_fixture(fixture: &Fixture, number: u32) -> RecoveredRun {
    // Test inspection of a bounded file created by our own fixture.
    let id = RunId::new(number).unwrap();
    let bytes = fs::read(fixture.0.join(RUN_STORE).join(run_name(id))).unwrap();
    recover_run(id, &bytes).unwrap()
}

#[test]
fn run_store_admits_new_ids_only_after_a_known_sealed_run() {
    use absoluta_core::file_run::RunRecoveryState;
    let fixture = Fixture::new();
    initialize_recovery_fixture(&fixture);
    let grants = port_grants();
    fixture.write("entrada/dados.txt", "dados");
    let mut console = TestConsole::default();
    let first = execute_recoverable_port(
        "read dados from: \"entrada/dados.txt\"\nsave dados to: \"saida/first.txt\"",
        &grants,
        recoverable_port(&fixture, &grants).unwrap(),
        &mut console,
    );
    assert!(first.result.is_ok());
    let recovered = read_run_fixture(&fixture, 1);
    assert_eq!(
        recovered.state(),
        RunRecoveryState::Sealed(RunEnd::Completed)
    );
    assert_eq!(recovered.records(), first.records.as_slice());

    // A known no-clobber failure stops and seals, not a retry.
    let second = execute_recoverable_port(
        "save \"replacement\" to: \"saida/first.txt\"",
        &grants,
        recoverable_port(&fixture, &grants).unwrap(),
        &mut console,
    );
    assert_eq!(
        second.result.unwrap_err().code,
        DiagnosticCode::FileOperationFailed
    );
    assert_eq!(
        read_run_fixture(&fixture, 2).state(),
        RunRecoveryState::Sealed(RunEnd::Stopped)
    );
    let third = execute_recoverable_port(
        "save \"new\" to: \"saida/third.txt\"",
        &grants,
        recoverable_port(&fixture, &grants).unwrap(),
        &mut console,
    );
    assert!(third.result.is_ok());
    assert_eq!(read_run_fixture(&fixture, 3).id().get(), 3);
    assert_eq!(
        fs::read(fixture.project().join("saida/first.txt"))
            .unwrap()
            .as_slice(),
        b"dados"
    );
    assert_eq!(
        fs::read(fixture.project().join("saida/third.txt"))
            .unwrap()
            .as_slice(),
        b"new"
    );
}

#[test]
fn run_store_blocks_restart_even_if_effects_finished_but_run_did_not_seal() {
    use absoluta_core::file_run::RunRecoveryState;
    let fixture = Fixture::new();
    initialize_recovery_fixture(&fixture);
    let grants = port_grants();
    let mut port = recoverable_port(&fixture, &grants).unwrap();
    let mut console = TestConsole::default();
    let report = execute_fixture_port(
        "save \"value\" to: \"saida/first.txt\"",
        &grants,
        &mut port,
        &mut console,
    );
    assert!(report.result.is_ok());
    drop(port); // interruption between interpreter completion and run seal
    let recovered = read_run_fixture(&fixture, 1);
    assert_eq!(recovered.state(), RunRecoveryState::Interrupted);
    assert_eq!(recovered.records()[0].outcome, Some(FileOutcome::Confirmed));
    assert!(matches!(
        recoverable_port(&fixture, &grants),
        Err(WriteFailure::Unknown)
    ));
    assert_eq!(
        fs::read(fixture.project().join("saida/first.txt"))
            .unwrap()
            .as_slice(),
        b"value"
    );
    assert!(
        !fixture
            .0
            .join(RUN_STORE)
            .join(run_name(RunId::new(2).unwrap()))
            .exists()
    );
}

#[test]
fn run_store_blocks_restart_after_pending_finish_and_failed_seal() {
    use absoluta_core::file_run::RunRecoveryState;
    for fail_finish in [true, false] {
        let fixture = Fixture::new();
        initialize_recovery_fixture(&fixture);
        let grants = port_grants();
        let mut port = recoverable_port(&fixture, &grants).unwrap();
        port.writer.journal.fail_after = fail_finish;
        port.writer.journal.fail_seal = !fail_finish;
        let mut console = TestConsole::default();
        let report = execute_recoverable_port(
            "save \"payload\" to: \"saida/first.txt\"",
            &grants,
            port,
            &mut console,
        );
        assert_eq!(
            report.result.unwrap_err().code,
            DiagnosticCode::FileOutcomeUnknown
        );
        let recovered = read_run_fixture(&fixture, 1);
        assert_eq!(recovered.state(), RunRecoveryState::Interrupted);
        assert_eq!(
            recovered.records()[0].outcome,
            if fail_finish {
                None
            } else {
                Some(FileOutcome::Confirmed)
            },
        );
        assert!(matches!(
            recoverable_port(&fixture, &grants),
            Err(WriteFailure::Unknown)
        ));
        assert_eq!(
            fs::read(fixture.project().join("saida/first.txt"))
                .unwrap()
                .as_slice(),
            b"payload"
        );
    }
}

#[test]
fn run_store_blocks_after_unknown_publication_even_with_finish_record() {
    use absoluta_core::file_run::RunRecoveryState;
    let fixture = Fixture::new();
    initialize_recovery_fixture(&fixture);
    let grants = port_grants();
    let mut port = recoverable_port(&fixture, &grants).unwrap();
    let result = port
        .writer
        .write_at_boundaries("saida/payload.txt", "value", |boundary| {
            if boundary == Boundary::AfterPublish {
                Err(WriteFailure::Unavailable)
            } else {
                Ok(())
            }
        });
    assert_eq!(result, Err(WriteFailure::Unknown));
    assert_eq!(
        port.writer.journal.seal(RunEnd::Stopped),
        Err(WriteFailure::Unknown)
    );
    drop(port);
    assert_eq!(
        read_run_fixture(&fixture, 1).state(),
        RunRecoveryState::Uncertain
    );
    assert!(matches!(
        recoverable_port(&fixture, &grants),
        Err(WriteFailure::Unknown)
    ));
    assert_no_stage(&fixture, "saida");
}

#[test]
fn run_store_new_admission_cannot_bypass_an_open_run() {
    let fixture = Fixture::new();
    initialize_recovery_fixture(&fixture);
    let grants = port_grants();
    let port = recoverable_port(&fixture, &grants).unwrap();
    // Header exists but no effect and no seal. This also catches attempts
    // to open a second session while the first is still live.
    assert!(matches!(
        recoverable_port(&fixture, &grants),
        Err(WriteFailure::Unknown)
    ));
    drop(port);
    assert!(matches!(
        recoverable_port(&fixture, &grants),
        Err(WriteFailure::Unknown)
    ));
    assert_eq!(fs::read_dir(fixture.0.join(RUN_STORE)).unwrap().count(), 1);
}

#[test]
fn run_store_missing_corrupt_aliased_or_gapped_history_fails_closed() {
    for case in 0..5 {
        let fixture = Fixture::new();
        initialize_recovery_fixture(&fixture);
        let grants = port_grants();
        let directory = fixture.0.join(RUN_STORE);
        let first = directory.join(run_name(RunId::new(1).unwrap()));
        match case {
            0 => fs::remove_dir(&directory).unwrap(),
            1 => fs::write(&first, b"torn journal").unwrap(),
            2 => fs::write(directory.join(run_name(RunId::new(2).unwrap())), b"gap").unwrap(),
            3 => fs::write(directory.join("unexpected.bin"), b"unknown").unwrap(),
            _ => {
                let mut console = TestConsole::default();
                assert!(
                    execute_recoverable_port(
                        "show 1",
                        &grants,
                        recoverable_port(&fixture, &grants).unwrap(),
                        &mut console,
                    )
                    .result
                    .is_ok()
                );
                // Valid journal with a second name outside the trusted store
                // is rejected by the opened-file link-count check.
                fs::hard_link(&first, fixture.0.join("alias.bin")).unwrap();
            }
        }
        assert!(matches!(
            recoverable_port(&fixture, &grants),
            Err(WriteFailure::Unknown)
        ));
    }
}

#[test]
fn run_store_retention_limit_never_deletes_or_reuses_records() {
    let fixture = Fixture::new();
    initialize_recovery_fixture(&fixture);
    let grants = port_grants();
    for index in 0..MAX_RETAINED_RUNS {
        let mut port = recoverable_port(&fixture, &grants).unwrap();
        assert_eq!(port.writer.journal.run_id, Some(run_id_from_index(index)));
        port.writer.journal.seal(RunEnd::Completed).unwrap();
    }
    assert!(matches!(
        recoverable_port(&fixture, &grants),
        Err(WriteFailure::Limit)
    ));
    assert_eq!(
        fs::read_dir(fixture.0.join(RUN_STORE)).unwrap().count(),
        MAX_RETAINED_RUNS
    );
    assert!(read_run_fixture(&fixture, 1).permits_new_run());
}

#[test]
fn run_store_terminal_seal_blocks_further_effects_and_contains_no_payload() {
    let fixture = Fixture::new();
    initialize_recovery_fixture(&fixture);
    let grants = port_grants();
    let mut port = recoverable_port(&fixture, &grants).unwrap();
    port.writer
        .write("saida/private.txt", "SYNTHETIC_SECRET")
        .unwrap();
    port.writer.journal.seal(RunEnd::Completed).unwrap();
    assert_eq!(
        port.writer.write("saida/second.txt", "blocked"),
        Err(WriteFailure::Unknown)
    );
    assert!(!fixture.project().join("saida/second.txt").exists());
    let bytes = fs::read(&port.writer.journal.path).unwrap();
    for marker in [b"private.txt".as_slice(), b"SYNTHETIC_SECRET".as_slice()] {
        assert!(!bytes.windows(marker.len()).any(|window| window == marker));
    }
}

// E05.3: bootstrap from a selected .abs file below a trusted fixture
// anchor, then derive both grant sessions from its held parent directory.
// No script-derived ambient path and no production CLI integration.
// E05.3 integration: real source bytes and real synthetic data files, all
// in owned temporary fixtures. No use of the installed CLI.
fn bound_fixture(fixture: &Fixture, script: &str) {
    fs::create_dir(fixture.project().join("saida")).unwrap();
    fixture.write("programa.abs", script);
    BoundProject::initialize(fixture, "projeto/programa.abs").unwrap();
}

fn read_bound_run(project: &BoundProject, number: u32) -> ReconciledRun {
    let id = RunId::new(number).unwrap();
    let bytes = fs::read(project.store_path.join(run_name(id))).unwrap();
    let payload = bytes
        .strip_prefix(project.binding.encode().as_slice())
        .unwrap();
    recover_reconcile_run(id, payload).unwrap()
}

#[test]
fn bound_project_uses_the_selected_source_parent_not_the_anchor_or_cwd() {
    use absoluta_core::file_run::RunRecoveryState;
    let fixture = Fixture::new();
    fs::create_dir_all(fixture.project().join("nested/entrada")).unwrap();
    fs::create_dir(fixture.project().join("nested/saida")).unwrap();
    fixture.write("entrada/dados.txt", "wrong base");
    fixture.write("nested/entrada/dados.txt", "right base");
    fixture.write(
        "nested/programa.abs",
        "read dados from: \"entrada/dados.txt\"\nsave dados to: \"saida/result.txt\"\nshow dados",
    );
    BoundProject::initialize(&fixture, "projeto/nested/programa.abs").unwrap();
    let grants = port_grants();
    let mut console = TestConsole::default();
    let project = BoundProject::open(&fixture, "projeto/nested/programa.abs").unwrap();
    let report = execute_bound_source(&project, &grants, None, &mut console).unwrap();
    assert!(report.result.is_ok());
    assert_eq!(console.0, "right base\n");
    assert_eq!(
        fs::read(fixture.project().join("nested/saida/result.txt"))
            .unwrap()
            .as_slice(),
        b"right base"
    );
    assert!(!fixture.project().join("saida").exists());
    assert_eq!(
        read_bound_run(&project, 1).run().state(),
        RunRecoveryState::Sealed(RunEnd::Completed)
    );
    drop(project);
    // A second source in the same held project is a separate new run,
    // not authority from the prior source.
    fixture.write("nested/second.abs", "show 2");
    let project = BoundProject::open(&fixture, "projeto/nested/second.abs").unwrap();
    assert!(
        execute_bound_source(&project, &grants, None, &mut console)
            .unwrap()
            .result
            .is_ok()
    );
    assert_eq!(read_bound_run(&project, 2).run().id().get(), 2);
}

#[test]
fn bound_project_rejects_replaced_source_parent_even_at_the_same_name() {
    let fixture = Fixture::new();
    bound_fixture(&fixture, "show 1");
    let old_path = fixture.0.join("old-project");
    fs::rename(fixture.project(), old_path).unwrap();
    fs::create_dir(fixture.project()).unwrap();
    fixture.write("programa.abs", "show 1");
    assert!(matches!(
        BoundProject::open(&fixture, "projeto/programa.abs"),
        Err(WriteFailure::Unknown)
    ));
}

#[test]
fn bound_project_rejects_replaced_store_even_with_copied_marker() {
    let fixture = Fixture::new();
    bound_fixture(&fixture, "show 1");
    let store = fixture.0.join(RUN_STORE);
    let retired = fixture.0.join("old-store");
    fs::rename(&store, &retired).unwrap();
    fs::create_dir(&store).unwrap();
    fs::copy(retired.join(BINDING_NAME), store.join(BINDING_NAME)).unwrap();
    assert!(matches!(
        BoundProject::open(&fixture, "projeto/programa.abs"),
        Err(WriteFailure::Unknown)
    ));
}

#[test]
fn bound_project_refuses_a_sealed_run_copied_from_another_store() {
    let a = Fixture::new();
    let b = Fixture::new();
    bound_fixture(&a, "show 1");
    bound_fixture(&b, "show 1");
    let grants = port_grants();
    let mut console = TestConsole::default();
    let project_a = BoundProject::open(&a, "projeto/programa.abs").unwrap();
    assert!(
        execute_bound_source(&project_a, &grants, None, &mut console)
            .unwrap()
            .result
            .is_ok()
    );
    let name = run_name(RunId::new(1).unwrap());
    fs::copy(
        a.0.join(RUN_STORE).join(&name),
        b.0.join(RUN_STORE).join(&name),
    )
    .unwrap();
    let project_b = BoundProject::open(&b, "projeto/programa.abs").unwrap();
    assert!(matches!(
        project_b.port(&grants, None),
        Err(WriteFailure::Unknown)
    ));
    assert_eq!(fs::read_dir(b.0.join(RUN_STORE)).unwrap().count(), 2);
}

#[test]
fn bound_project_rejects_missing_or_invalid_binding_without_recreating_it() {
    let fixture = Fixture::new();
    bound_fixture(&fixture, "show 1");
    let marker = fixture.0.join(RUN_STORE).join(BINDING_NAME);
    fs::remove_file(&marker).unwrap();
    assert!(BoundProject::open(&fixture, "projeto/programa.abs").is_err());
    assert!(BoundProject::initialize(&fixture, "projeto/programa.abs").is_err());
    assert!(!marker.exists());
    fs::write(&marker, b"invalid").unwrap();
    assert!(BoundProject::open(&fixture, "projeto/programa.abs").is_err());
    assert_eq!(fs::read(marker).unwrap().as_slice(), b"invalid");
}

#[test]
fn source_bootstrap_rejects_unsafe_paths_aliases_and_oversized_sources() {
    let fixture = Fixture::new();
    fixture.write("programa.abs", "show 1");
    fixture.write("not-source.txt", "show 1");
    for selected in [
        "../projeto/programa.abs",
        "projeto/../programa.abs",
        "projeto/not-source.txt",
        "/programa.abs",
        "programa.abs",
        "run-journal/programa.abs",
    ] {
        assert!(matches!(
            SourceRoot::open(&fixture, selected),
            Err(WriteFailure::InvalidPath)
        ));
    }
    fs::hard_link(
        fixture.project().join("programa.abs"),
        fixture.project().join("alias.abs"),
    )
    .unwrap();
    assert!(matches!(
        SourceRoot::open(&fixture, "projeto/alias.abs"),
        Err(WriteFailure::UnsafeObject)
    ));
    fixture.write("huge.abs", vec![b'a'; absoluta_core::MAX_SOURCE_BYTES + 1]);
    assert!(matches!(
        SourceRoot::open(&fixture, "projeto/huge.abs"),
        Err(WriteFailure::Limit)
    ));
}

#[test]
fn bound_port_rechecks_source_after_admission_before_any_file_effect() {
    let fixture = Fixture::new();
    bound_fixture(&fixture, "save \"payload\" to: \"saida/result.txt\"");
    let grants = port_grants();
    let project = BoundProject::open(&fixture, "projeto/programa.abs").unwrap();
    let mut port = project.port(&grants, None).unwrap();
    // A deterministic, size-changing mutation after bootstrap. Some
    // Windows filesystems/handle policies refuse the mutation entirely.
    let source = fixture.project().join("programa.abs");
    match fs::write(&source, b"show 1") {
        Ok(()) => {
            assert_eq!(
                port.write_new(&RelativePath::parse("saida/result.txt").unwrap(), "payload"),
                Err(FilePortError::Unknown),
            );
            assert!(port.inner.writer.journal.model.records().is_empty());
        }
        Err(error) => {
            #[cfg(windows)]
            assert!(matches!(error.raw_os_error(), Some(5 | 32 | 33)), "{error}");
            #[cfg(not(windows))]
            panic!("unexpected fixture mutation failure: {error}");
        }
    }
    assert!(!fixture.project().join("saida/result.txt").exists());
    drop(port);
    // There is no terminal seal; no automatic retry.
    assert!(project.port(&grants, None).is_err());
}

#[test]
fn bound_source_preserves_preflight_and_policy_ceiling() {
    let fixture = Fixture::new();
    bound_fixture(
        &fixture,
        "show 1\nsave \"payload\" to: \"saida/result.txt\"",
    );
    let grants = port_grants();
    let ceiling = grant(FileOperation::Read, "entrada");
    let project = BoundProject::open(&fixture, "projeto/programa.abs").unwrap();
    let mut console = TestConsole::default();
    let report = execute_bound_source(&project, &grants, Some(&ceiling), &mut console).unwrap();
    assert_eq!(
        report.result.unwrap_err().code,
        DiagnosticCode::CapabilityDenied
    );
    assert!(console.0.is_empty());
    assert!(report.records.is_empty());
    assert!(!fixture.project().join("saida/result.txt").exists());
    assert!(
        !fixture
            .0
            .join(RUN_STORE)
            .join(run_name(run_id_from_index(0)))
            .exists()
    );
}

#[test]
fn bound_source_syntax_failure_does_not_reserve_a_run_or_emit_output() {
    let fixture = Fixture::new();
    bound_fixture(&fixture, "show (");
    let grants = port_grants();
    let project = BoundProject::open(&fixture, "projeto/programa.abs").unwrap();
    let mut console = TestConsole::default();
    let report = execute_bound_source(&project, &grants, None, &mut console).unwrap();
    assert!(report.result.is_err());
    assert!(console.0.is_empty());
    assert!(report.records.is_empty());
    assert_eq!(fs::read_dir(fixture.0.join(RUN_STORE)).unwrap().count(), 1);
}

// E05.4: review runs only after the active writer has closed, using
// synthetic files and explicitly authorized candidate metadata.
#[test]
fn review_observes_uncertain_publication_without_repairing_or_retrying() {
    use absoluta_core::file_run::RunRecoveryState;
    let fixture = Fixture::new();
    bound_fixture(&fixture, "show 1");
    let grants = port_grants();
    let project = BoundProject::open(&fixture, "projeto/programa.abs").unwrap();
    let mut port = project.port(&grants, None).unwrap();
    let result = port
        .inner
        .writer
        .write_at_boundaries("saida/result.txt", "payload", |boundary| {
            if boundary == Boundary::AfterPublish {
                Err(WriteFailure::Unknown)
            } else {
                Ok(())
            }
        });
    assert_eq!(result, Err(WriteFailure::Unknown));
    drop(port);
    drop(project);
    let project = BoundProject::open(&fixture, "projeto/programa.abs").unwrap();
    let name = project.store_path.join(run_name(run_id_from_index(0)));
    let before = fs::read(&name).unwrap();
    let (runs, status) = project.review().unwrap();
    assert_eq!(status, HistoryStatus::NeedsReview);
    assert_eq!(runs[0].run().state(), RunRecoveryState::Uncertain);
    assert!(runs[0].has_evidence(1));
    let read = grant(FileOperation::Read, "saida");
    let id = runs[0].run().id();
    assert_eq!(
        project
            .review_candidate(id, 1, "saida/result.txt", &read, None)
            .unwrap(),
        EvidenceComparison::MetadataMatch
    );
    assert!(matches!(
        project.review_candidate(id, 1, "saida/result.txt", &grants, None),
        Err(WriteFailure::Denied)
    ));
    assert!(matches!(
        project.review_candidate(
            id,
            1,
            "saida/result.txt",
            &read,
            Some(&FileGrants::default())
        ),
        Err(WriteFailure::Denied)
    ));
    assert!(project.port(&grants, None).is_err());
    assert_eq!(fs::read(&name).unwrap(), before);
    assert_eq!(
        fs::read(fixture.project().join("saida/result.txt"))
            .unwrap()
            .as_slice(),
        b"payload"
    );
    assert_eq!(fs::read_dir(&project.store_path).unwrap().count(), 2);
    for hidden in [
        b"payload".as_slice(),
        b"result.txt".as_slice(),
        b"saida".as_slice(),
    ] {
        assert!(!before.windows(hidden.len()).any(|window| window == hidden));
    }
}

#[test]
fn review_distinguishes_replaced_candidate_even_with_identical_size() {
    let fixture = Fixture::new();
    bound_fixture(&fixture, "save \"payload\" to: \"saida/result.txt\"");
    let grants = port_grants();
    let project = BoundProject::open(&fixture, "projeto/programa.abs").unwrap();
    let mut console = TestConsole::default();
    assert!(
        execute_bound_source(&project, &grants, None, &mut console)
            .unwrap()
            .result
            .is_ok()
    );
    let read = grant(FileOperation::Read, "saida");
    let id = run_id_from_index(0);
    assert_eq!(
        project
            .review_candidate(id, 1, "saida/result.txt", &read, None)
            .unwrap(),
        EvidenceComparison::MetadataMatch
    );
    // Keep original object alive in this directory to prevent ID reuse in
    // the test. Comparison is not a historical path/content assertion.
    fs::rename(
        fixture.project().join("saida/result.txt"),
        fixture.project().join("saida/old.txt"),
    )
    .unwrap();
    fixture.write("saida/result.txt", "changed");
    assert_eq!(
        project
            .review_candidate(id, 1, "saida/result.txt", &read, None)
            .unwrap(),
        EvidenceComparison::MetadataDiffers
    );
    assert_eq!(
        project.review_candidate(id, 1, "saida/missing.txt", &read, None),
        Err(WriteFailure::Unavailable)
    );
    assert_eq!(project.review().unwrap().1, HistoryStatus::Available);
}

#[test]
fn review_of_interrupted_before_evidence_remains_blocked() {
    let fixture = Fixture::new();
    bound_fixture(&fixture, "show 1");
    let grants = port_grants();
    let project = BoundProject::open(&fixture, "projeto/programa.abs").unwrap();
    let mut port = project.port(&grants, None).unwrap();
    port.inner
        .writer
        .journal
        .begin(FileOperation::WriteNew)
        .unwrap();
    drop(port);
    let (runs, status) = project.review().unwrap();
    assert_eq!(status, HistoryStatus::NeedsReview);
    assert!(!runs[0].has_evidence(1));
    assert_eq!(
        project.review_candidate(
            run_id_from_index(0),
            1,
            "saida/result.txt",
            &FileGrants::default(),
            None
        ),
        Ok(EvidenceComparison::NoEvidence)
    );
    assert!(project.port(&grants, None).is_err());
}

#[test]
fn review_does_not_identify_preexisting_destination_as_staged_object() {
    let fixture = Fixture::new();
    bound_fixture(&fixture, "save \"payload\" to: \"saida/result.txt\"");
    fixture.write("saida/result.txt", "original");
    let grants = port_grants();
    let project = BoundProject::open(&fixture, "projeto/programa.abs").unwrap();
    let mut console = TestConsole::default();
    assert!(
        execute_bound_source(&project, &grants, None, &mut console)
            .unwrap()
            .result
            .is_err()
    );
    let (runs, status) = project.review().unwrap();
    assert_eq!(status, HistoryStatus::Available);
    assert!(runs[0].has_evidence(1));
    assert_eq!(
        project
            .review_candidate(
                run_id_from_index(0),
                1,
                "saida/result.txt",
                &grant(FileOperation::Read, "saida"),
                None
            )
            .unwrap(),
        EvidenceComparison::MetadataDiffers
    );
    assert_eq!(
        fs::read(fixture.project().join("saida/result.txt"))
            .unwrap()
            .as_slice(),
        b"original"
    );
}

#[test]
fn review_rejects_torn_bound_evidence_without_altering_history() {
    let fixture = Fixture::new();
    bound_fixture(&fixture, "save \"payload\" to: \"saida/result.txt\"");
    let grants = port_grants();
    let project = BoundProject::open(&fixture, "projeto/programa.abs").unwrap();
    let mut console = TestConsole::default();
    assert!(
        execute_bound_source(&project, &grants, None, &mut console)
            .unwrap()
            .result
            .is_ok()
    );
    let name = project.store_path.join(run_name(run_id_from_index(0)));
    let bytes = fs::read(&name).unwrap();
    let end = PROJECT_BINDING_BYTES
        + reconcile_header(run_id_from_index(0)).len()
        + absoluta_core::file_journal::EVENT_BYTES
        + 9;
    fs::write(&name, &bytes[..end]).unwrap();
    assert!(project.review().is_err());
    assert!(project.port(&grants, None).is_err());
    assert_eq!(fs::read(&name).unwrap().as_slice(), &bytes[..end]);
    assert!(fixture.project().join("saida/result.txt").exists());
}

#[test]
fn review_retention_reports_full_and_preserves_every_bound_record() {
    let fixture = Fixture::new();
    bound_fixture(&fixture, "show 1");
    let grants = port_grants();
    let project = BoundProject::open(&fixture, "projeto/programa.abs").unwrap();
    let mut console = TestConsole::default();
    for _ in 0..MAX_RETAINED_RUNS {
        assert!(
            execute_bound_source(&project, &grants, None, &mut console)
                .unwrap()
                .result
                .is_ok()
        );
    }
    let (runs, status) = project.review().unwrap();
    assert_eq!(status, HistoryStatus::Full);
    assert_eq!(runs.len(), MAX_RETAINED_RUNS);
    assert!(matches!(
        project.port(&grants, None),
        Err(WriteFailure::Limit)
    ));
    assert_eq!(
        fs::read_dir(&project.store_path).unwrap().count(),
        MAX_RETAINED_RUNS + 1
    );
}

#[test]
fn evidence_failure_prevents_publication_and_leaves_unsealed_run() {
    let fixture = Fixture::new();
    bound_fixture(&fixture, "show 1");
    let grants = port_grants();
    let project = BoundProject::open(&fixture, "projeto/programa.abs").unwrap();
    let mut port = project.port(&grants, None).unwrap();
    port.inner.writer.journal.fail_evidence = true;
    assert_eq!(
        port.write_new(&RelativePath::parse("saida/result.txt").unwrap(), "payload"),
        Err(FilePortError::Unknown)
    );
    drop(port);
    assert!(!fixture.project().join("saida/result.txt").exists());
    assert_no_stage(&fixture, "saida");
    let (runs, status) = project.review().unwrap();
    assert_eq!(status, HistoryStatus::NeedsReview);
    assert_eq!(runs[0].run().records()[0].outcome, None);
    assert!(!runs[0].has_evidence(1));
    assert!(project.port(&grants, None).is_err());
}

#[test]
fn bound_archive_is_explicit_and_keeps_original_records_and_global_ids() {
    let fixture = Fixture::new();
    bound_fixture(&fixture, "show 1");
    let grants = port_grants();
    let project = BoundProject::open(&fixture, "projeto/programa.abs").unwrap();
    assert_eq!(project.archive_full_history(), Ok(None));
    let mut console = TestConsole::default();
    for _ in 0..MAX_RETAINED_RUNS {
        assert!(
            execute_bound_source(&project, &grants, None, &mut console)
                .unwrap()
                .result
                .is_ok()
        );
    }
    let original = fs::read(project.store_path.join(run_name(run_id_from_index(0)))).unwrap();
    assert_eq!(project.archive_full_history(), Ok(Some(1)));
    assert_eq!(project.archive_full_history(), Ok(None));
    let (runs, status, batches) = project.review_history().unwrap();
    assert_eq!(
        (runs.len(), status, batches),
        (16, HistoryStatus::Available, 1)
    );
    assert_eq!(
        fs::read(project.store_path.join(run_name(run_id_from_index(0)))).unwrap(),
        original
    );
    assert!(
        execute_bound_source(&project, &grants, None, &mut console)
            .unwrap()
            .result
            .is_ok()
    );
    let (runs, status, batches) = project.review_history().unwrap();
    assert_eq!(
        (runs.len(), status, batches),
        (17, HistoryStatus::Available, 1)
    );
    assert_eq!(runs[16].run().id().get(), 17);
}

#[test]
fn bound_archive_cannot_release_uncertain_full_batch() {
    let fixture = Fixture::new();
    bound_fixture(&fixture, "show 1");
    let grants = port_grants();
    let project = BoundProject::open(&fixture, "projeto/programa.abs").unwrap();
    let mut console = TestConsole::default();
    for _ in 1..MAX_RETAINED_RUNS {
        assert!(
            execute_bound_source(&project, &grants, None, &mut console)
                .unwrap()
                .result
                .is_ok()
        );
    }
    let mut port = project.port(&grants, None).unwrap();
    let effect = port
        .inner
        .writer
        .journal
        .begin(FileOperation::WriteNew)
        .unwrap();
    port.inner
        .writer
        .journal
        .finish(effect, FileOutcome::Unknown)
        .unwrap();
    drop(port);
    let path = project.store_path.join(run_name(run_id_from_index(15)));
    let before = fs::read(&path).unwrap();
    assert_eq!(project.archive_full_history(), Err(WriteFailure::Unknown));
    assert_eq!(
        project.review_history().unwrap().1,
        HistoryStatus::NeedsReview
    );
    assert!(matches!(
        project.port(&grants, None),
        Err(WriteFailure::Unknown)
    ));
    assert!(!project.store_path.join(archive_name(1)).exists());
    assert_eq!(fs::read(path).unwrap(), before);
}

#[test]
fn bound_archive_total_cap_never_deletes_or_reuses_any_record() {
    let fixture = Fixture::new();
    bound_fixture(&fixture, "show 1");
    let project = BoundProject::open(&fixture, "projeto/programa.abs").unwrap();
    // Construct valid synthetic historical metadata (no real script effects)
    // to exercise the maximum bounded inventory without hundreds of runs.
    for batch in 1..=MAX_ARCHIVE_BATCHES + 1 {
        let mut records = Vec::new();
        for offset in 0..MAX_RETAINED_RUNS {
            let id = run_id_from_index((batch - 1) * MAX_RETAINED_RUNS + offset);
            let mut payload = reconcile_header(id);
            payload
                .extend_from_slice(&seal_run(&FileJournal::default(), RunEnd::Completed).unwrap());
            let mut stored = project.binding.encode();
            stored.extend_from_slice(&payload);
            fs::write(project.store_path.join(run_name(id)), stored).unwrap();
            records.push(payload);
        }
        if batch <= MAX_ARCHIVE_BATCHES {
            let snapshot = archive_batch_bytes(project.binding, batch, &records).unwrap();
            fs::write(project.store_path.join(archive_name(batch)), snapshot).unwrap();
        }
    }
    let (runs, status, batches) = project.review_history().unwrap();
    assert_eq!(
        (runs.len(), status, batches),
        (
            MAX_TOTAL_RETAINED_RUNS,
            HistoryStatus::Full,
            MAX_ARCHIVE_BATCHES
        )
    );
    assert_eq!(project.archive_full_history(), Err(WriteFailure::Limit));
    assert!(matches!(
        project.port(&port_grants(), None),
        Err(WriteFailure::Limit)
    ));
    assert!(
        !project
            .store_path
            .join(archive_name(MAX_ARCHIVE_BATCHES + 1))
            .exists()
    );
    assert!(
        !project
            .store_path
            .join(run_name(run_id_from_index(MAX_TOTAL_RETAINED_RUNS)))
            .exists()
    );
    assert_eq!(
        fs::read_dir(&project.store_path).unwrap().count(),
        1 + MAX_TOTAL_RETAINED_RUNS + MAX_ARCHIVE_BATCHES
    );
}

#[test]
fn bound_live_ai_invocation_is_preflighted_and_seals_file_effects() {
    use absoluta_core::ai::profile::Profile;
    use absoluta_core::ai::protocol::{PreparedRequest, ProviderReply};
    use absoluta_core::ai::runtime::{Limits, LiveSession, LiveTransport, ProviderFailure};
    struct Fake;
    impl LiveTransport for Fake {
        fn exchange(
            &mut self,
            request: &PreparedRequest,
        ) -> Result<ProviderReply, ProviderFailure> {
            request
                .decode_response(br#"{"model":"qwen3:4b-instruct","done":true,"done_reason":"stop","message":{"role":"assistant","content":"{\"category\":\"A\"}"}}"#)
                .map_err(|_| ProviderFailure::Unavailable)
        }
    }

    let fixture = Fixture::new();
    bound_fixture(
        &fixture,
        "read chamados from: \"entrada/chamados.csv\" columns:\n    text id\n    text texto\nclassificados = ai.classify chamados column: \"texto\" into: [\"A\", \"B\"] as: \"categoria\" fallback: \"B\"\nsave classificados to: \"saida/classificados.csv\"\n",
    );
    fixture.write("entrada/chamados.csv", "id,texto\n1,synthetic\n");
    let project = BoundProject::open(&fixture, "projeto/programa.abs").unwrap();
    let grants = port_grants();
    let mut console = TestConsole::default();
    let mut session = LiveSession::new(
        Profile::Local,
        Profile::Local,
        Profile::Local.default_model(),
        Box::new(Fake),
        Limits::default(),
    )
    .unwrap_or_else(|_| panic!("test session denied"));
    let report = project
        .run_with_ai(
            ExecutionConfig {
                grants: &grants,
                ceiling: None,
                capabilities: CapabilitySet::console(),
                limits: RuntimeLimits::default(),
            },
            &mut console,
            &mut session,
        )
        .unwrap();
    assert!(report.result.is_ok(), "{:?}", report.result);
    let output = fs::read_to_string(fixture.project().join("saida/classificados.csv")).unwrap();
    assert!(output.contains("1,synthetic,A,valid,none"), "{output}");
    assert_eq!(
        read_bound_run(&project, 1).run().state(),
        absoluta_core::file_run::RunRecoveryState::Sealed(RunEnd::Completed)
    );
}
