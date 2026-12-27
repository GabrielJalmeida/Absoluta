//! Experimental read-only recovery of a bound run with publication evidence.
//! IDs and sizes are observations, not authentication, historical proof,
//! authority, payload verification or permission to retry.
use crate::file_budget::MAX_POC_FILE_BYTES;
use crate::file_journal::{EVENT_BYTES, FileOutcome, JournalError, MAX_JOURNAL_RECORDS};
use crate::file_project::{PROJECT_BINDING_BYTES, ProjectBinding};
use crate::file_run::{MAX_RUN_JOURNAL_BYTES, RecoveredRun, RunId, recover_run};
use crate::file_scope::FileOperation;

const HEADER: &[u8] = b"ABS-FS-RUN-POC-3\n";
const EVIDENCE_TAG: u8 = 254;
const EVIDENCE_BYTES: usize = EVENT_BYTES + 4 * 8;
pub const MAX_RECONCILE_RUN_BYTES: usize =
    MAX_RUN_JOURNAL_BYTES + MAX_JOURNAL_RECORDS * EVIDENCE_BYTES;

pub fn reconcile_header(id: RunId) -> Vec<u8> {
    let mut bytes = HEADER.to_vec();
    bytes.extend_from_slice(&id.get().to_le_bytes());
    bytes
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResourceObservation {
    device: u64,
    parent: u64,
    object: u64,
    bytes: u64,
}

impl ResourceObservation {
    pub fn new(device: u64, parent: u64, object: u64, bytes: u64) -> Option<Self> {
        (parent != 0 && object != 0 && parent != object).then_some(Self {
            device,
            parent,
            object,
            bytes,
        })
    }
}

/// Evidence is appended before publication, after staging is complete.
/// No path, contents, credentials or source text.
pub fn publication_evidence(
    id: u32,
    observed: ResourceObservation,
) -> Result<[u8; EVIDENCE_BYTES], JournalError> {
    if id == 0 || observed.bytes > MAX_POC_FILE_BYTES as u64 {
        return Err(JournalError::Invalid);
    }
    let mut bytes = [0; EVIDENCE_BYTES];
    bytes[..4].copy_from_slice(&id.to_le_bytes());
    bytes[4] = EVIDENCE_TAG;
    for (chunk, value) in bytes[EVENT_BYTES..].as_chunks_mut::<8>().0.iter_mut().zip([
        observed.device,
        observed.parent,
        observed.object,
        observed.bytes,
    ]) {
        chunk.copy_from_slice(&value.to_le_bytes());
    }
    Ok(bytes)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvidenceComparison {
    NoEvidence,
    MetadataMatch,
    MetadataDiffers,
}

#[derive(Debug)]
pub struct ReconciledRun {
    run: RecoveredRun,
    evidence: Vec<(u32, ResourceObservation)>,
}

impl ReconciledRun {
    pub fn run(&self) -> &RecoveredRun {
        &self.run
    }

    pub fn has_evidence(&self, effect_id: u32) -> bool {
        self.evidence.iter().any(|(id, _)| *id == effect_id)
    }

    /// A match is only an observation about a currently opened candidate,
    /// not proof of the original destination, contents or completion.
    pub fn compare(&self, effect_id: u32, candidate: ResourceObservation) -> EvidenceComparison {
        match self.evidence.iter().find(|(id, _)| *id == effect_id) {
            None => EvidenceComparison::NoEvidence,
            Some((_, observed)) if *observed == candidate => EvidenceComparison::MetadataMatch,
            Some(_) => EvidenceComparison::MetadataDiffers,
        }
    }
}

pub fn recover_reconcile_run(id: RunId, bytes: &[u8]) -> Result<ReconciledRun, JournalError> {
    if bytes.len() > MAX_RECONCILE_RUN_BYTES {
        return Err(JournalError::Limit);
    }
    let mut remaining = bytes
        .strip_prefix(reconcile_header(id).as_slice())
        .ok_or(JournalError::Invalid)?;
    let mut events = id.header();
    let mut evidence = Vec::new();
    let mut available = None;
    while !remaining.is_empty() {
        let frame = remaining
            .first_chunk::<EVENT_BYTES>()
            .ok_or(JournalError::Invalid)?;
        if frame[4] == EVIDENCE_TAG {
            let effect_id = u32::from_le_bytes([frame[0], frame[1], frame[2], frame[3]]);
            if available.take() != Some(effect_id) {
                return Err(JournalError::Invalid);
            }
            let record = remaining
                .first_chunk::<EVIDENCE_BYTES>()
                .ok_or(JournalError::Invalid)?;
            let (values, remainder) = record[EVENT_BYTES..].as_chunks::<8>();
            let [device, parent, object, size] = values else {
                return Err(JournalError::Invalid);
            };
            if !remainder.is_empty() || evidence.len() >= MAX_JOURNAL_RECORDS {
                return Err(JournalError::Invalid);
            }
            let observed = ResourceObservation::new(
                u64::from_le_bytes(*device),
                u64::from_le_bytes(*parent),
                u64::from_le_bytes(*object),
                u64::from_le_bytes(*size),
            )
            .ok_or(JournalError::Invalid)?;
            if publication_evidence(effect_id, observed)? != *record {
                return Err(JournalError::Invalid);
            }
            evidence.push((effect_id, observed));
            remaining = &remaining[EVIDENCE_BYTES..];
        } else {
            events.extend_from_slice(frame);
            if events.len() > MAX_RUN_JOURNAL_BYTES {
                return Err(JournalError::Limit);
            }
            // Only the immediately preceding WriteNew Begin can have
            // evidence. The existing v2 parser validates event order/IDs.
            available = (frame[4] == 1 && frame[5] == 0)
                .then_some(u32::from_le_bytes([frame[0], frame[1], frame[2], frame[3]]));
            remaining = &remaining[EVENT_BYTES..];
        }
    }
    let run = recover_run(id, &events)?;
    let result = ReconciledRun { run, evidence };
    for record in result.run.records() {
        if record.operation == FileOperation::WriteNew
            && record.outcome == Some(FileOutcome::Confirmed)
            && !result.has_evidence(record.id)
        {
            return Err(JournalError::Invalid);
        }
    }
    Ok(result)
}

/// Active runs per batch, not the total including archived history.
pub const MAX_RETAINED_RUNS: usize = 16;
pub const MAX_ARCHIVE_BATCHES: usize = 16;
pub const MAX_TOTAL_RETAINED_RUNS: usize = MAX_RETAINED_RUNS * (MAX_ARCHIVE_BATCHES + 1);
const ARCHIVE_HEADER: &[u8] = b"ABS-FS-ARCHIVE-POC-1\n";
const ARCHIVE_END: &[u8] = b"ABS-FS-ARCHIVE-END\n";
pub const MAX_ARCHIVE_BYTES: usize = PROJECT_BINDING_BYTES
    + ARCHIVE_HEADER.len()
    + 4
    + MAX_RETAINED_RUNS * (4 + MAX_RECONCILE_RUN_BYTES)
    + ARCHIVE_END.len();

/// Canonical, bounded snapshot of exactly one full, consecutive batch.
/// Every record is required to be sealed with a known outcome. The host
/// compares the entire archive to this encoding of the original records.
/// No hashes, paths, payloads, authentication or authorization are added.
pub fn archive_batch_bytes(
    binding: ProjectBinding,
    batch: usize,
    records: &[Vec<u8>],
) -> Result<Vec<u8>, JournalError> {
    if batch == 0 || batch > MAX_ARCHIVE_BATCHES || records.len() != MAX_RETAINED_RUNS {
        return Err(JournalError::Invalid);
    }
    let mut bytes = binding.encode();
    bytes.extend_from_slice(ARCHIVE_HEADER);
    bytes.extend_from_slice(&(batch as u32).to_le_bytes());
    for (offset, record) in records.iter().enumerate() {
        let number = (batch - 1) * MAX_RETAINED_RUNS + offset + 1;
        let id = RunId::new(number as u32).ok_or(JournalError::Invalid)?;
        let run = recover_reconcile_run(id, record)?;
        if !run.run().permits_new_run() {
            return Err(JournalError::Uncertain);
        }
        bytes.extend_from_slice(&(record.len() as u32).to_le_bytes());
        bytes.extend_from_slice(record);
    }
    bytes.extend_from_slice(ARCHIVE_END);
    Ok(bytes)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryStatus {
    Available,
    NeedsReview,
    Full,
}

/// Report a bounded, complete history in ID order. A blocked run followed
/// by any later run is structurally inconsistent with exclusive admission.
/// The status does not authorize execution; admission still revalidates.
pub fn history_status(runs: &[ReconciledRun]) -> Result<HistoryStatus, JournalError> {
    history_status_with_archives(runs, 0)
}

/// Classify a complete run sequence after the host has verified each
/// archive against its corresponding original batch. An archive count
/// alone is not evidence, nor does this function authorize a new run.
pub fn history_status_with_archives(
    runs: &[ReconciledRun],
    archived_batches: usize,
) -> Result<HistoryStatus, JournalError> {
    if archived_batches > MAX_ARCHIVE_BATCHES || runs.len() > MAX_TOTAL_RETAINED_RUNS {
        return Err(JournalError::Limit);
    }
    let archived = archived_batches * MAX_RETAINED_RUNS;
    let active = runs
        .len()
        .checked_sub(archived)
        .ok_or(JournalError::Invalid)?;
    if active > MAX_RETAINED_RUNS {
        return Err(JournalError::Limit);
    }
    let mut blocked = false;
    for (index, item) in runs.iter().enumerate() {
        if blocked || item.run().id().get() as usize != index + 1 {
            return Err(JournalError::Invalid);
        }
        blocked = !item.run().permits_new_run();
        if blocked && index < archived {
            return Err(JournalError::Invalid);
        }
    }
    Ok(if blocked {
        HistoryStatus::NeedsReview
    } else if active == MAX_RETAINED_RUNS {
        HistoryStatus::Full
    } else {
        HistoryStatus::Available
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::file_journal::FileJournal;
    use crate::file_run::{RunEnd, RunRecoveryState, seal_run};

    fn id(n: u32) -> RunId {
        RunId::new(n).unwrap()
    }
    fn observation() -> ResourceObservation {
        ResourceObservation::new(7, 12, 13, 4).unwrap()
    }

    fn write_run(n: u32, evidence: bool, outcome: Option<FileOutcome>, seal: bool) -> Vec<u8> {
        let mut bytes = reconcile_header(id(n));
        let mut journal = FileJournal::default();
        bytes.extend_from_slice(&journal.begin(FileOperation::WriteNew).unwrap().encode());
        if evidence {
            bytes.extend_from_slice(&publication_evidence(1, observation()).unwrap());
        }
        if let Some(outcome) = outcome {
            bytes.extend_from_slice(&journal.finish(1, outcome).unwrap().encode());
        }
        if seal {
            bytes.extend_from_slice(&seal_run(&journal, RunEnd::Completed).unwrap());
        }
        bytes
    }

    #[test]
    fn evidence_matches_only_the_recorded_observation() {
        let run = recover_reconcile_run(id(1), &write_run(1, true, None, false)).unwrap();
        assert_eq!(
            run.compare(1, observation()),
            EvidenceComparison::MetadataMatch
        );
        assert_eq!(
            run.compare(2, observation()),
            EvidenceComparison::NoEvidence
        );
        for candidate in [
            ResourceObservation::new(8, 12, 13, 4).unwrap(),
            ResourceObservation::new(7, 14, 13, 4).unwrap(),
            ResourceObservation::new(7, 12, 14, 4).unwrap(),
            ResourceObservation::new(7, 12, 13, 5).unwrap(),
        ] {
            assert_eq!(
                run.compare(1, candidate),
                EvidenceComparison::MetadataDiffers
            );
        }
        assert!(!run.run().permits_new_run());
    }

    #[test]
    fn confirmed_write_requires_evidence() {
        assert!(
            recover_reconcile_run(
                id(1),
                &write_run(1, false, Some(FileOutcome::Confirmed), true)
            )
            .is_err()
        );
        let run = recover_reconcile_run(
            id(1),
            &write_run(1, true, Some(FileOutcome::Confirmed), true),
        )
        .unwrap();
        assert_eq!(
            run.run().state(),
            RunRecoveryState::Sealed(RunEnd::Completed)
        );
    }

    #[test]
    fn unconfirmed_writes_do_not_require_evidence_or_permit_retry() {
        for outcome in [
            None,
            Some(FileOutcome::Unknown),
            Some(FileOutcome::Confirmed),
        ] {
            let run = recover_reconcile_run(id(1), &write_run(1, true, outcome, false)).unwrap();
            assert!(!run.run().permits_new_run());
        }
        let run = recover_reconcile_run(id(1), &write_run(1, false, None, false)).unwrap();
        assert_eq!(
            run.compare(1, observation()),
            EvidenceComparison::NoEvidence
        );
    }

    #[test]
    fn rejects_wrong_version_id_duplicate_and_misplaced_evidence() {
        let bytes = write_run(1, true, None, false);
        assert!(recover_reconcile_run(id(2), &bytes).is_err());
        assert!(recover_reconcile_run(id(1), &id(1).header()).is_err());
        let evidence = publication_evidence(1, observation()).unwrap();
        let mut duplicate = bytes.clone();
        duplicate.extend_from_slice(&evidence);
        assert!(recover_reconcile_run(id(1), &duplicate).is_err());
        let mut read = reconcile_header(id(1));
        read.extend_from_slice(
            &FileJournal::default()
                .begin(FileOperation::Read)
                .unwrap()
                .encode(),
        );
        read.extend_from_slice(&evidence);
        assert!(recover_reconcile_run(id(1), &read).is_err());
        let mut wrong = write_run(1, false, None, false);
        wrong.extend_from_slice(&publication_evidence(2, observation()).unwrap());
        assert!(recover_reconcile_run(id(1), &wrong).is_err());
    }

    #[test]
    fn validates_evidence_size_ids_and_truncation() {
        assert!(ResourceObservation::new(7, 0, 13, 4).is_none());
        assert!(ResourceObservation::new(7, 12, 12, 4).is_none());
        assert!(publication_evidence(0, observation()).is_err());
        let large = ResourceObservation::new(7, 12, 13, MAX_POC_FILE_BYTES as u64 + 1).unwrap();
        assert!(publication_evidence(1, large).is_err());
        let bytes = write_run(1, true, None, false);
        for cut in 1..EVIDENCE_BYTES {
            assert!(recover_reconcile_run(id(1), &bytes[..bytes.len() - cut]).is_err());
        }
        let mut reserved = bytes;
        reserved[reconcile_header(id(1)).len() + EVENT_BYTES + 5] = 1;
        assert!(recover_reconcile_run(id(1), &reserved).is_err());
    }

    #[test]
    fn reports_full_or_blocked_history_without_authorizing_replay() {
        let build = |n| {
            recover_reconcile_run(
                id(n),
                &write_run(n, true, Some(FileOutcome::Confirmed), true),
            )
            .unwrap()
        };
        assert_eq!(history_status(&[]), Ok(HistoryStatus::Available));
        let mut runs: Vec<_> = (1..=MAX_RETAINED_RUNS as u32).map(build).collect();
        assert_eq!(history_status(&runs), Ok(HistoryStatus::Full));
        runs.pop();
        let n = MAX_RETAINED_RUNS as u32;
        runs.push(recover_reconcile_run(id(n), &write_run(n, true, None, false)).unwrap());
        assert_eq!(history_status(&runs), Ok(HistoryStatus::NeedsReview));
        assert_eq!(history_status(&runs[1..]), Err(JournalError::Invalid));
        let mut impossible =
            vec![recover_reconcile_run(id(1), &write_run(1, true, None, false)).unwrap()];
        impossible.push(build(2));
        assert_eq!(history_status(&impossible), Err(JournalError::Invalid));
    }

    #[test]
    fn maximum_evidence_run_is_bounded() {
        let mut bytes = reconcile_header(id(1));
        let mut journal = FileJournal::default();
        for effect in 1..=MAX_JOURNAL_RECORDS as u32 {
            bytes.extend_from_slice(&journal.begin(FileOperation::WriteNew).unwrap().encode());
            bytes.extend_from_slice(&publication_evidence(effect, observation()).unwrap());
            bytes.extend_from_slice(
                &journal
                    .finish(effect, FileOutcome::Confirmed)
                    .unwrap()
                    .encode(),
            );
        }
        bytes.extend_from_slice(&seal_run(&journal, RunEnd::Completed).unwrap());
        assert_eq!(bytes.len(), MAX_RECONCILE_RUN_BYTES);
        assert!(
            recover_reconcile_run(id(1), &bytes)
                .unwrap()
                .run()
                .permits_new_run()
        );
        bytes.push(0);
        assert!(matches!(
            recover_reconcile_run(id(1), &bytes),
            Err(JournalError::Limit)
        ));
    }

    fn archive_binding() -> ProjectBinding {
        use crate::file_project::DirectoryIdentity;
        ProjectBinding::new(
            DirectoryIdentity::new(7, 1).unwrap(),
            DirectoryIdentity::new(7, 2).unwrap(),
            DirectoryIdentity::new(7, 3).unwrap(),
        )
        .unwrap()
    }

    fn sealed_batch(batch: usize) -> Vec<Vec<u8>> {
        ((batch - 1) * MAX_RETAINED_RUNS + 1..=batch * MAX_RETAINED_RUNS)
            .map(|n| write_run(n as u32, true, Some(FileOutcome::Confirmed), true))
            .collect()
    }

    #[test]
    fn archive_is_canonical_bound_and_limited_to_exact_complete_batches() {
        let binding = archive_binding();
        let first = sealed_batch(1);
        let second = sealed_batch(2);
        let archive = archive_batch_bytes(binding, 1, &first).unwrap();
        assert!(archive.starts_with(&binding.encode()));
        assert!(archive.ends_with(ARCHIVE_END));
        assert!(archive.len() <= MAX_ARCHIVE_BYTES);
        assert_eq!(archive_batch_bytes(binding, 1, &first).unwrap(), archive);
        assert_ne!(archive_batch_bytes(binding, 2, &second).unwrap(), archive);
        assert!(archive_batch_bytes(binding, 1, &second).is_err());
        assert!(archive_batch_bytes(binding, 1, &first[..15]).is_err());
        assert!(archive_batch_bytes(binding, 0, &first).is_err());
        assert!(archive_batch_bytes(binding, MAX_ARCHIVE_BATCHES + 1, &first).is_err());
    }

    #[test]
    fn archive_refuses_unsealed_unknown_or_reordered_records() {
        let mut batch = sealed_batch(1);
        batch.swap(0, 1);
        assert!(archive_batch_bytes(archive_binding(), 1, &batch).is_err());
        batch.swap(0, 1);
        for outcome in [
            None,
            Some(FileOutcome::Unknown),
            Some(FileOutcome::Confirmed),
        ] {
            batch[15] = write_run(16, true, outcome, false);
            assert!(archive_batch_bytes(archive_binding(), 1, &batch).is_err());
        }
    }

    #[test]
    fn archive_counts_only_valid_sealed_prefix_and_preserves_global_ids() {
        let build = |n| {
            recover_reconcile_run(
                id(n),
                &write_run(n, true, Some(FileOutcome::Confirmed), true),
            )
            .unwrap()
        };
        let mut runs: Vec<_> = (1..=16).map(build).collect();
        assert_eq!(
            history_status_with_archives(&runs, 1),
            Ok(HistoryStatus::Available)
        );
        assert!(history_status_with_archives(&runs, 2).is_err());
        runs.push(build(17));
        assert_eq!(
            history_status_with_archives(&runs, 1),
            Ok(HistoryStatus::Available)
        );
        assert!(history_status_with_archives(&runs, 0).is_err());
        runs[15] = recover_reconcile_run(id(16), &write_run(16, true, None, false)).unwrap();
        assert!(history_status_with_archives(&runs, 1).is_err());
        runs.pop();
        assert!(history_status_with_archives(&runs, 1).is_err());
        assert_eq!(
            history_status_with_archives(&runs, 0),
            Ok(HistoryStatus::NeedsReview)
        );
    }
}
