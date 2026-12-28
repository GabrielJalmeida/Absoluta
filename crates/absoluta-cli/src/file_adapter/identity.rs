//! Pinned effective directories and bounded IO for the experimental host.
//! Normal CLI integration remains disabled. The checks detect observed identity changes,
//! not every possible concurrent mutation. Never call this on untrusted FS.
use super::*;
use absoluta_core::file_budget::{FileReadBudget, FileReadLimits, ReadAttempt};
use std::cell::Cell;

// Experimental ceilings, not public policy fields. Count explicit adapter
// operations and iterator advances, not OS syscalls, time or allocations.
pub(super) const MAX_METADATA_WORK: usize = 2_000_000;
pub(super) const MAX_PINNED_COMPONENTS: usize = 256;

pub(super) struct MetadataBudget {
    remaining: Cell<usize>,
}

impl MetadataBudget {
    pub(super) fn new(requested: usize) -> Self {
        Self {
            remaining: Cell::new(requested.min(MAX_METADATA_WORK)),
        }
    }

    pub(super) fn charge(&self) -> Result<(), ReadFailure> {
        let remaining = self
            .remaining
            .get()
            .checked_sub(1)
            .ok_or(ReadFailure::Limit)?;
        self.remaining.set(remaining);
        Ok(())
    }

    #[cfg(test)]
    fn remaining(&self) -> usize {
        self.remaining.get()
    }
}

// Reject an oversized pin plan before touching filesystem objects. Shared
// ancestors are counted once per chain because this POC retains each copy.
fn check_pin_plan(roots: &[&RelativePath], requested: usize) -> Result<(), ReadFailure> {
    let limit = requested.min(MAX_PINNED_COMPONENTS);
    let count = roots.iter().try_fold(0_usize, |count, path| {
        count
            .checked_add(path.components().count())
            .filter(|&next| next <= limit)
    });
    count.ok_or(ReadFailure::Limit).map(|_| ())
}

pub(super) fn exact_entry(
    dir: &Dir,
    component: &str,
    work: &MetadataBudget,
) -> Result<(), ReadFailure> {
    work.charge()?;
    let mut entries = dir.entries()?;
    // Charge even an unsuccessful next() / EOF, before advancing.
    for _ in 0..MAX_SCAN_ENTRIES {
        work.charge()?;
        match entries.next() {
            Some(entry) => {
                let entry = entry?;
                if entry.file_name().as_os_str() == OsStr::new(component) {
                    return Ok(());
                }
            }
            None => return Err(ReadFailure::Unavailable),
        }
    }
    Err(ReadFailure::Unavailable)
}

pub(super) fn metered_facts(
    file: &File,
    work: &MetadataBudget,
) -> Result<HandleFacts, ReadFailure> {
    work.charge()?;
    handle_facts(file)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Identity {
    device: u64,
    index: u64,
}

impl Identity {
    fn of(facts: &HandleFacts) -> Self {
        Self {
            device: facts.device,
            index: facts.identity,
        }
    }
}

fn directory_identity(
    dir: &Dir,
    device: Option<u64>,
    work: &MetadataBudget,
) -> Result<Identity, ReadFailure> {
    work.charge()?;
    let file = dir.try_clone()?.into_std_file();
    let facts = metered_facts(&file, work)?;
    if !facts.directory
        || facts.identity == 0
        || device.is_some_and(|device| facts.device != device)
    {
        return Err(ReadFailure::UnsafeObject);
    }
    Ok(Identity::of(&facts))
}

fn open_directory(
    parent: &Dir,
    name: &str,
    device: u64,
    work: &MetadataBudget,
) -> Result<Dir, ReadFailure> {
    exact_entry(parent, name, work)?;
    work.charge()?;
    if !parent.symlink_metadata(name)?.is_dir() {
        return Err(ReadFailure::UnsafeObject);
    }
    work.charge()?;
    let child = parent.open_dir_nofollow(name)?;
    directory_identity(&child, Some(device), work)?;
    Ok(child)
}

pub(super) struct PinnedDir {
    name: String,
    pub(super) handle: Dir,
    identity: Identity,
}

pub(super) fn pin_chain<'a>(
    project: &Dir,
    names: impl IntoIterator<Item = &'a str>,
    device: u64,
    work: &MetadataBudget,
) -> Result<Vec<PinnedDir>, ReadFailure> {
    let mut chain: Vec<PinnedDir> = Vec::new();
    for name in names {
        let parent = chain.last().map_or(project, |entry| &entry.handle);
        let handle = open_directory(parent, name, device, work)?;
        let identity = directory_identity(&handle, Some(device), work)?;
        chain.push(PinnedDir {
            name: name.to_owned(),
            handle,
            identity,
        });
    }
    Ok(chain)
}

/// Re-walk from the held parent object through current names. Compare each
/// freshly opened directory with the held object. The held chain keeps old
/// objects alive, but a name recheck is not an atomic filesystem snapshot.
pub(super) fn verify_chain(
    project: &Dir,
    chain: &[PinnedDir],
    device: u64,
    work: &MetadataBudget,
) -> Result<(), ReadFailure> {
    work.charge()?;
    let mut parent = project.try_clone()?;
    for expected in chain {
        let current = open_directory(&parent, &expected.name, device, work)?;
        if directory_identity(&current, Some(device), work)? != expected.identity
            || directory_identity(&expected.handle, Some(device), work)? != expected.identity
        {
            return Err(ReadFailure::UnsafeObject);
        }
        parent = current;
    }
    Ok(())
}

pub(super) struct PinnedRoot {
    pub(super) path: RelativePath,
    pub(super) chain: Vec<PinnedDir>,
}

impl PinnedRoot {
    pub(super) fn directory(&self) -> Result<&Dir, ReadFailure> {
        self.chain
            .last()
            .map(|entry| &entry.handle)
            .ok_or(ReadFailure::InvalidPath)
    }

    pub(super) fn relative_suffix<'a>(&self, target: &'a RelativePath) -> Option<&'a str> {
        target
            .as_str()
            .strip_prefix(self.path.as_str())?
            .strip_prefix('/')
    }
}

// Shared by the read and write fixture experiments; authority is selected
// explicitly and never converted from one operation into the other.
pub(super) fn pin_scope(
    project: &Dir,
    scope: &FileScope<'_>,
    operation: FileOperation,
    metadata_work: usize,
    pinned_components: usize,
) -> Result<(u64, Vec<PinnedRoot>, MetadataBudget), ReadFailure> {
    let effective = scope.effective_directories(operation);
    check_pin_plan(&effective, pinned_components)?;
    let work = MetadataBudget::new(metadata_work);
    let device = directory_identity(project, None, &work)?.device;
    let mut roots = Vec::new();
    for path in effective {
        let chain = pin_chain(project, path.components(), device, &work)?;
        // Fail all session creation on a missing, aliased or unsafe root.
        verify_chain(project, &chain, device, &work)?;
        roots.push(PinnedRoot {
            path: path.clone(),
            chain,
        });
    }
    // Recheck all configured roots after opening the entire set.
    for root in &roots {
        verify_chain(project, &root.chain, device, &work)?;
    }
    Ok((device, roots, work))
}

// A session owns the trusted project handle and the effective directory
// grants exactly as they existed at pin time. No new grants can be added.
pub(super) struct ReadSession {
    project: Dir,
    device: u64,
    roots: Vec<PinnedRoot>,
    budget: FileReadBudget,
    work: MetadataBudget,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Boundary {
    BeforeRead,
    AfterRead,
}

impl ReadSession {
    pub(super) fn pin(project: Dir, scope: &FileScope<'_>) -> Result<Self, ReadFailure> {
        Self::pin_with_limits(project, scope, FileReadLimits::default())
    }

    fn pin_with_limits(
        project: Dir,
        scope: &FileScope<'_>,
        limits: FileReadLimits,
    ) -> Result<Self, ReadFailure> {
        Self::pin_with_work_limits(
            project,
            scope,
            limits,
            MAX_METADATA_WORK,
            MAX_PINNED_COMPONENTS,
        )
    }

    fn pin_with_work_limits(
        project: Dir,
        scope: &FileScope<'_>,
        limits: FileReadLimits,
        metadata_work: usize,
        pinned_components: usize,
    ) -> Result<Self, ReadFailure> {
        let (device, roots, work) = pin_scope(
            &project,
            scope,
            FileOperation::Read,
            metadata_work,
            pinned_components,
        )?;
        Ok(Self {
            project,
            device,
            roots,
            budget: FileReadBudget::new(limits),
            work,
        })
    }

    pub(super) fn read(&mut self, name: &str, limit: usize) -> Result<String, ReadFailure> {
        self.read_at_boundaries(name, limit, |_, _| {})
    }

    pub(super) fn read_xlsx(&mut self, name: &str, limit: usize) -> Result<Vec<u8>, ReadFailure> {
        if !name.ends_with(".xlsx") {
            return Err(ReadFailure::InvalidPath);
        }
        self.read_bytes_at_boundaries(name, limit, |_, _| {})
    }

    fn read_at_boundaries(
        &mut self,
        name: &str,
        limit: usize,
        boundary: impl FnMut(Boundary, &MetadataBudget),
    ) -> Result<String, ReadFailure> {
        String::from_utf8(self.read_bytes_at_boundaries(name, limit, boundary)?)
            .map_err(|_| ReadFailure::InvalidUtf8)
    }

    // Text and XLSX share the same pinned scope, verified handles, byte
    // counters, metadata budget and before/after checks, without reopening
    // a path to obtain payload. The callback is only a test fixture mutator.
    fn read_bytes_at_boundaries(
        &mut self,
        name: &str,
        limit: usize,
        mut boundary: impl FnMut(Boundary, &MetadataBudget),
    ) -> Result<Vec<u8>, ReadFailure> {
        let Self {
            project,
            device,
            roots,
            budget,
            work,
        } = self;
        let device = *device;
        let work = &*work;
        let mut attempt = budget.begin(limit).map_err(|_| ReadFailure::Limit)?;
        let target = RelativePath::parse(name).map_err(|_| ReadFailure::InvalidPath)?;
        // Overlapping effective roots: most specific wins. No retries via
        // a broader grant if the selected root fails identity validation.
        let (root, suffix) = roots
            .iter()
            .filter_map(|root| root.relative_suffix(&target).map(|suffix| (root, suffix)))
            .max_by_key(|(root, _)| root.path.as_str().len())
            .ok_or(ReadFailure::Denied)?;

        verify_chain(project, &root.chain, device, work)?;
        let directory = root.directory()?;
        let (parent_path, leaf) = suffix
            .rsplit_once('/')
            .map_or((None, suffix), |(parent, leaf)| (Some(parent), leaf));
        let ancestors = parent_path.into_iter().flat_map(|path| path.split('/'));
        let descendants = pin_chain(directory, ancestors, device, work)?;
        let parent = descendants.last().map_or(directory, |entry| &entry.handle);
        let (mut file, before) = open_regular(parent, leaf, device, work)?;
        let max_bytes = attempt.payload_limit();
        if before.len > max_bytes as u64 {
            return Err(ReadFailure::Limit);
        }

        let verify = || -> Result<(), ReadFailure> {
            verify_chain(project, &root.chain, device, work)?;
            verify_chain(directory, &descendants, device, work)?;
            // Reopen for identity evidence only. Never read content from this
            // second handle. An actual attacker race can still happen between
            // these observations; opening a special object may have effects.
            let (_check_handle, current) = open_regular(parent, leaf, device, work)?;
            if current != before {
                return Err(ReadFailure::UnsafeObject);
            }
            Ok(())
        };

        boundary(Boundary::BeforeRead, work);
        verify()?;
        if metered_facts(&file, work)? != before {
            return Err(ReadFailure::UnsafeObject);
        }
        let bytes = read_with_budget(&mut file, &mut attempt)?;
        boundary(Boundary::AfterRead, work);
        let after = metered_facts(&file, work)?;
        check_regular(&after, device)?;
        if before != after || after.len != bytes.len() as u64 {
            return Err(ReadFailure::UnsafeObject);
        }
        verify()?;
        Ok(bytes)
    }
}

/// Adapter charges the Read return count immediately, before retaining
/// bytes or validating UTF-8/identity. A failed call never yields a partial
/// payload and earlier observed bytes are not refunded.
fn read_with_budget(
    reader: &mut impl Read,
    attempt: &mut ReadAttempt<'_>,
) -> Result<Vec<u8>, ReadFailure> {
    let mut bytes = Vec::new();
    let mut chunk = [0_u8; 8192];
    loop {
        let allowed = attempt.next_capacity(chunk.len());
        if allowed == 0 {
            return Err(ReadFailure::Limit);
        }
        let count = reader.read(&mut chunk[..allowed])?;
        attempt
            .record_read(count, allowed)
            .map_err(|_| ReadFailure::Limit)?;
        if count == 0 {
            return Ok(bytes);
        }
        bytes
            .try_reserve_exact(count)
            .map_err(|_| ReadFailure::Limit)?;
        bytes.extend_from_slice(&chunk[..count]);
    }
}

pub(super) fn open_regular(
    parent: &Dir,
    name: &str,
    device: u64,
    work: &MetadataBudget,
) -> Result<(File, HandleFacts), ReadFailure> {
    exact_entry(parent, name, work)?;
    work.charge()?;
    if !parent.symlink_metadata(name)?.is_file() {
        return Err(ReadFailure::UnsafeObject);
    }
    let mut options = OpenOptions::new();
    options.read(true).follow(FollowSymlinks::No);
    #[cfg(unix)]
    options.nonblock(true);
    work.charge()?;
    let file = parent.open_with(name, &options)?.into_std();
    let facts = metered_facts(&file, work)?;
    check_regular(&facts, device)?;
    Ok((file, facts))
}

#[cfg(test)]
fn session(fixture: &Fixture) -> ReadSession {
    let requested = grant(FileOperation::Read, "entrada");
    ReadSession::pin(fixture.root(), &FileScope::new(&requested, None)).unwrap()
}

// Reuse the original platform-specific symlink/junction fixtures to
// exercise the new adapter and reject link-backed effective roots too.
#[cfg(test)]
pub(super) fn read_fixture(
    fixture: &Fixture,
    name: &str,
    max: usize,
) -> Result<String, ReadFailure> {
    session(fixture).read(name, max)
}

#[cfg(test)]
pub(super) fn pin_fixture_root(fixture: &Fixture, root: &str) -> Result<(), ReadFailure> {
    let requested = grant(FileOperation::Read, root);
    ReadSession::pin(fixture.root(), &FileScope::new(&requested, None)).map(|_| ())
}

#[cfg(test)]
#[path = "../../tests/support/file_read_identity.rs"]
mod tests;
