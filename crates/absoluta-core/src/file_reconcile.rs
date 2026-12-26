//! Experimental read-only recovery of a bound run with publication evidence.
//! IDs and sizes are observations, not authentication, historical proof,
//! authority, payload verification or permission to retry.
use crate::file_budget::MAX_POC_FILE_BYTES;
use crate::file_journal::{EVENT_BYTES, FileOutcome, JournalError, MAX_JOURNAL_RECORDS};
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

pub const MAX_RETAINED_RUNS: usize = 16;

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
    if runs.len() > MAX_RETAINED_RUNS {
        return Err(JournalError::Limit);
    }
    let mut blocked = false;
    for (index, item) in runs.iter().enumerate() {
        if blocked || item.run().id().get() as usize != index + 1 {
            return Err(JournalError::Invalid);
        }
        blocked = !item.run().permits_new_run();
    }
    Ok(if blocked {
        HistoryStatus::NeedsReview
    } else if runs.len() == MAX_RETAINED_RUNS {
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
}
