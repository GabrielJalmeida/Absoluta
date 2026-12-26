//! Experimental pure accounting for bounded filesystem read attempts.
//! No I/O, permission, policy parsing, memory limit, or deadline is provided.
//! These limits are for the fixture adapter POC; not a public CLI contract.

pub const MAX_POC_FILE_BYTES: usize = 1024 * 1024;
pub const MAX_POC_TOTAL_READ_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_POC_READ_ATTEMPTS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileReadLimits {
    pub max_file_bytes: usize,
    pub max_total_read_bytes: usize,
    pub max_attempts: usize,
}

impl Default for FileReadLimits {
    fn default() -> Self {
        Self {
            max_file_bytes: MAX_POC_FILE_BYTES,
            max_total_read_bytes: MAX_POC_TOTAL_READ_BYTES,
            max_attempts: MAX_POC_READ_ATTEMPTS,
        }
    }
}

impl FileReadLimits {
    /// A ceiling can only lower a requested amount.
    pub fn restricted_by(self, ceiling: Self) -> Self {
        Self {
            max_file_bytes: self.max_file_bytes.min(ceiling.max_file_bytes),
            max_total_read_bytes: self.max_total_read_bytes.min(ceiling.max_total_read_bytes),
            max_attempts: self.max_attempts.min(ceiling.max_attempts),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadBudgetError {
    AttemptsExhausted,
    BytesExhausted,
    FileTooLarge,
    InvalidReadReport,
}

/// One session's non-replenishable budget. All counts are per session.
/// Bytes are those reported to the adapter by Read (including overflow
/// probes), not actual disk traffic, file size advertised by metadata,
/// or bytes subsequently returned to a program.
#[derive(Debug)]
pub struct FileReadBudget {
    max_file_bytes: usize,
    remaining_bytes: usize,
    remaining_attempts: usize,
}

impl FileReadBudget {
    pub fn new(limits: FileReadLimits) -> Self {
        let limits = limits.restricted_by(FileReadLimits::default());
        Self {
            max_file_bytes: limits.max_file_bytes,
            remaining_bytes: limits.max_total_read_bytes,
            remaining_attempts: limits.max_attempts,
        }
    }

    pub fn remaining_bytes(&self) -> usize {
        self.remaining_bytes
    }

    pub fn remaining_attempts(&self) -> usize {
        self.remaining_attempts
    }

    /// Charge each request before examining the target, including invalid,
    /// denied, missing and failed requests. Reserve capacity for an extra
    /// byte to verify EOF; never exceed the total byte budget to do so.
    /// With zero total bytes remaining even an empty file is denied.
    /// Dropping a lease never refunds attempts or bytes already observed.
    pub fn begin(&mut self, requested: usize) -> Result<ReadAttempt<'_>, ReadBudgetError> {
        self.remaining_attempts = self
            .remaining_attempts
            .checked_sub(1)
            .ok_or(ReadBudgetError::AttemptsExhausted)?;
        let available_payload = self
            .remaining_bytes
            .checked_sub(1)
            .ok_or(ReadBudgetError::BytesExhausted)?;
        let payload_limit = requested.min(self.max_file_bytes).min(available_payload);
        Ok(ReadAttempt {
            budget: self,
            payload_limit,
            payload_bytes: 0,
            stopped: false,
        })
    }
}

/// Exclusive, single-attempt accounting: the caller asks for the next
/// allowed buffer length, performs at most that read, and reports the
/// returned count before retaining bytes. No simultaneous leases.
#[derive(Debug)]
pub struct ReadAttempt<'a> {
    budget: &'a mut FileReadBudget,
    payload_limit: usize,
    payload_bytes: usize,
    stopped: bool,
}

impl ReadAttempt<'_> {
    pub fn payload_limit(&self) -> usize {
        self.payload_limit
    }

    pub fn next_capacity(&self, buffer_len: usize) -> usize {
        if self.stopped {
            return 0;
        }
        (self.payload_limit - self.payload_bytes + 1)
            .min(self.budget.remaining_bytes)
            .min(buffer_len)
    }

    /// Record every successful Read call, including EOF and the overflow
    /// probe. A broken adapter report poisons the byte budget instead of
    /// trusting the reported count. Error/EOF terminate this lease.
    pub fn record_read(&mut self, count: usize, buffer_len: usize) -> Result<(), ReadBudgetError> {
        let allowed = self.next_capacity(buffer_len);
        if allowed == 0 || count > allowed {
            self.budget.remaining_bytes = 0;
            self.stopped = true;
            return Err(ReadBudgetError::InvalidReadReport);
        }
        self.budget.remaining_bytes -= count;
        if count == 0 {
            self.stopped = true;
            return Ok(());
        }
        if count > self.payload_limit - self.payload_bytes {
            self.stopped = true;
            return Err(ReadBudgetError::FileTooLarge);
        }
        self.payload_bytes += count;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn budget(file: usize, total: usize, attempts: usize) -> FileReadBudget {
        FileReadBudget::new(FileReadLimits {
            max_file_bytes: file,
            max_total_read_bytes: total,
            max_attempts: attempts,
        })
    }

    #[test]
    fn ceilings_are_restrictive_and_absolute_limits_are_clamped() {
        let large = FileReadLimits {
            max_file_bytes: usize::MAX,
            max_total_read_bytes: usize::MAX,
            max_attempts: usize::MAX,
        };
        let policy = FileReadLimits {
            max_file_bytes: 3,
            max_total_read_bytes: 99,
            max_attempts: 1,
        };
        let mut state = FileReadBudget::new(large.restricted_by(policy));
        assert_eq!(state.remaining_bytes(), 99);
        assert_eq!(state.remaining_attempts(), 1);
        assert_eq!(state.begin(usize::MAX).unwrap().payload_limit(), 3);
        let mut bounded = FileReadBudget::new(large);
        assert_eq!(bounded.remaining_bytes(), MAX_POC_TOTAL_READ_BYTES);
        assert_eq!(bounded.remaining_attempts(), MAX_POC_READ_ATTEMPTS);
        assert_eq!(
            bounded.begin(usize::MAX).unwrap().payload_limit(),
            MAX_POC_FILE_BYTES
        );
    }

    #[test]
    fn charges_attempts_even_if_no_bytes_are_read() {
        let mut state = budget(5, 10, 2);
        assert!(state.begin(5).is_ok());
        assert!(state.begin(5).is_ok());
        assert_eq!(state.remaining_bytes(), 10);
        assert_eq!(state.remaining_attempts(), 0);
        assert!(matches!(
            state.begin(5),
            Err(ReadBudgetError::AttemptsExhausted)
        ));
    }

    #[test]
    fn zero_remaining_bytes_denies_even_an_empty_attempt() {
        let mut state = budget(0, 0, 2);
        assert!(matches!(
            state.begin(0),
            Err(ReadBudgetError::BytesExhausted)
        ));
        assert_eq!(state.remaining_attempts(), 1);
        assert_eq!(state.remaining_bytes(), 0);
    }

    #[test]
    fn reserves_probe_headroom_without_charging_an_eof() {
        let mut state = budget(20, 4, 3);
        {
            let mut read = state.begin(20).unwrap();
            assert_eq!(read.payload_limit(), 3);
            assert_eq!(read.next_capacity(8192), 4);
            read.record_read(3, 4).unwrap();
            assert_eq!(read.next_capacity(8192), 1);
            read.record_read(0, 1).unwrap();
            assert_eq!(read.next_capacity(8192), 0);
        }
        assert_eq!(state.remaining_bytes(), 1);
        let mut empty = state.begin(20).unwrap();
        assert_eq!(empty.payload_limit(), 0);
        empty.record_read(0, 1).unwrap();
        assert_eq!(state.remaining_bytes(), 1);
    }

    #[test]
    fn overflow_probe_is_charged_and_cannot_be_retried() {
        let mut state = budget(20, 4, 3);
        {
            let mut read = state.begin(20).unwrap();
            read.record_read(3, 4).unwrap();
            assert_eq!(read.record_read(1, 1), Err(ReadBudgetError::FileTooLarge));
            assert_eq!(read.next_capacity(8192), 0);
        }
        assert_eq!(state.remaining_bytes(), 0);
        assert!(matches!(
            state.begin(1),
            Err(ReadBudgetError::BytesExhausted)
        ));
    }

    #[test]
    fn per_file_limit_and_actual_cumulative_bytes_are_independent() {
        let mut state = budget(2, 9, 5);
        for _ in 0..2 {
            let mut read = state.begin(10).unwrap();
            assert_eq!(read.payload_limit(), 2);
            read.record_read(1, 3).unwrap();
            read.record_read(1, 2).unwrap();
            read.record_read(0, 1).unwrap();
        }
        assert_eq!(state.remaining_bytes(), 5);
        assert_eq!(state.remaining_attempts(), 3);
    }

    #[test]
    fn dropping_after_partial_read_does_not_refund_reported_bytes() {
        let mut state = budget(5, 10, 2);
        {
            let mut read = state.begin(5).unwrap();
            read.record_read(2, 6).unwrap();
        }
        assert_eq!(state.remaining_bytes(), 8);
        assert_eq!(state.remaining_attempts(), 1);
    }

    #[test]
    fn invalid_adapter_count_fails_closed_without_arithmetic_wrap() {
        let mut state = budget(5, 10, 2);
        {
            let mut read = state.begin(5).unwrap();
            assert_eq!(
                read.record_read(usize::MAX, 6),
                Err(ReadBudgetError::InvalidReadReport)
            );
            assert_eq!(read.next_capacity(8192), 0);
        }
        assert_eq!(state.remaining_bytes(), 0);
        assert!(matches!(
            state.begin(1),
            Err(ReadBudgetError::BytesExhausted)
        ));
    }
}
