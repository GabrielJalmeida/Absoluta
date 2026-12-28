//! Experimental controlled-project adapter with no-clobber publication.
//! Not a sandbox or a crash-consistent transaction.
use super::identity::{
    MAX_METADATA_WORK, MAX_PINNED_COMPONENTS, MetadataBudget, PinnedRoot, exact_entry,
    metered_facts, open_regular, pin_chain, pin_scope, verify_chain,
};
use super::*;
#[cfg(test)]
use absoluta_core::file_journal::JOURNAL_HEADER;
use absoluta_core::file_journal::{FileEvent, FileJournal, FileOutcome, JournalError};
use absoluta_core::file_reconcile::{
    EvidenceComparison, HistoryStatus, MAX_ARCHIVE_BATCHES, MAX_ARCHIVE_BYTES,
    MAX_RECONCILE_RUN_BYTES, MAX_RETAINED_RUNS, MAX_TOTAL_RETAINED_RUNS, ReconciledRun,
    ResourceObservation, archive_batch_bytes, history_status_with_archives, publication_evidence,
    reconcile_header, recover_reconcile_run,
};
use absoluta_core::file_run::{MAX_RUN_JOURNAL_BYTES, RunEnd, RunId, seal_run};
#[cfg(test)]
use absoluta_core::file_run::{RecoveredRun, recover_run};
use std::io::Write;

// Fault toggles only exist in fixture builds. Live methods always use
// the real IO result. The private boundary callbacks are no-ops in run().
macro_rules! injected {
    ($journal:expr, $field:ident) => {{
        #[cfg(test)]
        {
            $journal.$field
        }
        #[cfg(not(test))]
        {
            false
        }
    }};
}

const MAX_FILE_BYTES: usize = 1024 * 1024;
const MAX_TOTAL_BYTES: usize = 8 * 1024 * 1024;
const MAX_ATTEMPTS: usize = 64;
const STAGE_PREFIX: &str = absoluta_core::file_scope::RESERVED_STAGE_PREFIX;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteFailure {
    Denied,
    InvalidPath,
    Limit,
    UnsafeObject,
    Conflict,
    Unavailable,
    // Publication or cleanup could not be established. Never retry blindly.
    Unknown,
}

impl From<ReadFailure> for WriteFailure {
    fn from(error: ReadFailure) -> Self {
        match error {
            ReadFailure::Denied => Self::Denied,
            ReadFailure::InvalidPath => Self::InvalidPath,
            ReadFailure::Limit => Self::Limit,
            ReadFailure::UnsafeObject => Self::UnsafeObject,
            ReadFailure::Unavailable | ReadFailure::InvalidUtf8 => Self::Unavailable,
        }
    }
}

impl From<io::Error> for WriteFailure {
    fn from(_: io::Error) -> Self {
        Self::Unavailable
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Boundary {
    BeforePublish,
    AfterPublish,
}

// A trusted run journal outside the selected source tree.
// No script-supplied path or payload reaches this file.
struct RunJournal {
    file: File,
    #[cfg(test)]
    path: PathBuf,
    model: FileJournal,
    poisoned: bool,
    #[cfg(test)]
    fail_before: bool,
    #[cfg(test)]
    fail_after: bool,
    run_id: Option<RunId>,
    sealed: bool,
    #[cfg(test)]
    fail_seal: bool,
    reconcile: bool,
    #[cfg(test)]
    fail_evidence: bool,
}

impl RunJournal {
    #[cfg(test)]
    fn create(fixture: &Fixture) -> Result<Self, WriteFailure> {
        static NEXT_JOURNAL: AtomicU64 = AtomicU64::new(0);
        let id = NEXT_JOURNAL.fetch_add(1, Ordering::Relaxed);
        let path = fixture.0.join(format!("audit-{id:016x}.bin"));
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        file.write_all(JOURNAL_HEADER)?;
        file.sync_all()?;
        Ok(Self {
            file,
            path,
            model: FileJournal::default(),
            poisoned: false,
            #[cfg(test)]
            fail_before: false,
            #[cfg(test)]
            fail_after: false,
            run_id: None,
            sealed: false,
            #[cfg(test)]
            fail_seal: false,
            reconcile: false,
            #[cfg(test)]
            fail_evidence: false,
        })
    }

    #[cfg(test)]
    fn create_run(fixture: &Fixture) -> Result<Self, WriteFailure> {
        let (id, file, path) = admit_run(fixture)?;
        Ok(Self::from_admitted(id, file, false).with_test_path(path))
    }

    fn from_admitted(id: RunId, file: File, reconcile: bool) -> Self {
        Self {
            file,
            #[cfg(test)]
            path: PathBuf::new(),
            model: FileJournal::default(),
            poisoned: false,
            #[cfg(test)]
            fail_before: false,
            #[cfg(test)]
            fail_after: false,
            run_id: Some(id),
            sealed: false,
            #[cfg(test)]
            fail_seal: false,
            reconcile,
            #[cfg(test)]
            fail_evidence: false,
        }
    }

    #[cfg(test)]
    fn with_test_path(mut self, path: PathBuf) -> Self {
        self.path = path;
        self
    }

    fn seal(&mut self, end: RunEnd) -> Result<(), WriteFailure> {
        if self.run_id.is_none() || self.poisoned || self.sealed {
            return Err(WriteFailure::Unknown);
        }
        let bytes = match seal_run(&self.model, end) {
            Ok(bytes) => bytes,
            Err(_) => {
                self.poisoned = true;
                return Err(WriteFailure::Unknown);
            }
        };
        self.append_bytes(&bytes, injected!(self, fail_seal))?;
        self.sealed = true;
        Ok(())
    }

    fn begin(&mut self, operation: FileOperation) -> Result<u32, WriteFailure> {
        if self.poisoned || self.sealed {
            return Err(WriteFailure::Unknown);
        }
        let event = self.model.begin(operation).map_err(|error| match error {
            JournalError::Limit => WriteFailure::Limit,
            _ => WriteFailure::Unknown,
        })?;
        let FileEvent::Begin { id, .. } = event else {
            self.poisoned = true;
            return Err(WriteFailure::Unknown);
        };
        self.append(event, injected!(self, fail_before))?;
        Ok(id)
    }

    fn finish(&mut self, id: u32, outcome: FileOutcome) -> Result<(), WriteFailure> {
        if self.poisoned || self.sealed {
            return Err(WriteFailure::Unknown);
        }
        let event = match self.model.finish(id, outcome) {
            Ok(event) => event,
            Err(_) => {
                self.poisoned = true;
                return Err(WriteFailure::Unknown);
            }
        };
        self.append(event, injected!(self, fail_after))
    }

    fn before_publication(
        &mut self,
        id: u32,
        observed: ResourceObservation,
    ) -> Result<(), WriteFailure> {
        if !self.reconcile {
            return Ok(());
        }
        let bytes = publication_evidence(id, observed).map_err(|_| WriteFailure::Unknown)?;
        self.append_bytes(&bytes, injected!(self, fail_evidence))
    }

    fn append(&mut self, event: FileEvent, simulated_failure: bool) -> Result<(), WriteFailure> {
        self.append_bytes(&event.encode(), simulated_failure)
    }

    fn append_bytes(&mut self, bytes: &[u8], simulated_failure: bool) -> Result<(), WriteFailure> {
        if self.poisoned
            || self.sealed
            || simulated_failure
            || self
                .file
                .write_all(bytes)
                .and_then(|()| self.file.sync_all())
                .is_err()
        {
            // A partial write or sync failure cannot be undone reliably.
            self.poisoned = true;
            return Err(WriteFailure::Unknown);
        }
        Ok(())
    }

    #[cfg(test)]
    fn recovered(&self) -> FileJournal {
        // Only read back our bounded, synthetic fixture, not arbitrary user files.
        FileJournal::recover(&fs::read(&self.path).unwrap()).unwrap()
    }
}

struct WriteSession {
    project: Dir,
    device: u64,
    roots: Vec<PinnedRoot>,
    work: MetadataBudget,
    remaining_bytes: usize,
    remaining_attempts: usize,
    journal: RunJournal,
}

impl WriteSession {
    #[cfg(test)]
    fn pin(fixture: &Fixture, scope: &FileScope<'_>) -> Result<Self, WriteFailure> {
        Self::pin_with_journal(fixture, scope, false)
    }

    #[cfg(test)]
    fn pin_with_journal(
        fixture: &Fixture,
        scope: &FileScope<'_>,
        recoverable: bool,
    ) -> Result<Self, WriteFailure> {
        Self::pin_project(fixture.root(), scope, || {
            if recoverable {
                RunJournal::create_run(fixture)
            } else {
                RunJournal::create(fixture)
            }
        })
    }

    fn pin_project(
        project: Dir,
        scope: &FileScope<'_>,
        journal: impl FnOnce() -> Result<RunJournal, WriteFailure>,
    ) -> Result<Self, WriteFailure> {
        let (device, roots, work) = pin_scope(
            &project,
            scope,
            FileOperation::WriteNew,
            MAX_METADATA_WORK,
            MAX_PINNED_COMPONENTS,
        )?;
        Ok(Self {
            project,
            device,
            roots,
            work,
            remaining_bytes: MAX_TOTAL_BYTES,
            remaining_attempts: MAX_ATTEMPTS,
            journal: journal()?,
        })
    }

    fn write(&mut self, name: &str, text: &str) -> Result<(), WriteFailure> {
        self.write_at_boundaries(name, text, |_| Ok(()))
    }

    fn write_at_boundaries(
        &mut self,
        name: &str,
        text: &str,
        boundary: impl FnMut(Boundary) -> Result<(), WriteFailure>,
    ) -> Result<(), WriteFailure> {
        let id = self.journal.begin(FileOperation::WriteNew)?;
        let result = self.write_inner(id, name, text, boundary);
        let outcome = match result {
            Ok(()) => FileOutcome::Confirmed,
            Err(WriteFailure::Denied) => FileOutcome::Denied,
            Err(WriteFailure::Unknown) => FileOutcome::Unknown,
            Err(_) => FileOutcome::FailedKnown,
        };
        self.journal.finish(id, outcome)?;
        result
    }

    fn write_inner(
        &mut self,
        effect_id: u32,
        name: &str,
        text: &str,
        mut boundary: impl FnMut(Boundary) -> Result<(), WriteFailure>,
    ) -> Result<(), WriteFailure> {
        self.remaining_attempts = self
            .remaining_attempts
            .checked_sub(1)
            .ok_or(WriteFailure::Limit)?;
        let target = RelativePath::parse(name).map_err(|_| WriteFailure::InvalidPath)?;
        if target
            .components()
            .any(|part| part.to_ascii_lowercase().starts_with(STAGE_PREFIX))
        {
            return Err(WriteFailure::InvalidPath);
        }
        let (root, suffix) = self
            .roots
            .iter()
            .filter_map(|root| root.relative_suffix(&target).map(|suffix| (root, suffix)))
            .max_by_key(|(root, _)| root.path.as_str().len())
            .ok_or(WriteFailure::Denied)?;

        // Reserve the full scheduled payload, never refund an admitted attempt.
        let size = text.len();
        if size > MAX_FILE_BYTES {
            return Err(WriteFailure::Limit);
        }
        self.remaining_bytes = self
            .remaining_bytes
            .checked_sub(size)
            .ok_or(WriteFailure::Limit)?;
        let work = &self.work;
        let device = self.device;
        verify_chain(&self.project, &root.chain, device, work)?;
        let directory = root.directory()?;
        let (parent_path, leaf) = suffix
            .rsplit_once('/')
            .map_or((None, suffix), |(parent, leaf)| (Some(parent), leaf));
        let ancestors = parent_path.into_iter().flat_map(|path| path.split('/'));
        let descendants = pin_chain(directory, ancestors, device, work)?;
        let parent = descendants.last().map_or(directory, |entry| &entry.handle);
        let verify_parent = || -> Result<(), WriteFailure> {
            verify_chain(&self.project, &root.chain, device, work)?;
            verify_chain(directory, &descendants, device, work)?;
            Ok(())
        };
        verify_parent()?;

        // Test-only internal name; create_new is the collision guard. No
        // truncation, rename-overwrite or creation of missing directories.
        static NEXT_STAGE: AtomicU64 = AtomicU64::new(0);
        let id = NEXT_STAGE.fetch_add(1, Ordering::Relaxed);
        let stage = format!("{STAGE_PREFIX}{id:016x}");
        let mut options = OpenOptions::new();
        options
            .write(true)
            .create_new(true)
            .follow(FollowSymlinks::No);
        work.charge()?;
        let mut file = match parent.open_with(&stage, &options) {
            Ok(file) => file.into_std(),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                return Err(WriteFailure::Unavailable);
            }
            Err(_) => return Err(WriteFailure::Unknown),
        };

        // Once creation succeeds, cannot claim a clean failure without
        // identifying and safely cleaning this specific staging object.
        let initial = metered_facts(&file, work).map_err(|_| WriteFailure::Unknown)?;
        check_regular(&initial, device).map_err(|_| WriteFailure::Unknown)?;

        let result = (|| -> Result<HandleFacts, WriteFailure> {
            file.write_all(text.as_bytes())?;
            file.flush()?;
            file.sync_all()?;
            let completed = metered_facts(&file, work)?;
            check_regular(&completed, device)?;
            if !same_object(&initial, &completed) || completed.len != size as u64 {
                return Err(WriteFailure::UnsafeObject);
            }
            Ok(completed)
        })();
        // Close the write handle before publication / cleanup, including
        // Windows sharing constraints. This POC requires a trusted directory;
        // checking identity by name does not close hostile replacement races.
        drop(file);

        let result = result.and_then(|completed| {
            boundary(Boundary::BeforePublish)?;
            verify_parent()?;
            let current_stage = inspect_named(parent, &stage, device, work)?;
            // Some platforms update modification metadata when the write
            // handle closes. Check identity/size now, and use the closed
            // staging object's facts as the publication reference.
            if !same_object(&current_stage, &completed)
                || current_stage.links != 1
                || current_stage.len != completed.len
            {
                return Err(WriteFailure::UnsafeObject);
            }
            if self.journal.reconcile {
                // Record the staged object's identity and size before the
                // namespace change; the durable record contains no path.
                let observed = resource_observation(parent, &current_stage, device, work)?;
                self.journal.before_publication(effect_id, observed)?;
                verify_parent()?;
                let again = inspect_named(parent, &stage, device, work)?;
                if again != current_stage {
                    return Err(WriteFailure::UnsafeObject);
                }
            }
            work.charge()?;
            // A single no-replace namespace operation: never remove an
            // existing destination. Failure other than AlreadyExists is
            // deliberately treated as uncertain, with no retry or fallback.
            match parent.hard_link(&stage, parent, leaf) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                    return Err(WriteFailure::Conflict);
                }
                Err(_) => return Err(WriteFailure::Unknown),
            }
            boundary(Boundary::AfterPublish).map_err(|_| WriteFailure::Unknown)?;
            verify_parent().map_err(|_| WriteFailure::Unknown)?;
            let linked =
                inspect_named(parent, leaf, device, work).map_err(|_| WriteFailure::Unknown)?;
            if !same_object(&linked, &current_stage)
                || linked.links != 2
                || linked.len != current_stage.len
                || linked.modified != current_stage.modified
            {
                return Err(WriteFailure::Unknown);
            }
            Ok(current_stage)
        });

        // Only cleanup the internal staging name after verifying identity.
        // A failed cleanup always yields Unknown. Never unlink the final name.
        // Separate, small quota for mandatory cleanup, unavailable to scripts.
        let cleanup_work = MetadataBudget::new(MAX_SCAN_ENTRIES + 8);
        if cleanup_stage(parent, &stage, device, &initial, &cleanup_work).is_err() {
            return Err(WriteFailure::Unknown);
        }
        let completed = result?;
        verify_parent().map_err(|_| WriteFailure::Unknown)?;
        let final_facts =
            inspect_named(parent, leaf, device, work).map_err(|_| WriteFailure::Unknown)?;
        if !same_object(&final_facts, &completed)
            || final_facts.links != 1
            || final_facts.len != completed.len
            || final_facts.modified != completed.modified
        {
            return Err(WriteFailure::Unknown);
        }
        Ok(())
    }
}

fn same_object(left: &HandleFacts, right: &HandleFacts) -> bool {
    left.device == right.device && left.identity == right.identity
}

fn inspect_named(
    parent: &Dir,
    name: &str,
    device: u64,
    work: &MetadataBudget,
) -> Result<HandleFacts, WriteFailure> {
    exact_entry(parent, name, work)?;
    work.charge()?;
    if !parent.symlink_metadata(name)?.is_file() {
        return Err(WriteFailure::UnsafeObject);
    }
    let mut options = OpenOptions::new();
    options.read(true).follow(FollowSymlinks::No);
    #[cfg(unix)]
    options.nonblock(true);
    work.charge()?;
    let handle = parent.open_with(name, &options)?.into_std();
    let facts = metered_facts(&handle, work)?;
    if !facts.regular || facts.directory || facts.device != device || facts.identity == 0 {
        return Err(WriteFailure::UnsafeObject);
    }
    // This handle is used only for metadata, never to read payload bytes.
    Ok(facts)
}

fn cleanup_stage(
    parent: &Dir,
    stage: &str,
    device: u64,
    initial: &HandleFacts,
    work: &MetadataBudget,
) -> Result<(), WriteFailure> {
    let current = inspect_named(parent, stage, device, work)?;
    if !same_object(&current, initial) || !matches!(current.links, 1 | 2) {
        return Err(WriteFailure::UnsafeObject);
    }
    work.charge()?;
    parent.remove_file(stage)?;
    Ok(())
}

use absoluta_core::file_port::{
    ExperimentalFilePort, FilePortConfig, FilePortError, FilePortReport,
    preflight_file_access_with_live_ai, preflight_file_access_with_xlsx,
    run_program_with_file_port, run_program_with_live_ai,
};
use absoluta_core::{
    CapabilitySet, DiagnosticCode, FileId, RuntimeHost, RuntimeLimits, SourceFile,
    check_program_for_ai_execution, check_program_for_file_execution, lower_program, parse_program,
    resolve_program,
};

struct FilePort {
    reader: super::identity::ReadSession,
    writer: WriteSession,
}

fn port_read_error(error: ReadFailure) -> FilePortError {
    match error {
        ReadFailure::Denied | ReadFailure::InvalidPath => FilePortError::Denied,
        ReadFailure::Limit => FilePortError::Limit,
        ReadFailure::UnsafeObject | ReadFailure::Unavailable | ReadFailure::InvalidUtf8 => {
            FilePortError::FailedKnown
        }
    }
}

fn port_write_error(error: WriteFailure) -> FilePortError {
    match error {
        WriteFailure::Denied | WriteFailure::InvalidPath => FilePortError::Denied,
        WriteFailure::Limit => FilePortError::Limit,
        WriteFailure::Unknown => FilePortError::Unknown,
        WriteFailure::UnsafeObject | WriteFailure::Unavailable | WriteFailure::Conflict => {
            FilePortError::FailedKnown
        }
    }
}

impl FilePort {
    fn read_payload<T>(
        &mut self,
        path: &RelativePath,
        max_bytes: usize,
        read: impl FnOnce(&mut super::identity::ReadSession, &str, usize) -> Result<T, ReadFailure>,
    ) -> Result<T, FilePortError> {
        let id = self
            .writer
            .journal
            .begin(FileOperation::Read)
            .map_err(port_write_error)?;
        let result = read(&mut self.reader, path.as_str(), max_bytes).map_err(port_read_error);
        let outcome = match &result {
            Ok(_) => FileOutcome::Confirmed,
            Err(FilePortError::Denied) => FileOutcome::Denied,
            Err(FilePortError::Unknown) => FileOutcome::Unknown,
            Err(FilePortError::Limit | FilePortError::FailedKnown) => FileOutcome::FailedKnown,
        };
        self.writer
            .journal
            .finish(id, outcome)
            .map_err(port_write_error)?;
        result
    }
}

impl ExperimentalFilePort for FilePort {
    fn read_text(
        &mut self,
        path: &RelativePath,
        max_bytes: usize,
    ) -> Result<String, FilePortError> {
        self.read_payload(path, max_bytes, super::identity::ReadSession::read)
    }

    fn supports_xlsx(&self) -> bool {
        true
    }

    fn read_xlsx(
        &mut self,
        path: &RelativePath,
        max_bytes: usize,
    ) -> Result<Vec<u8>, FilePortError> {
        self.read_payload(path, max_bytes, super::identity::ReadSession::read_xlsx)
    }

    fn write_new(&mut self, path: &RelativePath, text: &str) -> Result<(), FilePortError> {
        self.writer
            .write(path.as_str(), text)
            .map_err(port_write_error)
    }
}

const RUN_STORE: &str = "run-journal";

fn run_name(id: RunId) -> String {
    format!("run-{:08}.bin", id.get())
}

fn run_id_from_index(index: usize) -> RunId {
    RunId::new(u32::try_from(index + 1).unwrap()).unwrap()
}

fn archive_name(batch: usize) -> String {
    format!("archive-{batch:08}.bin")
}

fn read_store_file(
    directory: &Dir,
    name: &str,
    device: u64,
    work: &MetadataBudget,
    max_bytes: usize,
) -> Result<Vec<u8>, WriteFailure> {
    let (mut file, before) =
        open_regular(directory, name, device, work).map_err(|_| WriteFailure::Unknown)?;
    let bytes = read_bounded(&mut file, max_bytes).map_err(|_| WriteFailure::Unknown)?;
    let after = metered_facts(&file, work).map_err(|_| WriteFailure::Unknown)?;
    let (_check, named) =
        open_regular(directory, name, device, work).map_err(|_| WriteFailure::Unknown)?;
    if before != after || after != named || after.len != bytes.len() as u64 {
        return Err(WriteFailure::Unknown);
    }
    Ok(bytes)
}

fn read_stored(
    directory: &Dir,
    id: RunId,
    device: u64,
    work: &MetadataBudget,
    binding: Option<ProjectBinding>,
) -> Result<Vec<u8>, WriteFailure> {
    let max_bytes = if binding.is_some() {
        MAX_RECONCILE_RUN_BYTES + PROJECT_BINDING_BYTES
    } else {
        MAX_RUN_JOURNAL_BYTES
    };
    let bytes = read_store_file(directory, &run_name(id), device, work, max_bytes)?;
    let payload = if let Some(binding) = binding {
        bytes
            .strip_prefix(binding.encode().as_slice())
            .ok_or(WriteFailure::Unknown)?
    } else {
        bytes.as_slice()
    };
    Ok(payload.to_vec())
}

#[cfg(test)]
fn admit_run(fixture: &Fixture) -> Result<(RunId, File, PathBuf), WriteFailure> {
    // Trusted fixture root only, never an ambient path coming from a script.
    let root = Dir::open_ambient_dir(&fixture.0, ambient_authority())
        .map_err(|_| WriteFailure::Unknown)?;
    let device = verified_directory(&root, None).map_err(|_| WriteFailure::Unknown)?;
    let work = MetadataBudget::new(MAX_METADATA_WORK);
    let chain = pin_chain(&root, [RUN_STORE], device, &work).map_err(|_| WriteFailure::Unknown)?;
    let directory = &chain.last().ok_or(WriteFailure::Unknown)?.handle;

    let (id, file) = reserve_run(directory, device, &work, None, || {
        verify_chain(&root, &chain, device, &work).map_err(|_| WriteFailure::Unknown)
    })?;
    let path = fixture.0.join(RUN_STORE).join(run_name(id));
    Ok((id, file, path))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct StoreInventory {
    runs: usize,
    archives: usize,
}

fn canonical_index(name: &str, prefix: &str, maximum: usize) -> Option<usize> {
    let number = name
        .strip_prefix(prefix)?
        .strip_suffix(".bin")?
        .parse::<usize>()
        .ok()?;
    if number == 0 || number > maximum || name != format!("{prefix}{number:08}.bin") {
        return None;
    }
    Some(number - 1)
}

fn contiguous_count(present: &[bool]) -> Result<usize, WriteFailure> {
    let count = present.iter().take_while(|&&exists| exists).count();
    if present[count..].iter().any(|&exists| exists) {
        return Err(WriteFailure::Unknown);
    }
    Ok(count)
}

fn store_inventory(
    directory: &Dir,
    work: &MetadataBudget,
    bound: bool,
) -> Result<StoreInventory, WriteFailure> {
    // Exact, bounded names, no gaps, aliases or unexpected entries. The
    // unbound fixture format retains its original 16-run-only profile.
    let max_runs = if bound {
        MAX_TOTAL_RETAINED_RUNS
    } else {
        MAX_RETAINED_RUNS
    };
    let max_archives = if bound { MAX_ARCHIVE_BATCHES } else { 0 };
    let max_entries = max_runs + max_archives + if bound { 1 } else { 0 };
    let mut runs = [false; MAX_TOTAL_RETAINED_RUNS];
    let mut archives = [false; MAX_ARCHIVE_BATCHES];
    let mut binding_seen = false;
    for entry in directory
        .entries()
        .map_err(|_| WriteFailure::Unknown)?
        .take(max_entries + 1)
    {
        work.charge().map_err(|_| WriteFailure::Unknown)?;
        let entry = entry.map_err(|_| WriteFailure::Unknown)?;
        if !entry
            .file_type()
            .map_err(|_| WriteFailure::Unknown)?
            .is_file()
        {
            return Err(WriteFailure::Unknown);
        }
        let name = entry.file_name();
        let name = name.to_str().ok_or(WriteFailure::Unknown)?;
        if bound && name == BINDING_NAME {
            if binding_seen {
                return Err(WriteFailure::Unknown);
            }
            binding_seen = true;
            continue;
        }
        let present = if let Some(index) = canonical_index(name, "run-", max_runs) {
            &mut runs[index]
        } else if let Some(index) = canonical_index(name, "archive-", max_archives) {
            &mut archives[index]
        } else {
            return Err(WriteFailure::Unknown);
        };
        if *present {
            return Err(WriteFailure::Unknown);
        }
        *present = true;
    }
    if bound != binding_seen {
        return Err(WriteFailure::Unknown);
    }
    let runs = contiguous_count(&runs)?;
    let archives = contiguous_count(&archives)?;
    let active = runs
        .checked_sub(archives * MAX_RETAINED_RUNS)
        .ok_or(WriteFailure::Unknown)?;
    if active > MAX_RETAINED_RUNS {
        return Err(WriteFailure::Unknown);
    }
    Ok(StoreInventory { runs, archives })
}

struct BoundHistory {
    runs: Vec<ReconciledRun>,
    status: HistoryStatus,
    archives: usize,
    archive_candidate: Option<Vec<u8>>,
}

fn inspect_bound_history(
    directory: &Dir,
    device: u64,
    work: &MetadataBudget,
    binding: ProjectBinding,
) -> Result<BoundHistory, WriteFailure> {
    let inventory = store_inventory(directory, work, true)?;
    let mut runs = Vec::with_capacity(inventory.runs);
    let mut payloads = Vec::with_capacity(inventory.runs);
    for index in 0..inventory.runs {
        let id = run_id_from_index(index);
        let bytes = read_stored(directory, id, device, work, Some(binding))?;
        runs.push(recover_reconcile_run(id, &bytes).map_err(|_| WriteFailure::Unknown)?);
        payloads.push(bytes);
    }
    let status = history_status_with_archives(&runs, inventory.archives)
        .map_err(|_| WriteFailure::Unknown)?;
    // Every snapshot must match all original bytes in its respective
    // batch. Invalid or missing records are not replaced by an archive.
    for batch in 1..=inventory.archives {
        let records = &payloads[(batch - 1) * MAX_RETAINED_RUNS..batch * MAX_RETAINED_RUNS];
        let expected =
            archive_batch_bytes(binding, batch, records).map_err(|_| WriteFailure::Unknown)?;
        let actual = read_store_file(
            directory,
            &archive_name(batch),
            device,
            work,
            MAX_ARCHIVE_BYTES,
        )?;
        if actual != expected {
            return Err(WriteFailure::Unknown);
        }
    }
    let archive_candidate =
        if status == HistoryStatus::Full && inventory.archives < MAX_ARCHIVE_BATCHES {
            let records = &payloads[inventory.archives * MAX_RETAINED_RUNS..];
            Some(
                archive_batch_bytes(binding, inventory.archives + 1, records)
                    .map_err(|_| WriteFailure::Unknown)?,
            )
        } else {
            None
        };
    // Observe the same bounded inventory before returning. Not an atomic
    // snapshot against a hostile OS process; all directory trust rules apply.
    if store_inventory(directory, work, true)? != inventory {
        return Err(WriteFailure::Unknown);
    }
    Ok(BoundHistory {
        runs,
        status,
        archives: inventory.archives,
        archive_candidate,
    })
}

fn reserve_run(
    directory: &Dir,
    device: u64,
    work: &MetadataBudget,
    binding: Option<ProjectBinding>,
    verify: impl FnOnce() -> Result<(), WriteFailure>,
) -> Result<(RunId, File), WriteFailure> {
    let count = if let Some(binding) = binding {
        let history = inspect_bound_history(directory, device, work, binding)?;
        match history.status {
            HistoryStatus::Available => history.runs.len(),
            HistoryStatus::Full => return Err(WriteFailure::Limit),
            HistoryStatus::NeedsReview => return Err(WriteFailure::Unknown),
        }
    } else {
        #[cfg(not(test))]
        return Err(WriteFailure::Unknown);
        #[cfg(test)]
        {
            let count = store_inventory(directory, work, false)?.runs;
            for index in 0..count {
                let id = run_id_from_index(index);
                let bytes = read_stored(directory, id, device, work, None)?;
                if !recover_run(id, &bytes)
                    .map_err(|_| WriteFailure::Unknown)?
                    .permits_new_run()
                {
                    return Err(WriteFailure::Unknown);
                }
            }
            if count == MAX_RETAINED_RUNS {
                return Err(WriteFailure::Limit);
            }
            count
        }
    };

    // A single exclusive create is the reservation. Two admissions racing
    // for the same next number cannot both succeed. No retry on failure.
    verify()?;
    let id = run_id_from_index(count);
    let name = run_name(id);
    let mut options = OpenOptions::new();
    options
        .write(true)
        .create_new(true)
        .follow(FollowSymlinks::No);
    let mut file = directory
        .open_with(&name, &options)
        .map_err(|_| WriteFailure::Unknown)?
        .into_std();
    let facts = metered_facts(&file, work).map_err(|_| WriteFailure::Unknown)?;
    check_regular(&facts, device).map_err(|_| WriteFailure::Unknown)?;
    let mut header = binding.map_or_else(Vec::new, ProjectBinding::encode);
    header.extend_from_slice(&if binding.is_some() {
        reconcile_header(id)
    } else {
        id.header()
    });
    file.write_all(&header)
        .and_then(|()| file.sync_all())
        .map_err(|_| WriteFailure::Unknown)?;
    Ok((id, file))
}

use absoluta_core::file_project::{DirectoryIdentity, PROJECT_BINDING_BYTES, ProjectBinding};

const BINDING_NAME: &str = "binding.bin";

fn resource_observation(
    parent: &Dir,
    facts: &HandleFacts,
    device: u64,
    work: &MetadataBudget,
) -> Result<ResourceObservation, WriteFailure> {
    check_regular(facts, device)?;
    work.charge()?;
    let directory = parent.try_clone()?.into_std_file();
    let parent_facts = metered_facts(&directory, work)?;
    if !parent_facts.directory || parent_facts.device != device {
        return Err(WriteFailure::UnsafeObject);
    }
    ResourceObservation::new(device, parent_facts.identity, facts.identity, facts.len)
        .ok_or(WriteFailure::UnsafeObject)
}

fn observed_directory(
    dir: &Dir,
    device: u64,
    work: &MetadataBudget,
) -> Result<DirectoryIdentity, WriteFailure> {
    work.charge()?;
    let handle = dir.try_clone()?.into_std_file();
    let facts = metered_facts(&handle, work)?;
    if !facts.directory || facts.device != device {
        return Err(WriteFailure::UnsafeObject);
    }
    DirectoryIdentity::new(facts.device, facts.identity).ok_or(WriteFailure::UnsafeObject)
}

struct SourceRoot {
    anchor: Dir,
    chain: Vec<super::identity::PinnedDir>,
    leaf: String,
    source: File,
    source_facts: HandleFacts,
    bytes: Vec<u8>,
    device: u64,
    work: MetadataBudget,
}

impl SourceRoot {
    #[cfg(test)]
    fn open(fixture: &Fixture, selected: &str) -> Result<Self, WriteFailure> {
        Self::open_at(
            &Dir::open_ambient_dir(&fixture.0, ambient_authority())?,
            selected,
        )
    }

    fn open_at(anchor: &Dir, selected: &str) -> Result<Self, WriteFailure> {
        let path = RelativePath::parse(selected).map_err(|_| WriteFailure::InvalidPath)?;
        let (parent, leaf) = path
            .as_str()
            .rsplit_once('/')
            .ok_or(WriteFailure::InvalidPath)?;
        // This profile requires a dedicated source directory under the
        // trusted anchor, distinct from the sibling journal store.
        if parent.split('/').next() == Some(RUN_STORE)
            || Path::new(leaf).extension() != Some(OsStr::new("abs"))
        {
            return Err(WriteFailure::InvalidPath);
        }
        let anchor = anchor.try_clone()?;
        let device = verified_directory(&anchor, None)?;
        let work = MetadataBudget::new(MAX_METADATA_WORK);
        let chain = pin_chain(&anchor, parent.split('/'), device, &work)?;
        verify_chain(&anchor, &chain, device, &work)?;
        let directory = &chain.last().ok_or(WriteFailure::InvalidPath)?.handle;
        let (mut source, source_facts) = open_regular(directory, leaf, device, &work)?;
        let bytes = read_bounded(&mut source, absoluta_core::MAX_SOURCE_BYTES)?;
        if source_facts.len != bytes.len() as u64 {
            return Err(WriteFailure::UnsafeObject);
        }
        let result = Self {
            anchor,
            chain,
            leaf: leaf.to_owned(),
            source,
            source_facts,
            bytes,
            device,
            work,
        };
        result.verify()?;
        Ok(result)
    }

    fn directory(&self) -> Result<&Dir, WriteFailure> {
        self.chain
            .last()
            .map(|entry| &entry.handle)
            .ok_or(WriteFailure::InvalidPath)
    }

    fn verify(&self) -> Result<(), WriteFailure> {
        verify_chain(&self.anchor, &self.chain, self.device, &self.work)?;
        let current = metered_facts(&self.source, &self.work)?;
        let (_named, named) = open_regular(self.directory()?, &self.leaf, self.device, &self.work)?;
        if current != self.source_facts || named != self.source_facts {
            return Err(WriteFailure::UnsafeObject);
        }
        Ok(())
    }

    fn store_chain(&self) -> Result<Vec<super::identity::PinnedDir>, WriteFailure> {
        let chain = pin_chain(&self.anchor, [RUN_STORE], self.device, &self.work)?;
        verify_chain(&self.anchor, &chain, self.device, &self.work)?;
        Ok(chain)
    }

    fn binding(&self, store: &Dir) -> Result<ProjectBinding, WriteFailure> {
        ProjectBinding::new(
            observed_directory(&self.anchor, self.device, &self.work)?,
            observed_directory(self.directory()?, self.device, &self.work)?,
            observed_directory(store, self.device, &self.work)?,
        )
        .ok_or(WriteFailure::UnsafeObject)
    }

    fn diagnostic_source(&self) -> Result<SourceFile, absoluta_core::Diagnostic> {
        // Use the selected leaf and exact snapshot, not a second ambient
        // source read. No source name or bytes enter the persistent marker.
        SourceFile::from_bytes(FileId::new(1), self.leaf.clone(), self.bytes.clone())
            .map_err(Into::into)
    }

    fn checked(
        &self,
        live_ai: bool,
    ) -> Result<absoluta_core::CheckedProgram, absoluta_core::Diagnostic> {
        let source = self.diagnostic_source()?;
        let parsed = parse_program(&source)?;
        let resolved = resolve_program(lower_program(parsed))?;
        if live_ai {
            check_program_for_ai_execution(resolved)
        } else {
            check_program_for_file_execution(resolved)
        }
    }
}

pub struct BoundProject {
    source: SourceRoot,
    store: Vec<super::identity::PinnedDir>,
    marker: File,
    marker_facts: HandleFacts,
    binding: ProjectBinding,
    #[cfg(test)]
    store_path: PathBuf,
}

impl BoundProject {
    // Setup is a separate trusted operation, never called by reopening or
    // by the script. Refuse any existing store, even an empty directory.
    #[cfg(test)]
    fn initialize(fixture: &Fixture, selected: &str) -> Result<(), WriteFailure> {
        Self::initialize_at(
            &Dir::open_ambient_dir(&fixture.0, ambient_authority())?,
            selected,
        )
    }

    /// Explicit trusted host setup. Refuses existing stores.
    pub fn initialize_at(anchor: &Dir, selected: &str) -> Result<(), WriteFailure> {
        let source = SourceRoot::open_at(anchor, selected)?;
        source.verify()?;
        match source.anchor.create_dir(RUN_STORE) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                return Err(WriteFailure::Conflict);
            }
            Err(error) => return Err(error.into()),
        }

        // After successful exclusive creation, any failure may leave a
        // partial store. Do not remove it, repair it or suggest blind retry.
        let finish = || -> Result<(), WriteFailure> {
            let chain = source.store_chain()?;
            let store = &chain.last().ok_or(WriteFailure::Unknown)?.handle;
            let binding = source.binding(store)?;
            let mut options = OpenOptions::new();
            options
                .write(true)
                .create_new(true)
                .follow(FollowSymlinks::No);
            let mut marker = store.open_with(BINDING_NAME, &options)?.into_std();
            check_regular(&metered_facts(&marker, &source.work)?, source.device)?;
            marker.write_all(&binding.encode())?;
            marker.sync_all()?;
            source.verify()?;
            verify_chain(&source.anchor, &chain, source.device, &source.work)?;
            Ok(())
        };
        finish().map_err(|_| WriteFailure::Unknown)
    }

    #[cfg(test)]
    fn open(fixture: &Fixture, selected: &str) -> Result<Self, WriteFailure> {
        let mut project = Self::open_at(
            &Dir::open_ambient_dir(&fixture.0, ambient_authority())?,
            selected,
        )?;
        project.store_path = fixture.0.join(RUN_STORE);
        Ok(project)
    }

    /// Open an existing store under a previously authorized local anchor.
    /// The caller, not the script, is responsible for trust in this anchor.
    pub fn open_at(anchor: &Dir, selected: &str) -> Result<Self, WriteFailure> {
        let source = SourceRoot::open_at(anchor, selected)?;
        let store = source.store_chain()?;
        let directory = &store.last().ok_or(WriteFailure::Unknown)?.handle;
        let binding = source.binding(directory)?;
        let (mut marker, marker_facts) =
            open_regular(directory, BINDING_NAME, source.device, &source.work)
                .map_err(|_| WriteFailure::Unknown)?;
        let bytes =
            read_bounded(&mut marker, PROJECT_BINDING_BYTES).map_err(|_| WriteFailure::Unknown)?;
        if ProjectBinding::decode(&bytes) != Some(binding) || marker_facts.len != bytes.len() as u64
        {
            return Err(WriteFailure::Unknown);
        }
        let result = Self {
            source,
            store,
            marker,
            marker_facts,
            binding,
            #[cfg(test)]
            store_path: PathBuf::new(),
        };
        result.verify()?;
        Ok(result)
    }

    /// Diagnostic snapshot of the exact opened source. Trusted host only;
    /// the snapshot is not an authority token and execution revalidates.
    pub fn diagnostic_source(&self) -> Result<SourceFile, absoluta_core::Diagnostic> {
        self.source.diagnostic_source()
    }

    fn directory(&self) -> Result<&Dir, WriteFailure> {
        self.store
            .last()
            .map(|entry| &entry.handle)
            .ok_or(WriteFailure::Unknown)
    }

    fn verify(&self) -> Result<(), WriteFailure> {
        self.source.verify()?;
        verify_chain(
            &self.source.anchor,
            &self.store,
            self.source.device,
            &self.source.work,
        )?;
        let directory = self.directory()?;
        if self.source.binding(directory)? != self.binding {
            return Err(WriteFailure::UnsafeObject);
        }
        let current = metered_facts(&self.marker, &self.source.work)?;
        let (_check, named) = open_regular(
            directory,
            BINDING_NAME,
            self.source.device,
            &self.source.work,
        )?;
        if current != self.marker_facts || named != self.marker_facts {
            return Err(WriteFailure::Unknown);
        }
        Ok(())
    }

    // Operator-only read-only inspection, never exposed to a script.
    // Existing callers still receive all runs in global ID order.
    pub fn review(&self) -> Result<(Vec<ReconciledRun>, HistoryStatus), WriteFailure> {
        let (runs, status, _) = self.review_history()?;
        Ok((runs, status))
    }

    /// All original runs, active history status and number of archived batches.
    pub fn review_history(
        &self,
    ) -> Result<(Vec<ReconciledRun>, HistoryStatus, usize), WriteFailure> {
        self.verify()?;
        let history = inspect_bound_history(
            self.directory()?,
            self.source.device,
            &self.source.work,
            self.binding,
        )?;
        self.verify()?;
        Ok((history.runs, history.status, history.archives))
    }

    /// Explicit trusted maintenance of a full batch. None means the active
    /// batch is not full. Never deletes/renames originals or resumes runs.
    /// After any attempted creation failure preserve the journal as-is.
    pub fn archive_full_history(&self) -> Result<Option<usize>, WriteFailure> {
        self.verify()?;
        let directory = self.directory()?;
        let device = self.source.device;
        let work = &self.source.work;
        let history = inspect_bound_history(directory, device, work, self.binding)?;
        match history.status {
            HistoryStatus::NeedsReview => return Err(WriteFailure::Unknown),
            HistoryStatus::Available => return Ok(None),
            HistoryStatus::Full => {}
        }
        let Some(bytes) = history.archive_candidate else {
            return Err(WriteFailure::Limit);
        };
        let batch = history.archives + 1;
        let name = archive_name(batch);
        self.verify()?;
        let mut options = OpenOptions::new();
        options
            .write(true)
            .create_new(true)
            .follow(FollowSymlinks::No);
        // Exclusive create of the canonical snapshot: no overwrite or
        // recovery-by-retry if another operator races this maintenance.
        let mut file = directory
            .open_with(&name, &options)
            .map_err(|_| WriteFailure::Unknown)?
            .into_std();
        let initial = metered_facts(&file, work).map_err(|_| WriteFailure::Unknown)?;
        check_regular(&initial, device).map_err(|_| WriteFailure::Unknown)?;
        file.write_all(&bytes)
            .and_then(|()| file.sync_all())
            .map_err(|_| WriteFailure::Unknown)?;
        let after = metered_facts(&file, work).map_err(|_| WriteFailure::Unknown)?;
        let (_named, named) =
            open_regular(directory, &name, device, work).map_err(|_| WriteFailure::Unknown)?;
        if !same_object(&initial, &after) || after != named || after.len != bytes.len() as u64 {
            return Err(WriteFailure::Unknown);
        }
        // Recheck the entire resulting history, including both originals
        // and snapshots, before reporting a successful archival.
        let result = inspect_bound_history(directory, device, work, self.binding)?;
        self.verify().map_err(|_| WriteFailure::Unknown)?;
        if result.archives != batch
            || result.runs.len() != history.runs.len()
            || result.status != HistoryStatus::Available
        {
            return Err(WriteFailure::Unknown);
        }
        Ok(Some(batch))
    }

    pub fn review_candidate(
        &self,
        run: RunId,
        effect: u32,
        candidate: &str,
        grants: &FileGrants,
        ceiling: Option<&FileGrants>,
    ) -> Result<EvidenceComparison, WriteFailure> {
        let (runs, _) = self.review()?;
        let selected = runs
            .iter()
            .find(|entry| entry.run().id() == run)
            .ok_or(WriteFailure::Unavailable)?;
        if !selected.has_evidence(effect) {
            return Ok(EvidenceComparison::NoEvidence);
        }
        let path = RelativePath::parse(candidate).map_err(|_| WriteFailure::InvalidPath)?;
        if path
            .components()
            .any(|part| part.to_ascii_lowercase().starts_with(STAGE_PREFIX))
        {
            return Err(WriteFailure::InvalidPath);
        }
        // Metadata observation is explicit and requires a separate READ
        // grant; neither old evidence nor a write grant authorizes it.
        let scope = FileScope::new(grants, ceiling);
        if !scope.contains(FileOperation::Read, &path) {
            return Err(WriteFailure::Denied);
        }
        let base = self.source.directory()?;
        let (device, roots, work) = pin_scope(
            base,
            &scope,
            FileOperation::Read,
            MAX_METADATA_WORK,
            MAX_PINNED_COMPONENTS,
        )?;
        let (root, suffix) = roots
            .iter()
            .filter_map(|root| root.relative_suffix(&path).map(|suffix| (root, suffix)))
            .max_by_key(|(root, _)| root.path.as_str().len())
            .ok_or(WriteFailure::Denied)?;
        let directory = root.directory()?;
        let (parent_path, leaf) = suffix
            .rsplit_once('/')
            .map_or((None, suffix), |(parent, leaf)| (Some(parent), leaf));
        let chain = pin_chain(
            directory,
            parent_path.into_iter().flat_map(|path| path.split('/')),
            device,
            &work,
        )?;
        let parent = chain.last().map_or(directory, |entry| &entry.handle);
        verify_chain(base, &root.chain, device, &work)?;
        verify_chain(directory, &chain, device, &work)?;
        // We never read from this handle, only observe metadata.
        let (file, facts) = open_regular(parent, leaf, device, &work)?;
        let observed = resource_observation(parent, &facts, device, &work)?;
        verify_chain(base, &root.chain, device, &work)?;
        verify_chain(directory, &chain, device, &work)?;
        let (_named, after) = open_regular(parent, leaf, device, &work)?;
        if after != facts || metered_facts(&file, &work)? != facts {
            return Err(WriteFailure::Unknown);
        }
        self.verify()?;
        Ok(selected.compare(effect, observed))
    }

    fn admit(&self) -> Result<RunJournal, WriteFailure> {
        self.verify()?;
        let (id, file) = reserve_run(
            self.directory()?,
            self.source.device,
            &self.source.work,
            Some(self.binding),
            || self.verify(),
        )?;
        let journal = RunJournal::from_admitted(id, file, true);
        #[cfg(test)]
        let journal = journal.with_test_path(self.store_path.join(run_name(id)));
        Ok(journal)
    }

    fn port(
        &self,
        grants: &FileGrants,
        ceiling: Option<&FileGrants>,
    ) -> Result<BoundPort<'_>, WriteFailure> {
        let scope = FileScope::new(grants, ceiling);
        self.verify()?;
        let reader =
            super::identity::ReadSession::pin(self.source.directory()?.try_clone()?, &scope)?;
        let writer =
            WriteSession::pin_project(self.source.directory()?.try_clone()?, &scope, || {
                self.admit()
            })?;
        let port = BoundPort {
            project: self,
            inner: FilePort { reader, writer },
        };
        // A run has been reserved. Even a later identity failure now
        // leaves an unsealed journal and must be treated as unknown.
        port.verify().map_err(|_| WriteFailure::Unknown)?;
        Ok(port)
    }
}

struct BoundPort<'a> {
    project: &'a BoundProject,
    inner: FilePort,
}

impl BoundPort<'_> {
    fn verify(&self) -> Result<(), WriteFailure> {
        self.project.verify()?;
        let journal = &self.inner.writer.journal;
        let id = journal.run_id.ok_or(WriteFailure::Unknown)?;
        let source = &self.project.source;
        let held = metered_facts(&journal.file, &source.work)?;
        check_regular(&held, source.device)?;
        let (_check, named) = open_regular(
            self.project.directory()?,
            &run_name(id),
            source.device,
            &source.work,
        )?;
        if !same_object(&held, &named) || held.len != named.len {
            return Err(WriteFailure::Unknown);
        }
        Ok(())
    }
}

impl ExperimentalFilePort for BoundPort<'_> {
    fn read_text(
        &mut self,
        path: &RelativePath,
        max_bytes: usize,
    ) -> Result<String, FilePortError> {
        self.verify().map_err(|_| FilePortError::Unknown)?;
        let result = self.inner.read_text(path, max_bytes);
        // Never deliver a payload after an observed root/store change.
        self.verify().map_err(|_| FilePortError::Unknown)?;
        result
    }

    fn supports_xlsx(&self) -> bool {
        self.inner.supports_xlsx()
    }

    fn read_xlsx(
        &mut self,
        path: &RelativePath,
        max_bytes: usize,
    ) -> Result<Vec<u8>, FilePortError> {
        self.verify().map_err(|_| FilePortError::Unknown)?;
        let result = self.inner.read_xlsx(path, max_bytes);
        // Never deliver workbook bytes after an observed bind/store change.
        self.verify().map_err(|_| FilePortError::Unknown)?;
        result
    }

    fn write_new(&mut self, path: &RelativePath, text: &str) -> Result<(), FilePortError> {
        self.verify().map_err(|_| FilePortError::Unknown)?;
        let result = self.inner.write_new(path, text);
        self.verify().map_err(|_| FilePortError::Unknown)?;
        result
    }
}

/// Host-provided authority and budgets. No ambient permissions are inferred
/// and a policy ceiling can only restrict the supplied grants.
pub struct ExecutionConfig<'a> {
    pub grants: &'a FileGrants,
    pub ceiling: Option<&'a FileGrants>,
    pub capabilities: CapabilitySet,
    pub limits: RuntimeLimits,
}

impl BoundProject {
    pub fn run(
        &self,
        config: ExecutionConfig<'_>,
        host: &mut impl RuntimeHost,
    ) -> Result<FilePortReport, WriteFailure> {
        execute_bound_source(self, config, host, None)
    }

    pub fn run_with_ai(
        &self,
        config: ExecutionConfig<'_>,
        host: &mut impl RuntimeHost,
        ai: &mut absoluta_core::ai::runtime::LiveSession,
    ) -> Result<FilePortReport, WriteFailure> {
        execute_bound_source(self, config, host, Some(ai))
    }
}

fn execute_bound_source(
    project: &BoundProject,
    config: ExecutionConfig<'_>,
    host: &mut impl RuntimeHost,
    ai: Option<&mut absoluta_core::ai::runtime::LiveSession>,
) -> Result<FilePortReport, WriteFailure> {
    let ExecutionConfig {
        grants,
        ceiling,
        capabilities,
        limits,
    } = config;
    project.verify()?;
    let checked = match project.source.checked(ai.is_some()) {
        Ok(checked) => checked,
        Err(error) => {
            return Ok(FilePortReport {
                result: Err(error),
                records: Vec::new(),
            });
        }
    };
    // Refuse disallowed potential effects before pinning grant roots or
    // reserving a journal. Core repeats preflight immediately at execution.
    let preflight = match ai.as_ref() {
        Some(session) => {
            preflight_file_access_with_live_ai(&checked, capabilities, grants, ceiling, session)
        }
        None => preflight_file_access_with_xlsx(&checked, capabilities, grants, ceiling),
    };
    if let Err(error) = preflight {
        return Ok(FilePortReport {
            result: Err(error),
            records: Vec::new(),
        });
    }
    let mut port = project.port(grants, ceiling)?;
    let port_config = FilePortConfig {
        port: &mut port,
        grants,
        ceiling,
    };
    let mut report = match ai {
        Some(session) => {
            run_program_with_live_ai(&checked, host, limits, capabilities, port_config, session)
        }
        None => run_program_with_file_port(&checked, host, limits, capabilities, port_config),
    };
    let end = match &report.result {
        Ok(()) => RunEnd::Completed,
        Err(error)
            if matches!(
                error.code,
                DiagnosticCode::FileOutcomeUnknown | DiagnosticCode::InternalError
            ) =>
        {
            return Ok(report);
        }
        Err(_) => RunEnd::Stopped,
    };
    if port
        .verify()
        .and_then(|()| port.inner.writer.journal.seal(end))
        .is_err()
    {
        report.result = Err(absoluta_core::Diagnostic::error(
            DiagnosticCode::FileOutcomeUnknown,
            "run completion could not be recorded; do not retry automatically",
            None,
        ));
    }
    Ok(report)
}

#[cfg(test)]
#[path = "../../tests/support/file_write_noclobber.rs"]
mod tests;
