use super::*;

/// A platform may prevent rename while a fixture handle is held. Record
/// that separately from a successfully simulated replacement. Only known
/// Windows permission/sharing errors are accepted; verify no move occurred.
fn move_fixture(source: &Path, destination: &Path) -> bool {
    match fs::rename(source, destination) {
        Ok(()) => true,
        Err(error) => {
            #[cfg(windows)]
            if matches!(error.raw_os_error(), Some(5 | 32 | 33)) {
                assert!(source.exists());
                assert!(!destination.exists());
                eprintln!("fixture mutation blocked by Windows: {error}");
                return false;
            }
            panic!("fixture rename failed: {error}");
        }
    }
}

fn assert_refused(result: Result<String, ReadFailure>) {
    assert!(
        matches!(
            result,
            Err(ReadFailure::UnsafeObject | ReadFailure::Unavailable)
        ),
        "expected changed path to be denied, got {result:?}"
    );
}

#[test]
fn reads_only_within_pinned_effective_policy_root() {
    let f = Fixture::new();
    f.write("entrada/sub/data.txt", "allowed");
    f.write("entrada/data.txt", "denied");
    let requested = grant(FileOperation::Read, "entrada");
    let ceiling = grant(FileOperation::Read, "entrada/sub");
    let mut pinned =
        ReadSession::pin(f.root(), &FileScope::new(&requested, Some(&ceiling))).unwrap();
    assert_eq!(pinned.roots.len(), 1);
    assert_eq!(pinned.roots[0].path.as_str(), "entrada/sub");
    assert_eq!(pinned.read("entrada/sub/data.txt", 100).unwrap(), "allowed");
    assert_eq!(
        pinned.read("entrada/data.txt", 100),
        Err(ReadFailure::Denied)
    );
    assert_eq!(pinned.read("entrada/sub", 100), Err(ReadFailure::Denied));
    assert_eq!(
        pinned.read("entrada/sub/../data.txt", 100),
        Err(ReadFailure::InvalidPath)
    );
}

#[test]
fn empty_or_write_only_authority_pins_no_read_roots() {
    let f = Fixture::new();
    f.write("entrada/data.txt", "secret");
    let empty = FileGrants::default();
    let write = grant(FileOperation::WriteNew, "entrada");
    let read = grant(FileOperation::Read, "entrada");
    for scope in [
        FileScope::new(&empty, None),
        FileScope::new(&write, None),
        FileScope::new(&read, Some(&empty)),
    ] {
        let mut pinned = ReadSession::pin(f.root(), &scope).unwrap();
        assert!(pinned.roots.is_empty());
        assert_eq!(
            pinned.read("entrada/data.txt", 100),
            Err(ReadFailure::Denied)
        );
    }
}

#[test]
fn fails_session_creation_for_missing_or_nondirectory_effective_root() {
    let f = Fixture::new();
    f.write("entrada/data.txt", "not a directory");
    for root in ["missing", "entrada/data.txt"] {
        let requested = grant(FileOperation::Read, root);
        let result = ReadSession::pin(f.root(), &FileScope::new(&requested, None));
        assert!(matches!(
            result,
            Err(ReadFailure::UnsafeObject | ReadFailure::Unavailable)
        ));
    }
}

#[test]
fn verifies_real_directory_identity_not_just_name_and_type() {
    let f = Fixture::new();
    let project = f.root();
    let device = verified_directory(&project, None).unwrap();
    let work = MetadataBudget::new(MAX_METADATA_WORK);
    let mut chain = pin_chain(&project, ["entrada"], device, &work).unwrap();
    verify_chain(&project, &chain, device, &work).unwrap();
    // A different existing directory has a different object identity even
    // on a platform that forbids renaming the original while held.
    chain[0].name = "entrada_extra".to_owned();
    assert_eq!(
        verify_chain(&project, &chain, device, &work),
        Err(ReadFailure::UnsafeObject)
    );
}

#[test]
fn refuses_substituted_grant_without_falling_back_to_broader_root() {
    let f = Fixture::new();
    f.write("entrada/sub/data.txt", "original");
    let mut requested = grant(FileOperation::Read, "entrada");
    requested
        .grant_directory(
            FileOperation::Read,
            RelativePath::parse("entrada/sub").unwrap(),
        )
        .unwrap();
    let mut pinned = ReadSession::pin(f.root(), &FileScope::new(&requested, None)).unwrap();
    let source = f.project().join("entrada/sub");
    let moved = move_fixture(&source, &f.0.join("fora/moved"));
    if moved {
        fs::create_dir(&source).unwrap();
        f.write("entrada/sub/data.txt", "substitution");
    }
    let result = pinned.read("entrada/sub/data.txt", 100);
    if moved {
        assert_refused(result);
    } else {
        assert_eq!(result.unwrap(), "original");
    }
}

#[test]
fn rechecks_descendant_chain_before_reading_original_open_handle() {
    let f = Fixture::new();
    f.write("entrada/sub/data.txt", "original");
    let mut pinned = session(&f);
    let mut moved = false;
    let result = pinned.read_at_boundaries("entrada/sub/data.txt", 100, |stage, _work| {
        if stage == Boundary::BeforeRead {
            let source = f.project().join("entrada/sub");
            moved = move_fixture(&source, &f.0.join("fora/moved"));
            if moved {
                fs::create_dir(&source).unwrap();
                f.write("entrada/sub/data.txt", "substitution");
            }
        }
    });
    if moved {
        assert_eq!(
            pinned.budget.remaining_bytes(),
            FileReadLimits::default().max_total_read_bytes
        );
        assert_refused(result);
    } else {
        assert_eq!(
            pinned.budget.remaining_bytes(),
            FileReadLimits::default().max_total_read_bytes - "original".len()
        );
        assert_eq!(result.unwrap(), "original");
    }
}

#[test]
fn discards_payload_when_leaf_is_replaced_after_read() {
    let f = Fixture::new();
    f.write("entrada/data.txt", "original");
    let mut pinned = session(&f);
    let mut moved = false;
    let result = pinned.read_at_boundaries("entrada/data.txt", 100, |stage, _work| {
        if stage == Boundary::AfterRead {
            moved = move_fixture(
                &f.project().join("entrada/data.txt"),
                &f.0.join("fora/moved.txt"),
            );
            if moved {
                // Same byte length; identity, not size alone, must differ.
                f.write("entrada/data.txt", "replaced");
            }
        }
    });
    // Bytes were observed before the mutation; charge them whether the
    // payload is rejected or the OS prevented the fixture rename.
    assert_eq!(
        pinned.budget.remaining_bytes(),
        FileReadLimits::default().max_total_read_bytes - "original".len()
    );
    if moved {
        assert_refused(result);
    } else {
        assert_eq!(result.unwrap(), "original");
    }
}

#[test]
fn denies_hardlinks_and_limits_with_the_pinned_adapter_too() {
    let f = Fixture::new();
    f.write("entrada/data.txt", "é");
    let outside = f.external_file();
    fs::hard_link(outside, f.project().join("entrada/alias.txt")).unwrap();
    let mut pinned = session(&f);
    assert_eq!(
        pinned.read("entrada/alias.txt", 100),
        Err(ReadFailure::UnsafeObject)
    );
    assert_eq!(pinned.read("entrada/data.txt", 1), Err(ReadFailure::Limit));
    assert_eq!(pinned.read("entrada/data.txt", 2).unwrap(), "é");
}

fn budgeted_session(fixture: &Fixture, file: usize, total: usize, attempts: usize) -> ReadSession {
    let requested = grant(FileOperation::Read, "entrada");
    ReadSession::pin_with_limits(
        fixture.root(),
        &FileScope::new(&requested, None),
        FileReadLimits {
            max_file_bytes: file,
            max_total_read_bytes: total,
            max_attempts: attempts,
        },
    )
    .unwrap()
}

#[test]
fn enforces_cumulative_quota_across_actual_file_reads() {
    let f = Fixture::new();
    f.write("entrada/a.txt", "é");
    f.write("entrada/b.txt", "abc");
    let mut pinned = budgeted_session(&f, 10, 6, 5);
    assert_eq!(pinned.read("entrada/a.txt", 100).unwrap(), "é");
    assert_eq!(pinned.budget.remaining_bytes(), 4);
    assert_eq!(pinned.read("entrada/b.txt", 100).unwrap(), "abc");
    assert_eq!(pinned.budget.remaining_bytes(), 1);
    // A single byte of headroom is insufficient for a nonempty payload
    // plus EOF verification; no second read of the first payload.
    assert_eq!(pinned.read("entrada/a.txt", 100), Err(ReadFailure::Limit));
    assert_eq!(pinned.budget.remaining_bytes(), 1);
}

#[test]
fn invalid_utf8_consumes_bytes_and_failed_metadata_does_not() {
    let f = Fixture::new();
    f.write("entrada/invalid.txt", [0xff, 0xfe]);
    f.write("entrada/large.txt", "abcde");
    let mut pinned = budgeted_session(&f, 4, 8, 4);
    assert_eq!(
        pinned.read("entrada/invalid.txt", 100),
        Err(ReadFailure::InvalidUtf8)
    );
    assert_eq!(pinned.budget.remaining_bytes(), 6);
    assert_eq!(
        pinned.read("entrada/large.txt", 100),
        Err(ReadFailure::Limit)
    );
    assert_eq!(pinned.budget.remaining_bytes(), 6);
    assert_eq!(pinned.budget.remaining_attempts(), 2);
}

#[test]
fn denied_invalid_and_missing_requests_charge_attempt_budget() {
    let f = Fixture::new();
    f.write("entrada/data.txt", "ok");
    let mut pinned = budgeted_session(&f, 10, 20, 3);
    assert_eq!(
        pinned.read("entrada_extra/data.txt", 100),
        Err(ReadFailure::Denied)
    );
    assert_eq!(
        pinned.read("../data.txt", 100),
        Err(ReadFailure::InvalidPath)
    );
    assert_eq!(
        pinned.read("entrada/missing.txt", 100),
        Err(ReadFailure::Unavailable)
    );
    assert_eq!(pinned.budget.remaining_attempts(), 0);
    assert_eq!(pinned.budget.remaining_bytes(), 20);
    assert_eq!(
        pinned.read("entrada/data.txt", 100),
        Err(ReadFailure::Limit)
    );
}

#[test]
fn charges_probe_and_preserves_prior_bytes_on_reader_failure() {
    let limits = FileReadLimits {
        max_file_bytes: 3,
        max_total_read_bytes: 10,
        max_attempts: 3,
    };
    let mut budget = FileReadBudget::new(limits);
    let mut cursor = io::Cursor::new(b"abcdef");
    {
        let mut lease = budget.begin(3).unwrap();
        assert_eq!(
            read_with_budget(&mut cursor, &mut lease),
            Err(ReadFailure::Limit)
        );
    }
    assert_eq!(cursor.position(), 4);
    assert_eq!(budget.remaining_bytes(), 6);

    struct PartialThenError(bool);
    impl Read for PartialThenError {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.0 {
                return Err(io::Error::other("fixture error"));
            }
            assert!(!buf.is_empty());
            self.0 = true;
            buf[0] = b'x';
            Ok(1)
        }
    }
    {
        let mut lease = budget.begin(3).unwrap();
        assert_eq!(
            read_with_budget(&mut PartialThenError(false), &mut lease),
            Err(ReadFailure::Unavailable)
        );
    }
    assert_eq!(budget.remaining_bytes(), 5);
    assert_eq!(budget.remaining_attempts(), 1);
}

#[test]
fn metadata_budget_clamps_and_never_replenishes() {
    let ceiling = MetadataBudget::new(usize::MAX);
    assert_eq!(ceiling.remaining(), MAX_METADATA_WORK);

    let small = MetadataBudget::new(2);
    small.charge().unwrap();
    small.charge().unwrap();
    assert_eq!(small.remaining(), 0);
    assert_eq!(small.charge(), Err(ReadFailure::Limit));
    assert_eq!(small.charge(), Err(ReadFailure::Limit));
    assert_eq!(small.remaining(), 0);
}

#[test]
fn pin_plan_counts_duplicated_ancestors_and_respects_ceiling() {
    let parent = RelativePath::parse("entrada").unwrap();
    let child = RelativePath::parse("entrada/sub").unwrap();
    assert_eq!(check_pin_plan(&[&parent, &child], 3), Ok(()));
    assert_eq!(
        check_pin_plan(&[&parent, &child], 2),
        Err(ReadFailure::Limit)
    );
    assert_eq!(check_pin_plan(&[], 0), Ok(()));

    let deep = RelativePath::parse(&["a"; 40].join("/")).unwrap();
    assert_eq!(
        check_pin_plan(&[&deep; 7], usize::MAX),
        Err(ReadFailure::Limit)
    );
}

#[test]
fn rejects_session_when_pin_or_setup_budget_is_insufficient() {
    let f = Fixture::new();
    let requested = grant(FileOperation::Read, "entrada/sub");
    let scope = FileScope::new(&requested, None);
    for (work, pins) in [(MAX_METADATA_WORK, 1), (0, MAX_PINNED_COMPONENTS)] {
        let result = ReadSession::pin_with_work_limits(
            f.root(),
            &scope,
            FileReadLimits::default(),
            work,
            pins,
        );
        assert!(matches!(result, Err(ReadFailure::Limit)));
    }
}

#[test]
fn directory_search_charges_iterator_steps_even_when_entry_is_absent() {
    let f = Fixture::new();
    f.write("entrada/data.txt", "fixture");
    let dir = f.root().open_dir_nofollow("entrada").unwrap();
    let work = MetadataBudget::new(2);
    assert_eq!(
        exact_entry(&dir, "missing.txt", &work),
        Err(ReadFailure::Limit)
    );
    assert_eq!(work.remaining(), 0);
    assert_eq!(
        exact_entry(&dir, "data.txt", &work),
        Err(ReadFailure::Limit)
    );
}

#[test]
fn metadata_budget_is_shared_across_requests_and_denials_do_no_lookup() {
    let f = Fixture::new();
    f.write("entrada/data.txt", "fixture");
    let mut pinned = session(&f);
    let before = pinned.work.remaining();
    assert_eq!(
        pinned.read("entrada_extra/data.txt", 100),
        Err(ReadFailure::Denied)
    );
    assert_eq!(
        pinned.read("../data.txt", 100),
        Err(ReadFailure::InvalidPath)
    );
    assert_eq!(pinned.work.remaining(), before);
    assert_eq!(
        pinned.read("entrada/missing.txt", 100),
        Err(ReadFailure::Unavailable)
    );
    let after_failure = pinned.work.remaining();
    assert!(after_failure < before);
    assert_eq!(pinned.read("entrada/data.txt", 100).unwrap(), "fixture");
    assert!(pinned.work.remaining() < after_failure);
}

#[test]
fn metadata_exhaustion_at_final_verification_disallows_payload() {
    let f = Fixture::new();
    f.write("entrada/data.txt", "fixture");
    let requested = grant(FileOperation::Read, "entrada");
    let mut pinned = ReadSession::pin_with_work_limits(
        f.root(),
        &FileScope::new(&requested, None),
        FileReadLimits::default(),
        4096,
        MAX_PINNED_COMPONENTS,
    )
    .unwrap();
    let result = pinned.read_at_boundaries("entrada/data.txt", 100, |stage, work| {
        if stage == Boundary::AfterRead {
            // Simulate spending the remaining metadata work immediately before
            // the final verification. No additional metered lookup is allowed.
            while work.charge().is_ok() {}
        }
    });
    assert_eq!(result, Err(ReadFailure::Limit));
    assert_eq!(pinned.work.remaining(), 0);
    assert_eq!(
        pinned.budget.remaining_bytes(),
        FileReadLimits::default().max_total_read_bytes - "fixture".len()
    );
    assert_eq!(
        pinned.read("entrada/data.txt", 100),
        Err(ReadFailure::Limit)
    );
    assert_eq!(
        pinned.budget.remaining_bytes(),
        FileReadLimits::default().max_total_read_bytes - "fixture".len()
    );
}

#[test]
fn binary_and_text_reads_share_physical_attempt_and_byte_budget() {
    let f = Fixture::new();
    f.write("entrada/text.txt", "abc");
    let raw = [0x50, 0x4b, 0xff, 0x00];
    fs::write(f.project().join("entrada/raw.xlsx"), raw).unwrap();
    let mut pinned = budgeted_session(&f, 16, 8, 4);
    assert_eq!(pinned.read("entrada/text.txt", 16).unwrap(), "abc");
    assert_eq!(pinned.read_xlsx("entrada/raw.xlsx", 16).unwrap(), raw);
    assert_eq!(pinned.budget.remaining_bytes(), 1);
    assert_eq!(pinned.budget.remaining_attempts(), 2);
    assert_eq!(
        pinned.read_xlsx("entrada/raw.xlsx", 16),
        Err(ReadFailure::Limit)
    );
}

#[test]
fn binary_read_discards_payload_when_leaf_is_replaced_after_read() {
    let f = Fixture::new();
    let original = [0xff, 0x00, 0x50, 0x4b];
    let path = f.project().join("entrada/raw.xlsx");
    fs::write(&path, original).unwrap();
    let mut pinned = session(&f);
    let mut moved = false;
    let result = pinned.read_bytes_at_boundaries("entrada/raw.xlsx", 100, |stage, _work| {
        if stage == Boundary::AfterRead {
            moved = move_fixture(&path, &f.0.join("fora/moved.xlsx"));
            if moved {
                fs::write(&path, [1, 2, 3, 4]).unwrap();
            }
        }
    });
    assert_eq!(
        pinned.budget.remaining_bytes(),
        FileReadLimits::default().max_total_read_bytes - original.len()
    );
    if moved {
        assert!(matches!(
            result,
            Err(ReadFailure::UnsafeObject | ReadFailure::Unavailable)
        ));
    } else {
        assert_eq!(result.unwrap(), original);
    }
}
