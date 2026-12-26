//! Bounded, pure run envelope for the experimental file-effect journal.
//! No OS I/O, authentication, resource identity or authorization.
//! A recovered run is read-only: never append a missing finish or seal.
use crate::file_journal::{
    EVENT_BYTES, FileJournal, FileOutcome, FileRecord, JOURNAL_HEADER, JournalError,
    MAX_JOURNAL_RECORDS,
};

pub const RUN_HEADER: &[u8] = b"ABS-FS-RUN-POC-2\n";
const RUN_ID_BYTES: usize = 4;
const SEAL_TAG: u8 = 255;
pub const MAX_RUN_JOURNAL_BYTES: usize =
    RUN_HEADER.len() + RUN_ID_BYTES + (MAX_JOURNAL_RECORDS * 2 + 1) * EVENT_BYTES;

/// Identifier local to a single trusted store. Not a global identifier,
/// source hash, name, credential or permission token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunId(u32);

impl RunId {
    pub fn new(id: u32) -> Option<Self> {
        (id != 0).then_some(Self(id))
    }

    pub fn get(self) -> u32 {
        self.0
    }

    pub fn header(self) -> Vec<u8> {
        let mut bytes = RUN_HEADER.to_vec();
        bytes.extend_from_slice(&self.0.to_le_bytes());
        bytes
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunEnd {
    Completed,
    Stopped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunRecoveryState {
    Sealed(RunEnd),
    Interrupted,
    Uncertain,
}

#[derive(Debug)]
pub struct RecoveredRun {
    id: RunId,
    state: RunRecoveryState,
    records: Vec<FileRecord>,
}

impl RecoveredRun {
    pub fn id(&self) -> RunId {
        self.id
    }

    pub fn state(&self) -> RunRecoveryState {
        self.state
    }

    pub fn records(&self) -> &[FileRecord] {
        &self.records
    }

    /// Only a terminal seal with conclusive file outcomes allows the
    /// trusted store to consider a separate new run. Never resume this one.
    pub fn permits_new_run(&self) -> bool {
        matches!(self.state, RunRecoveryState::Sealed(_))
    }
}

/// Seal a live run only after its interpreter has stopped, and after all
/// recorded effects have known outcomes. Storage must append and sync it.
/// The record count binds the seal to the complete event sequence length;
/// it is not a checksum or a signature.
pub fn seal_run(journal: &FileJournal, end: RunEnd) -> Result<[u8; EVENT_BYTES], JournalError> {
    if let Some(last) = journal.records().last() {
        match last.outcome {
            None => return Err(JournalError::Pending),
            Some(FileOutcome::Unknown) => return Err(JournalError::Uncertain),
            _ => {}
        }
    }
    // A normally completed interpreter cannot have returned a file error.
    if end == RunEnd::Completed
        && journal
            .records()
            .iter()
            .any(|record| record.outcome != Some(FileOutcome::Confirmed))
    {
        return Err(JournalError::Invalid);
    }
    let count = u32::try_from(journal.records().len()).map_err(|_| JournalError::Limit)?;
    let [a, b, c, d] = count.to_le_bytes();
    let tag = match end {
        RunEnd::Completed => 1,
        RunEnd::Stopped => 2,
    };
    Ok([a, b, c, d, SEAL_TAG, tag])
}

/// Validate a bounded v2 run for the identifier selected by the trusted
/// store. Reject malformed/truncated frames and invalid terminal seals.
/// Even an all-confirmed journal without its seal is interrupted.
pub fn recover_run(expected: RunId, bytes: &[u8]) -> Result<RecoveredRun, JournalError> {
    if bytes.len() > MAX_RUN_JOURNAL_BYTES {
        return Err(JournalError::Limit);
    }
    let events = bytes
        .strip_prefix(expected.header().as_slice())
        .ok_or(JournalError::Invalid)?;
    let (frames, remainder) = events.as_chunks::<EVENT_BYTES>();
    if !remainder.is_empty() {
        return Err(JournalError::Invalid);
    }

    let mut model_bytes = JOURNAL_HEADER.to_vec();
    let mut seal = None;
    for (index, frame) in frames.iter().enumerate() {
        if frame[4] == SEAL_TAG {
            if index + 1 != frames.len() {
                return Err(JournalError::Invalid);
            }
            seal = Some(*frame);
        } else {
            model_bytes.extend_from_slice(frame);
        }
    }
    let journal = FileJournal::recover(&model_bytes)?;
    let state = if let Some(frame) = seal {
        let end = match frame[5] {
            1 => RunEnd::Completed,
            2 => RunEnd::Stopped,
            _ => return Err(JournalError::Invalid),
        };
        if seal_run(&journal, end)? != frame {
            return Err(JournalError::Invalid);
        }
        RunRecoveryState::Sealed(end)
    } else if journal
        .records()
        .last()
        .is_some_and(|record| record.outcome == Some(FileOutcome::Unknown))
    {
        RunRecoveryState::Uncertain
    } else {
        RunRecoveryState::Interrupted
    };
    Ok(RecoveredRun {
        id: expected,
        state,
        records: journal.records().to_vec(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::file_scope::FileOperation;

    fn id() -> RunId {
        RunId::new(1).unwrap()
    }

    fn make(outcome: Option<FileOutcome>, end: Option<RunEnd>) -> Vec<u8> {
        let mut bytes = id().header();
        let mut journal = FileJournal::default();
        bytes.extend_from_slice(&journal.begin(FileOperation::WriteNew).unwrap().encode());
        if let Some(outcome) = outcome {
            bytes.extend_from_slice(&journal.finish(1, outcome).unwrap().encode());
        }
        if let Some(end) = end {
            bytes.extend_from_slice(&seal_run(&journal, end).unwrap());
        }
        bytes
    }

    #[test]
    fn run_ids_are_nonzero_and_bound_to_the_header() {
        assert!(RunId::new(0).is_none());
        assert_eq!(id().get(), 1);
        let bytes = make(Some(FileOutcome::Confirmed), Some(RunEnd::Completed));
        assert!(matches!(
            recover_run(RunId::new(2).unwrap(), &bytes),
            Err(JournalError::Invalid)
        ));
        assert_eq!(recover_run(id(), &bytes).unwrap().id(), id());
    }

    #[test]
    fn unsealed_runs_never_admit_a_new_run() {
        for bytes in [
            id().header(),
            make(None, None),
            make(Some(FileOutcome::Confirmed), None),
            make(Some(FileOutcome::FailedKnown), None),
        ] {
            let recovered = recover_run(id(), &bytes).unwrap();
            assert_eq!(recovered.state(), RunRecoveryState::Interrupted);
            assert!(!recovered.permits_new_run());
        }
    }

    #[test]
    fn uncertain_and_pending_effects_cannot_be_sealed() {
        let recovered = recover_run(id(), &make(Some(FileOutcome::Unknown), None)).unwrap();
        assert_eq!(recovered.state(), RunRecoveryState::Uncertain);
        assert!(!recovered.permits_new_run());
        let mut journal = FileJournal::default();
        journal.begin(FileOperation::Read).unwrap();
        assert_eq!(
            seal_run(&journal, RunEnd::Stopped),
            Err(JournalError::Pending)
        );
        journal.finish(1, FileOutcome::Unknown).unwrap();
        assert_eq!(
            seal_run(&journal, RunEnd::Stopped),
            Err(JournalError::Uncertain)
        );
    }

    #[test]
    fn only_known_sealed_runs_allow_separate_new_runs() {
        for (outcome, end) in [
            (FileOutcome::Confirmed, RunEnd::Completed),
            (FileOutcome::FailedKnown, RunEnd::Stopped),
            (FileOutcome::Denied, RunEnd::Stopped),
        ] {
            let recovered = recover_run(id(), &make(Some(outcome), Some(end))).unwrap();
            assert_eq!(recovered.state(), RunRecoveryState::Sealed(end));
            assert!(recovered.permits_new_run());
            assert_eq!(recovered.records()[0].outcome, Some(outcome));
        }
        let mut journal = FileJournal::default();
        journal.begin(FileOperation::WriteNew).unwrap();
        journal.finish(1, FileOutcome::FailedKnown).unwrap();
        assert_eq!(
            seal_run(&journal, RunEnd::Completed),
            Err(JournalError::Invalid)
        );
    }

    #[test]
    fn rejects_torn_frames_wrong_counts_and_data_after_seal() {
        let full = make(Some(FileOutcome::Confirmed), Some(RunEnd::Completed));
        for cut in 1..EVENT_BYTES {
            assert!(recover_run(id(), &full[..full.len() - cut]).is_err());
        }
        assert!(
            !recover_run(id(), &full[..full.len() - EVENT_BYTES])
                .unwrap()
                .permits_new_run()
        );
        let mut wrong_count = full.clone();
        let offset = wrong_count.len() - EVENT_BYTES;
        wrong_count[offset] = 2;
        assert!(recover_run(id(), &wrong_count).is_err());
        let mut trailing = full.clone();
        trailing.extend_from_slice(&full[offset..]);
        assert!(recover_run(id(), &trailing).is_err());
        assert!(matches!(
            recover_run(id(), &vec![0; MAX_RUN_JOURNAL_BYTES + 1]),
            Err(JournalError::Limit)
        ));
    }

    #[test]
    fn maximum_run_can_be_sealed_without_exceeding_the_bound() {
        let mut bytes = id().header();
        let mut journal = FileJournal::default();
        for number in 1..=MAX_JOURNAL_RECORDS {
            bytes.extend_from_slice(&journal.begin(FileOperation::Read).unwrap().encode());
            bytes.extend_from_slice(
                &journal
                    .finish(u32::try_from(number).unwrap(), FileOutcome::Confirmed)
                    .unwrap()
                    .encode(),
            );
        }
        bytes.extend_from_slice(&seal_run(&journal, RunEnd::Completed).unwrap());
        assert_eq!(bytes.len(), MAX_RUN_JOURNAL_BYTES);
        let recovered = recover_run(id(), &bytes).unwrap();
        assert!(recovered.permits_new_run());
        assert_eq!(recovered.records().len(), MAX_JOURNAL_RECORDS);
    }
}
