//! Offline engine for classify@1. Installed providers are ordered
//! in-memory fixture and exact, versioned replay. No program, filesystem, network, clock or credentials.

use super::reply::{Reply, ReplyError, decode};
use super::{CLASSIFY, ClassifyOptions, derive_schema, options_valid};
use crate::table::{Cell, MAX_CELLS, MAX_ROWS, Schema, Table};
use std::collections::VecDeque;

#[cfg(feature = "experimental-files")]
mod live;
#[cfg(feature = "experimental-files")]
pub use live::{LiveSession, LiveTransport};

mod replay;
pub use replay::{REPLAY_VERSION, ReplayConfigError, ReplayProvider, ReplayStep};

const MAX_FIXTURE_STEPS: usize = 128;
const MAX_FIXTURE_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Authorization {
    Denied,
    FixtureOnly,
}

/// Logical budgets, never a claim about physical heap use or model tokens.
/// Every field may be narrowed, including to zero, but cannot exceed default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub calls: usize,
    pub input_bytes: usize,
    pub response_bytes: usize,
    pub max_text_bytes: usize,
    pub max_response_bytes: usize,
    pub materialized_bytes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            calls: 128,
            input_bytes: 512 * 1024,
            response_bytes: 128 * 1024,
            max_text_bytes: 8192,
            max_response_bytes: 1024,
            materialized_bytes: 8 * 1024 * 1024,
        }
    }
}

impl Limits {
    fn within_ceiling(self) -> bool {
        let max = Self::default();
        self.calls <= max.calls
            && self.input_bytes <= max.input_bytes
            && self.response_bytes <= max.response_bytes
            && self.max_text_bytes <= max.max_text_bytes
            && self.max_response_bytes <= max.max_response_bytes
            && self.materialized_bytes <= max.materialized_bytes
    }
}

/// Charges survive failed operations. Response bytes are observed bytes;
/// a provider violating the limit can make this counter exceed its budget.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Usage {
    pub calls: usize,
    pub input_bytes: usize,
    pub response_bytes: usize,
    pub materialized_bytes: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderFailure {
    Unavailable,
    Timeout,
    Cancelled,
    Denied,
    FixtureExhausted,
    FixtureMismatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureKind {
    Denied,
    InvalidLimits,
    InvalidOptions,
    InvalidSchema,
    TableLimit,
    TextLimit,
    CallBudget,
    InputBudget,
    ResponseBudget,
    ResponseLimit,
    MaterializationBudget,
    EmptyInput,
    Abstained,
    InvalidResponse,
    OutOfDomain,
    Provider(ProviderFailure),
    Internal,
}

/// Fixed error codes, with optional one-based logical input row.
/// Never retain provider bytes, cell text, paths or categories in errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Failure {
    pub kind: FailureKind,
    pub row: Option<usize>,
}

impl Failure {
    fn global(kind: FailureKind) -> Self {
        Self { kind, row: None }
    }

    fn at(kind: FailureKind, row: usize) -> Self {
        Self {
            kind,
            row: Some(row + 1),
        }
    }
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self.kind)?;
        if let Some(row) = self.row {
            write!(f, " at input row {row}")?;
        }
        Ok(())
    }
}

impl std::error::Error for Failure {}

/// Borrow only the selected cell, the declared choices and protocol limits.
/// No row IDs, origin, other cells, output path, schema or fallback.
pub struct Request<'a> {
    pub intent: &'static str,
    pub text: &'a str,
    pub categories: &'a [String],
    pub response_limit: usize,
}

mod private {
    pub trait Sealed {}
}

/// Sealed until a separately reviewed adapter and authority gate exist.
pub trait AiProvider: private::Sealed {
    /// Pure additional provider-specific checks before a table issues any call.
    fn preflight(&self, _request: Request<'_>) -> Result<(), ProviderFailure> {
        Ok(())
    }

    fn invoke(&mut self, request: Request<'_>) -> Result<Vec<u8>, ProviderFailure>;
}

pub enum FixtureStep {
    Reply(Vec<u8>),
    Fail(ProviderFailure),
}

pub struct FixtureProvider {
    steps: VecDeque<FixtureStep>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixtureLimit;

impl FixtureProvider {
    pub fn new(steps: Vec<FixtureStep>) -> Result<Self, FixtureLimit> {
        let bytes = steps.iter().fold(0usize, |sum, step| {
            sum.saturating_add(match step {
                FixtureStep::Reply(bytes) => bytes.len(),
                FixtureStep::Fail(_) => 0,
            })
        });
        if steps.len() > MAX_FIXTURE_STEPS || bytes > MAX_FIXTURE_BYTES {
            return Err(FixtureLimit);
        }
        Ok(Self {
            steps: steps.into(),
        })
    }

    pub fn remaining(&self) -> usize {
        self.steps.len()
    }
}

impl private::Sealed for FixtureProvider {}

impl AiProvider for FixtureProvider {
    fn invoke(&mut self, _request: Request<'_>) -> Result<Vec<u8>, ProviderFailure> {
        match self.steps.pop_front() {
            Some(FixtureStep::Reply(bytes)) => Ok(bytes),
            Some(FixtureStep::Fail(failure)) => Err(failure),
            None => Err(ProviderFailure::FixtureExhausted),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SessionAuthority {
    Denied,
    Fixture,
    #[cfg(feature = "experimental-files")]
    Live,
}

pub struct Session<P> {
    provider: P,
    authorization: SessionAuthority,
    limits: Limits,
    usage: Usage,
}

/// Internal evaluator boundary. Providers remain sealed; the host, not the
/// table runtime or a script, chooses and authorizes the concrete session.
/// One virtual call per classification table, never per provider request.
pub(crate) trait ClassificationSession {
    fn classify(&mut self, input: &Table, options: &ClassifyOptions) -> Result<Table, Failure>;
}

impl<P: AiProvider> ClassificationSession for Session<P> {
    fn classify(&mut self, input: &Table, options: &ClassifyOptions) -> Result<Table, Failure> {
        Session::classify(self, input, options)
    }
}

fn fits(used: usize, amount: usize, ceiling: usize) -> bool {
    used.checked_add(amount)
        .is_some_and(|total| total <= ceiling)
}

fn selected(input: &Table, row: usize, column: usize) -> Result<&str, Failure> {
    match input.cell(row, column) {
        Some(Cell::Text(text)) => Ok(text),
        _ => Err(Failure::at(FailureKind::Internal, row)),
    }
}

fn request_base(options: &ClassifyOptions) -> usize {
    CLASSIFY.id.len() + options.categories.iter().map(String::len).sum::<usize>()
}

/// Conservative logical accounting for a bounded output and its row staging:
/// fixed per-cell/row/schema charges plus original and worst-case derived Text.
/// Independent of Rust layout and allocation strategy.
fn materialization(
    input: &Table,
    schema: &Schema,
    category_bytes: usize,
) -> Result<usize, Failure> {
    let columns = schema.columns();
    let mut amount = columns.iter().map(|c| 64 + c.name.len()).sum::<usize>();
    for row in 0..input.len() {
        amount = amount.saturating_add(64 + columns.len() * 32 + 96 + category_bytes + 32);
        for column in 0..input.schema().columns().len() {
            match input.cell(row, column) {
                Some(Cell::Text(text)) => amount = amount.saturating_add(text.len()),
                Some(_) => {}
                None => return Err(Failure::at(FailureKind::Internal, row)),
            }
        }
    }
    Ok(amount)
}

impl<P: AiProvider> Session<P> {
    pub fn new(provider: P, authorization: Authorization, limits: Limits) -> Result<Self, Failure> {
        if !limits.within_ceiling() {
            return Err(Failure::global(FailureKind::InvalidLimits));
        }
        Ok(Self {
            provider,
            authorization: match authorization {
                Authorization::Denied => SessionAuthority::Denied,
                Authorization::FixtureOnly => SessionAuthority::Fixture,
            },
            limits,
            usage: Usage::default(),
        })
    }

    pub(crate) fn is_authorized(&self) -> bool {
        self.authorization == SessionAuthority::Fixture
    }

    pub fn usage(&self) -> Usage {
        self.usage
    }

    pub fn provider(&self) -> &P {
        &self.provider
    }

    pub fn classify(&mut self, input: &Table, options: &ClassifyOptions) -> Result<Table, Failure> {
        if self.authorization == SessionAuthority::Denied {
            return Err(Failure::global(FailureKind::Denied));
        }
        if !options_valid(options) {
            return Err(Failure::global(FailureKind::InvalidOptions));
        }
        // Host-constructed options receive the same structural rules as source.
        let (column, schema) = derive_schema(input.schema(), options)
            .map_err(|_| Failure::global(FailureKind::InvalidSchema))?;
        if input.len() > MAX_ROWS || input.len().saturating_mul(schema.columns().len()) > MAX_CELLS
        {
            return Err(Failure::global(FailureKind::TableLimit));
        }

        let base = request_base(options);
        let mut calls = 0usize;
        let mut bytes = 0usize;
        // Full preflight for deterministic input, schema and output budgets.
        // No prior row can consume a call because a later row is too long.
        for row in 0..input.len() {
            let text = selected(input, row, column)?;
            if text.len() > self.limits.max_text_bytes {
                return Err(Failure::at(FailureKind::TextLimit, row));
            }
            if text.trim().is_empty() {
                if options.fallback.is_none() {
                    return Err(Failure::at(FailureKind::EmptyInput, row));
                }
                continue;
            }
            calls += 1;
            bytes = bytes.saturating_add(base + text.len());
            if !fits(self.usage.calls, calls, self.limits.calls) {
                return Err(Failure::at(FailureKind::CallBudget, row));
            }
            if !fits(self.usage.input_bytes, bytes, self.limits.input_bytes) {
                return Err(Failure::at(FailureKind::InputBudget, row));
            }
            let remaining = self
                .limits
                .response_bytes
                .saturating_sub(self.usage.response_bytes);
            let response_limit = remaining.min(self.limits.max_response_bytes);
            if response_limit != 0 {
                self.provider
                    .preflight(Request {
                        intent: CLASSIFY.id,
                        text,
                        categories: &options.categories,
                        response_limit,
                    })
                    .map_err(|kind| Failure::at(FailureKind::Provider(kind), row))?;
            }
        }
        if calls != 0
            && (self.limits.max_response_bytes == 0
                || self.usage.response_bytes >= self.limits.response_bytes)
        {
            return Err(Failure::global(FailureKind::ResponseBudget));
        }
        let category_bytes = options
            .categories
            .iter()
            .map(String::len)
            .max()
            .unwrap_or(0);
        let reservation = materialization(input, &schema, category_bytes)?;
        if !fits(
            self.usage.materialized_bytes,
            reservation,
            self.limits.materialized_bytes,
        ) {
            return Err(Failure::global(FailureKind::MaterializationBudget));
        }
        self.usage.materialized_bytes += reservation;
        let mut output = Vec::with_capacity(input.len());

        for row in 0..input.len() {
            let text = selected(input, row, column)?;
            let decision = if text.trim().is_empty() {
                Err(FailureKind::EmptyInput)
            } else {
                let remaining = self
                    .limits
                    .response_bytes
                    .saturating_sub(self.usage.response_bytes);
                let response_limit = remaining.min(self.limits.max_response_bytes);
                if response_limit == 0 {
                    return Err(Failure::at(FailureKind::ResponseBudget, row));
                }
                // Charge before contact. No retry, even for an uncertain failure.
                self.usage.calls += 1;
                self.usage.input_bytes += base + text.len();
                let response = self
                    .provider
                    .invoke(Request {
                        intent: CLASSIFY.id,
                        text,
                        categories: &options.categories,
                        response_limit,
                    })
                    .map_err(|kind| Failure::at(FailureKind::Provider(kind), row))?;
                self.usage.response_bytes =
                    self.usage.response_bytes.saturating_add(response.len());
                if response.len() > self.limits.max_response_bytes {
                    return Err(Failure::at(FailureKind::ResponseLimit, row));
                }
                if response.len() > remaining {
                    return Err(Failure::at(FailureKind::ResponseBudget, row));
                }
                match decode(&response, &options.categories) {
                    Ok(Reply::Category(index)) => Ok(index),
                    Ok(Reply::Abstain) => Err(FailureKind::Abstained),
                    Err(ReplyError::Malformed) => Err(FailureKind::InvalidResponse),
                    Err(ReplyError::OutOfDomain) => Err(FailureKind::OutOfDomain),
                }
            };
            let values = match decision {
                Ok(index) => [
                    options.categories[index].clone(),
                    "valid".into(),
                    "none".into(),
                ],
                Err(kind) => {
                    let fallback = options
                        .fallback
                        .as_ref()
                        .ok_or_else(|| Failure::at(kind, row))?;
                    let reason = match kind {
                        FailureKind::EmptyInput => "empty_input",
                        FailureKind::Abstained => "abstained",
                        FailureKind::InvalidResponse => "invalid_response",
                        FailureKind::OutOfDomain => "out_of_domain",
                        _ => return Err(Failure::at(FailureKind::Internal, row)),
                    };
                    [fallback.clone(), "fallback".into(), reason.into()]
                }
            };
            output.push(values);
        }
        input
            .append_ai_columns(schema, output)
            .map_err(|_| Failure::global(FailureKind::Internal))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ScalarType;
    use crate::table::{ColumnSpec, Separator, read_csv};

    struct Spy {
        calls: usize,
    }
    impl private::Sealed for Spy {}
    impl AiProvider for Spy {
        fn invoke(&mut self, request: Request<'_>) -> Result<Vec<u8>, ProviderFailure> {
            assert_eq!(request.intent, CLASSIFY.id);
            assert_eq!(request.text, "only this");
            assert_eq!(request.categories, &["A".to_owned()][..]);
            assert_eq!(request.response_limit, 64);
            self.calls += 1;
            Ok(br#"{"category":"A"}"#.to_vec())
        }
    }

    #[test]
    fn provider_receives_only_selected_cell_and_protocol_choices() {
        let schema = Schema::new(
            ["id", "text", "private"]
                .into_iter()
                .map(|name| ColumnSpec {
                    name: name.into(),
                    kind: ScalarType::Text,
                })
                .collect(),
        )
        .unwrap();
        let table = read_csv(
            b"id,text,private\nsecret-id,only this,secret-other\n",
            schema,
            Separator::default(),
        )
        .unwrap();
        let options = ClassifyOptions {
            column: "text".into(),
            categories: vec!["A".into()],
            output: "result".into(),
            fallback: None,
        };
        let mut session = Session::new(
            Spy { calls: 0 },
            Authorization::FixtureOnly,
            Limits {
                max_response_bytes: 64,
                ..Limits::default()
            },
        )
        .unwrap();
        assert_eq!(
            session.classify(&table, &options).unwrap().cell(0, 3),
            Some(Cell::Text("A"))
        );
        assert_eq!(session.provider().calls, 1);
    }
}
