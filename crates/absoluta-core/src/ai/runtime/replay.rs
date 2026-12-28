//! Exact, versioned request replay for synthetic test data.
//! Match the full ordered request, not a hash, position alone or fuzzy text.

use super::{
    AiProvider, CLASSIFY, FixtureStep, Limits, MAX_FIXTURE_BYTES, MAX_FIXTURE_STEPS,
    ProviderFailure, Request, private,
};
use crate::ai::category_valid;
use std::collections::VecDeque;

pub const REPLAY_VERSION: i64 = 1;

pub struct ReplayStep {
    pub text: String,
    pub categories: Vec<String>,
    pub outcome: FixtureStep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplayConfigError {
    Version,
    Intent,
    Limit,
    InvalidRequest,
    InvalidOutcome,
}

pub struct ReplayProvider {
    steps: VecDeque<ReplayStep>,
    consumed: usize,
    missing: bool,
    mismatched: bool,
}

impl ReplayProvider {
    pub fn new(
        version: i64,
        intent: &str,
        steps: Vec<ReplayStep>,
    ) -> Result<Self, ReplayConfigError> {
        if version != REPLAY_VERSION {
            return Err(ReplayConfigError::Version);
        }
        if intent != CLASSIFY.id {
            return Err(ReplayConfigError::Intent);
        }
        let ceilings = Limits::default();
        if steps.len() > MAX_FIXTURE_STEPS {
            return Err(ReplayConfigError::Limit);
        }
        let mut request_bytes = 0usize;
        let mut reply_bytes = 0usize;
        for step in &steps {
            if step.text.trim().is_empty()
                || step.text.len() > ceilings.max_text_bytes
                || !(1..=CLASSIFY.max_categories).contains(&step.categories.len())
                || step.categories.iter().enumerate().any(|(i, category)| {
                    !category_valid(category) || step.categories[..i].contains(category)
                })
            {
                return Err(ReplayConfigError::InvalidRequest);
            }
            request_bytes = request_bytes.saturating_add(
                CLASSIFY.id.len()
                    + step.text.len()
                    + step.categories.iter().map(String::len).sum::<usize>(),
            );
            match &step.outcome {
                FixtureStep::Reply(bytes) => {
                    reply_bytes = reply_bytes.saturating_add(bytes.len());
                }
                FixtureStep::Fail(
                    ProviderFailure::Denied
                    | ProviderFailure::Unavailable
                    | ProviderFailure::Timeout
                    | ProviderFailure::Cancelled,
                ) => {}
                // These states describe the replay matcher itself, not
                // an intentional response to a matched synthetic request.
                FixtureStep::Fail(_) => return Err(ReplayConfigError::InvalidOutcome),
            }
        }
        if request_bytes > ceilings.input_bytes || reply_bytes > MAX_FIXTURE_BYTES {
            return Err(ReplayConfigError::Limit);
        }
        Ok(Self {
            steps: steps.into(),
            consumed: 0,
            missing: false,
            mismatched: false,
        })
    }

    pub fn consumed(&self) -> usize {
        self.consumed
    }
    pub fn remaining(&self) -> usize {
        self.steps.len()
    }
    pub fn missing(&self) -> bool {
        self.missing
    }
    pub fn mismatched(&self) -> bool {
        self.mismatched
    }
}

impl private::Sealed for ReplayProvider {}

impl AiProvider for ReplayProvider {
    fn invoke(&mut self, request: Request<'_>) -> Result<Vec<u8>, ProviderFailure> {
        // No resynchronization, fall-through or automatic retry.
        if self.missing {
            return Err(ProviderFailure::FixtureExhausted);
        }
        if self.mismatched {
            return Err(ProviderFailure::FixtureMismatch);
        }
        let Some(next) = self.steps.front() else {
            self.missing = true;
            return Err(ProviderFailure::FixtureExhausted);
        };
        if request.intent != CLASSIFY.id
            || request.text != next.text.as_str()
            || request.categories != next.categories.as_slice()
        {
            self.mismatched = true;
            return Err(ProviderFailure::FixtureMismatch);
        }
        let step = self
            .steps
            .pop_front()
            .ok_or(ProviderFailure::FixtureExhausted)?;
        self.consumed += 1;
        match step.outcome {
            FixtureStep::Reply(bytes) => Ok(bytes),
            FixtureStep::Fail(kind) => Err(kind),
        }
    }
}
