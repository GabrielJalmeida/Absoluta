//! Experimental, bounded file-effect journal model. No I/O or authority.
//! IDs are local to one journal and do not identify a resource or a run.
use crate::file_scope::FileOperation;

pub const JOURNAL_HEADER: &[u8] = b"ABS-FS-JOURNAL-POC-1\n";
pub const EVENT_BYTES: usize = 6;
pub const MAX_JOURNAL_RECORDS: usize = 128;
pub const MAX_JOURNAL_BYTES: usize = JOURNAL_HEADER.len() + MAX_JOURNAL_RECORDS * 2 * EVENT_BYTES;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileOutcome {
    Denied,
    FailedKnown,
    Confirmed,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileEvent {
    Begin {
        id: u32,
        operation: FileOperation,
    },
    Finish {
        id: u32,
        operation: FileOperation,
        outcome: FileOutcome,
    },
}

impl FileEvent {
    pub fn encode(self) -> [u8; EVENT_BYTES] {
        let (id, operation, phase) = match self {
            Self::Begin { id, operation } => (id, operation, 0),
            Self::Finish {
                id,
                operation,
                outcome,
            } => {
                let phase = match outcome {
                    FileOutcome::Denied => 1,
                    FileOutcome::FailedKnown => 2,
                    FileOutcome::Confirmed => 3,
                    FileOutcome::Unknown => 4,
                };
                (id, operation, phase)
            }
        };
        let op = match operation {
            FileOperation::Read => 0,
            FileOperation::WriteNew => 1,
        };
        let [a, b, c, d] = id.to_le_bytes();
        [a, b, c, d, op, phase]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileRecord {
    pub id: u32,
    pub operation: FileOperation,
    /// None: begun, not conclusively finished.
    pub outcome: Option<FileOutcome>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JournalError {
    Limit,
    Pending,
    Uncertain,
    Invalid,
}

#[derive(Debug)]
pub struct FileJournal {
    records: Vec<FileRecord>,
    limit: usize,
}

impl Default for FileJournal {
    fn default() -> Self {
        Self::with_limit(MAX_JOURNAL_RECORDS)
    }
}

impl FileJournal {
    pub fn with_limit(limit: usize) -> Self {
        Self {
            records: Vec::new(),
            limit: limit.min(MAX_JOURNAL_RECORDS),
        }
    }

    pub fn records(&self) -> &[FileRecord] {
        &self.records
    }

    /// One in-flight effect, with before/after capacity accounted for by a
    /// single record. A recovered incomplete effect must not be replayed.
    pub fn begin(&mut self, operation: FileOperation) -> Result<FileEvent, JournalError> {
        if let Some(last) = self.records.last() {
            match last.outcome {
                None => return Err(JournalError::Pending),
                Some(FileOutcome::Unknown) => return Err(JournalError::Uncertain),
                Some(_) => {}
            }
        }
        if self.records.len() >= self.limit {
            return Err(JournalError::Limit);
        }
        let id = u32::try_from(self.records.len() + 1).map_err(|_| JournalError::Limit)?;
        self.records.push(FileRecord {
            id,
            operation,
            outcome: None,
        });
        Ok(FileEvent::Begin { id, operation })
    }

    pub fn finish(&mut self, id: u32, outcome: FileOutcome) -> Result<FileEvent, JournalError> {
        let last = self.records.last_mut().ok_or(JournalError::Invalid)?;
        if last.id != id || last.outcome.is_some() {
            return Err(JournalError::Invalid);
        }
        last.outcome = Some(outcome);
        Ok(FileEvent::Finish {
            id,
            operation: last.operation,
            outcome,
        })
    }

    /// Parse only a bounded, versioned, complete byte sequence. A pending
    /// record remains pending on recovery; malformed/truncated input fails.
    /// Structural validation is not a signature, checksum or proof of I/O.
    pub fn recover(bytes: &[u8]) -> Result<Self, JournalError> {
        if bytes.len() > MAX_JOURNAL_BYTES {
            return Err(JournalError::Limit);
        }
        let bytes = bytes
            .strip_prefix(JOURNAL_HEADER)
            .ok_or(JournalError::Invalid)?;
        let mut journal = Self::default();
        let (frames, remainder) = bytes.as_chunks::<EVENT_BYTES>();
        for frame in frames {
            let id = u32::from_le_bytes([frame[0], frame[1], frame[2], frame[3]]);
            let operation = match frame[4] {
                0 => FileOperation::Read,
                1 => FileOperation::WriteNew,
                _ => return Err(JournalError::Invalid),
            };
            let expected = if frame[5] == 0 {
                journal.begin(operation)?
            } else {
                let outcome = match frame[5] {
                    1 => FileOutcome::Denied,
                    2 => FileOutcome::FailedKnown,
                    3 => FileOutcome::Confirmed,
                    4 => FileOutcome::Unknown,
                    _ => return Err(JournalError::Invalid),
                };
                journal.finish(id, outcome)?
            };
            if expected.encode() != *frame {
                return Err(JournalError::Invalid);
            }
        }
        if !remainder.is_empty() {
            return Err(JournalError::Invalid);
        }
        Ok(journal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encoded(events: &[FileEvent]) -> Vec<u8> {
        let mut bytes = JOURNAL_HEADER.to_vec();
        for event in events {
            bytes.extend_from_slice(&event.encode());
        }
        bytes
    }

    #[test]
    fn records_correlation_and_known_outcomes_without_payloads() {
        let mut journal = FileJournal::default();
        for (index, outcome) in [
            FileOutcome::Denied,
            FileOutcome::FailedKnown,
            FileOutcome::Confirmed,
        ]
        .into_iter()
        .enumerate()
        {
            let id = u32::try_from(index + 1).unwrap();
            assert_eq!(
                journal.begin(FileOperation::WriteNew),
                Ok(FileEvent::Begin {
                    id,
                    operation: FileOperation::WriteNew
                })
            );
            assert_eq!(
                journal.finish(id, outcome),
                Ok(FileEvent::Finish {
                    id,
                    operation: FileOperation::WriteNew,
                    outcome
                })
            );
        }
        assert_eq!(journal.records().len(), 3);
    }

    #[test]
    fn only_one_inflight_effect_and_matching_completion() {
        let mut journal = FileJournal::default();
        journal.begin(FileOperation::Read).unwrap();
        assert_eq!(
            journal.begin(FileOperation::WriteNew),
            Err(JournalError::Pending)
        );
        assert_eq!(
            journal.finish(9, FileOutcome::Confirmed),
            Err(JournalError::Invalid)
        );
        assert_eq!(journal.records()[0].outcome, None);
        journal.finish(1, FileOutcome::Confirmed).unwrap();
        assert_eq!(
            journal.finish(1, FileOutcome::Denied),
            Err(JournalError::Invalid)
        );
        assert!(journal.begin(FileOperation::WriteNew).is_ok());
    }

    #[test]
    fn unknown_outcome_blocks_further_effects() {
        let mut journal = FileJournal::default();
        journal.begin(FileOperation::WriteNew).unwrap();
        journal.finish(1, FileOutcome::Unknown).unwrap();
        assert_eq!(
            journal.begin(FileOperation::Read),
            Err(JournalError::Uncertain)
        );
        assert_eq!(
            journal.begin(FileOperation::WriteNew),
            Err(JournalError::Uncertain)
        );
    }

    #[test]
    fn clamps_limit_and_finishes_last_admitted_record() {
        let mut journal = FileJournal::with_limit(1);
        journal.begin(FileOperation::Read).unwrap();
        journal.finish(1, FileOutcome::Denied).unwrap();
        assert_eq!(journal.begin(FileOperation::Read), Err(JournalError::Limit));
        assert_eq!(
            FileJournal::with_limit(0).begin(FileOperation::Read),
            Err(JournalError::Limit)
        );
        let mut maximum = FileJournal::with_limit(usize::MAX);
        for id in 1..=MAX_JOURNAL_RECORDS {
            maximum.begin(FileOperation::Read).unwrap();
            maximum
                .finish(u32::try_from(id).unwrap(), FileOutcome::Confirmed)
                .unwrap();
        }
        assert_eq!(maximum.begin(FileOperation::Read), Err(JournalError::Limit));
    }

    #[test]
    fn recovered_known_outcomes_keep_local_sequence() {
        let mut journal = FileJournal::default();
        let begin = journal.begin(FileOperation::Read).unwrap();
        let end = journal.finish(1, FileOutcome::Confirmed).unwrap();
        let mut recovered = FileJournal::recover(&encoded(&[begin, end])).unwrap();
        assert_eq!(recovered.records(), journal.records());
        assert_eq!(
            recovered.begin(FileOperation::WriteNew),
            Ok(FileEvent::Begin {
                id: 2,
                operation: FileOperation::WriteNew
            })
        );
    }

    #[test]
    fn recovered_pending_and_unknown_are_not_replayed() {
        let mut journal = FileJournal::default();
        let begin = journal.begin(FileOperation::WriteNew).unwrap();
        let mut pending = FileJournal::recover(&encoded(&[begin])).unwrap();
        assert_eq!(
            pending.begin(FileOperation::Read),
            Err(JournalError::Pending)
        );
        let outcome = journal.finish(1, FileOutcome::Unknown).unwrap();
        let mut unknown = FileJournal::recover(&encoded(&[begin, outcome])).unwrap();
        assert_eq!(
            unknown.begin(FileOperation::Read),
            Err(JournalError::Uncertain)
        );
    }

    #[test]
    fn rejects_wrong_header_truncated_oversized_and_unknown_tags() {
        assert!(matches!(
            FileJournal::recover(b"bad"),
            Err(JournalError::Invalid)
        ));
        assert!(matches!(
            FileJournal::recover(&vec![0; MAX_JOURNAL_BYTES + 1]),
            Err(JournalError::Limit)
        ));
        let begin = FileEvent::Begin {
            id: 1,
            operation: FileOperation::Read,
        };
        let mut bytes = encoded(&[begin]);
        bytes.pop();
        assert!(matches!(
            FileJournal::recover(&bytes),
            Err(JournalError::Invalid)
        ));
        let mut bytes = encoded(&[begin]);
        let last = bytes.len() - 1;
        bytes[last] = 9;
        assert!(matches!(
            FileJournal::recover(&bytes),
            Err(JournalError::Invalid)
        ));
    }

    #[test]
    fn rejects_out_of_order_and_mismatched_operations() {
        let begin = FileEvent::Begin {
            id: 1,
            operation: FileOperation::Read,
        };
        let wrong_id = FileEvent::Begin {
            id: 2,
            operation: FileOperation::Read,
        };
        let wrong_op = FileEvent::Finish {
            id: 1,
            operation: FileOperation::WriteNew,
            outcome: FileOutcome::Confirmed,
        };
        let complete = FileEvent::Finish {
            id: 1,
            operation: FileOperation::Read,
            outcome: FileOutcome::Confirmed,
        };
        assert!(matches!(
            FileJournal::recover(&encoded(&[wrong_id])),
            Err(JournalError::Invalid)
        ));
        assert!(matches!(
            FileJournal::recover(&encoded(&[begin, wrong_op])),
            Err(JournalError::Invalid)
        ));
        assert!(matches!(
            FileJournal::recover(&encoded(&[complete])),
            Err(JournalError::Invalid)
        ));
        assert!(matches!(
            FileJournal::recover(&encoded(&[begin, complete, complete])),
            Err(JournalError::Invalid)
        ));
        assert!(matches!(
            FileJournal::recover(&encoded(&[begin, wrong_id])),
            Err(JournalError::Pending)
        ));
    }
}
