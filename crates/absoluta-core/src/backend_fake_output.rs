//! Experimental F6c.3c: one checked root, a fixed simulated stdout port,
//! bounded outcome fixtures and detached, payload-free receipts.
//! No real adapter is accepted here, even in experimental-files builds.

use crate::backend_contract::{ScalarContract, ScalarReturn, ScalarValue};
use crate::backend_control::{ControlExit, InvocationControl};
use crate::backend_invoke::InvokeError;
use crate::backend_usage::InvocationUsage;
use crate::effects::{EffectTarget, analyze_function_effects};
use crate::interpreter::{ScalarExecutionError, execute_simulated_output_function};
use crate::{CheckedFunction, CheckedProgram, Effect, RuntimeHost, RuntimeLimits};

/// Hard cap for this synthetic experiment, not a production quota.
pub const MAX_FAKE_OUTPUT_EFFECTS: usize = 64;
/// Bounded borrowed synthetic expected outputs; never a production limit.
pub const MAX_FAKE_REPLAY_BYTES: usize = 256 * 1024;
pub const FAKE_OUTPUT_REPLAY_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FakeOutputGrant {
    Deny,
    Allow,
}

/// Scripted classifications, not real transport outcomes. No user data,
/// addresses or arbitrary adapter names can be installed in this port.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FakeOutputOutcome {
    Confirmed,
    FailedKnown,
    UnknownOutcome,
}

/// The operation and scope are fixed: simulated console write/stdout in
/// this invocation only. Sequence starts at one; never log the payload.
/// UnknownOutcome identifies a synthetic reconciliation case by sequence,
/// not a durable or globally unique reconciliation handle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FakeOutputReceipt {
    pub sequence: usize,
    pub outcome: FakeOutputOutcome,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FakeOutputError {
    Invocation(InvokeError),
    FixtureLimit,
    ReceiptAllocation,
    EffectBudgetExceeded,
    MissingFixture,
    FailedKnown,
    UnknownOutcome,
    Replay(FakeReplayError),
}

/// Typed divergence and fixture errors never include the compared payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FakeReplayError {
    UnsupportedVersion,
    TooManySteps,
    ByteLimit,
    InvalidSequence { expected: usize },
    TerminalNotLast { sequence: usize },
    ForeignRoot,
    Mismatch { sequence: usize },
    Exhausted { sequence: usize },
    Unconsumed { remaining: usize },
}

/// Exact expected rendered stdout, including line endings, from a trusted
/// synthetic fixture. No Debug, serializer, digest or payload in receipts.
pub struct FakeReplayStep<'fixture> {
    pub sequence: usize,
    pub expected_output: &'fixture str,
    pub outcome: FakeOutputOutcome,
}

/// Borrowed immutable fixture bound to the *same* admitted root object and
/// this schema version. Not a portable journal, identity token or wire format.
pub struct FakeOutputReplay<'root, 'program> {
    root: &'root FakeOutputRoot<'program>,
    steps: &'root [FakeReplayStep<'root>],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FakeReplayStatus {
    NotStarted,
    /// Effect sequence matched, including any scripted terminal failure;
    /// not proof of equivalence of the entire invocation or its return.
    MatchedEffects,
    Diverged(FakeReplayError),
    /// Control, budget or evaluator fault prevented complete verification.
    Interrupted {
        remaining: usize,
    },
}

pub struct FakeReplayReport {
    pub invocation: FakeOutputReport,
    pub status: FakeReplayStatus,
}

/// Receipts survive later evaluator, return-validation and control failures.
/// A denied dispatch has no receipt. Do not log the outcome's returned data.
pub struct FakeOutputReport {
    pub outcome: Result<ScalarReturn, FakeOutputError>,
    pub usage: Option<InvocationUsage>,
    pub receipts: Vec<FakeOutputReceipt>,
}

impl FakeOutputReport {
    fn before_evaluator(error: FakeOutputError) -> Self {
        Self {
            outcome: Err(error),
            usage: None,
            receipts: Vec::new(),
        }
    }
}

/// The trusted operator chooses exactly one actual checked declaration.
/// Unlike PureBundle, this separate PoC may admit only simulated stdout.
/// The grant is scoped to this root and its potential callees, not to all
/// declarations. It cannot be supplied by the .abs program.
pub struct FakeOutputRoot<'program> {
    program: &'program CheckedProgram,
    function: &'program CheckedFunction,
    contract: ScalarContract,
    output_granted: bool,
}

impl<'program> FakeOutputRoot<'program> {
    pub fn new(
        program: &'program CheckedProgram,
        function: &'program CheckedFunction,
        grant: FakeOutputGrant,
    ) -> Result<Self, InvokeError> {
        program
            .require_non_table_execution()
            .map_err(|error| InvokeError::UnsupportedProgram(error.code))?;
        let contract = ScalarContract::from_checked(program, function)?;
        let requirements = analyze_function_effects(program, function)
            .map_err(|error| InvokeError::Analysis(error.code))?;
        for requirement in &requirements {
            if grant != FakeOutputGrant::Allow
                || requirement.effect != Effect::ConsoleWrite
                || requirement.target != EffectTarget::Stdout
            {
                return Err(InvokeError::PotentialEffect(requirement.effect));
            }
        }
        Ok(Self {
            program,
            function,
            contract,
            output_granted: !requirements.is_empty(),
        })
    }

    pub fn contract(&self) -> &ScalarContract {
        &self.contract
    }

    /// Consume a fresh control context and use a bounded, in-memory script.
    /// Each actual dispatch consumes one outcome. Exhaustion and quota are
    /// failures before dispatch; no fallback, retry or real I/O.
    pub fn invoke(
        &self,
        arguments: Vec<ScalarValue>,
        limits: RuntimeLimits,
        control: InvocationControl,
        fixture: &[FakeOutputOutcome],
        max_effects: usize,
    ) -> FakeOutputReport {
        self.invoke_inner(
            arguments,
            limits,
            &|| control.reason(),
            OutputFixture::Outcomes(fixture),
            max_effects,
        )
    }

    /// Bind a strictly ordered synthetic fixture to this admitted root.
    /// Length and byte bounds are checked without allocating or copying.
    pub fn replay_fixture<'root>(
        &'root self,
        version: u32,
        steps: &'root [FakeReplayStep<'root>],
    ) -> Result<FakeOutputReplay<'root, 'program>, FakeReplayError> {
        if version != FAKE_OUTPUT_REPLAY_VERSION {
            return Err(FakeReplayError::UnsupportedVersion);
        }
        if steps.len() > MAX_FAKE_OUTPUT_EFFECTS {
            return Err(FakeReplayError::TooManySteps);
        }
        let mut bytes = 0usize;
        for (index, step) in steps.iter().enumerate() {
            let sequence = index + 1;
            if step.sequence != sequence {
                return Err(FakeReplayError::InvalidSequence { expected: sequence });
            }
            bytes = bytes
                .checked_add(step.expected_output.len())
                .filter(|total| *total <= MAX_FAKE_REPLAY_BYTES)
                .ok_or(FakeReplayError::ByteLimit)?;
            if step.outcome != FakeOutputOutcome::Confirmed && sequence != steps.len() {
                return Err(FakeReplayError::TerminalNotLast { sequence });
            }
        }
        Ok(FakeOutputReplay { root: self, steps })
    }

    /// Run a fresh invocation with a strict in-memory replay fixture. No
    /// fallback to the outcome-only fixture or any real host is available.
    pub fn invoke_replay(
        &self,
        arguments: Vec<ScalarValue>,
        limits: RuntimeLimits,
        control: InvocationControl,
        replay: &FakeOutputReplay<'_, '_>,
        max_effects: usize,
    ) -> FakeReplayReport {
        if !std::ptr::eq(self, replay.root) {
            return FakeReplayReport {
                invocation: FakeOutputReport::before_evaluator(FakeOutputError::Replay(
                    FakeReplayError::ForeignRoot,
                )),
                status: FakeReplayStatus::NotStarted,
            };
        }
        let mut invocation = self.invoke_inner(
            arguments,
            limits,
            &|| control.reason(),
            OutputFixture::Replay(replay.steps),
            max_effects,
        );
        let remaining = replay.steps.len() - invocation.receipts.len();
        let status = if invocation.usage.is_none() {
            FakeReplayStatus::NotStarted
        } else {
            match &invocation.outcome {
                Err(FakeOutputError::Replay(error)) => FakeReplayStatus::Diverged(*error),
                Ok(_) if remaining != 0 => {
                    let error = FakeReplayError::Unconsumed { remaining };
                    invocation.outcome = Err(FakeOutputError::Replay(error));
                    FakeReplayStatus::Diverged(error)
                }
                Ok(_) | Err(FakeOutputError::FailedKnown | FakeOutputError::UnknownOutcome)
                    if remaining == 0 =>
                {
                    FakeReplayStatus::MatchedEffects
                }
                _ => FakeReplayStatus::Interrupted { remaining },
            }
        };
        FakeReplayReport { invocation, status }
    }

    fn invoke_inner(
        &self,
        arguments: Vec<ScalarValue>,
        limits: RuntimeLimits,
        poll: &dyn Fn() -> Option<ControlExit>,
        fixture: OutputFixture<'_>,
        max_effects: usize,
    ) -> FakeOutputReport {
        if let Some(reason) = poll() {
            return FakeOutputReport::before_evaluator(control_error(reason));
        }
        let arguments = match self.contract.prepare_arguments(arguments, &limits) {
            Ok(arguments) => arguments,
            Err(error) => {
                return FakeOutputReport::before_evaluator(FakeOutputError::Invocation(
                    error.into(),
                ));
            }
        };
        let mut host = match FakeOutputHost::new(fixture, max_effects, poll) {
            Ok(host) => host,
            Err(error) => return FakeOutputReport::before_evaluator(error),
        };
        let execution = execute_simulated_output_function(
            self.program,
            self.function,
            arguments,
            limits,
            poll,
            &mut host,
            self.output_granted,
        );
        // The legacy host maps output failure to a redacted Diagnostic.
        // Only this sealed fake port also knows whether dispatch happened
        // and its fixture classification. Keep that information separately.
        let outcome = if let Some(error) = host.stop {
            Err(error)
        } else {
            execution
                .outcome
                .map_err(|error| match error {
                    ScalarExecutionError::Runtime(error) => {
                        FakeOutputError::Invocation(InvokeError::Runtime(error.code))
                    }
                    ScalarExecutionError::Control(reason) => control_error(reason),
                })
                .and_then(|value| {
                    let result = self
                        .contract
                        .validate_return(value, &limits)
                        .map_err(|error| FakeOutputError::Invocation(error.into()))?;
                    if let Some(reason) = poll() {
                        return Err(control_error(reason));
                    }
                    Ok(result)
                })
        };
        FakeOutputReport {
            outcome,
            usage: execution.usage,
            receipts: host.receipts,
        }
    }
}

fn control_error(reason: ControlExit) -> FakeOutputError {
    FakeOutputError::Invocation(InvokeError::Control(reason))
}

/// Separate modes with no fallback. Both are borrowed and immutable.
#[derive(Clone, Copy)]
enum OutputFixture<'fixture> {
    Outcomes(&'fixture [FakeOutputOutcome]),
    Replay(&'fixture [FakeReplayStep<'fixture>]),
}

impl OutputFixture<'_> {
    fn len(self) -> usize {
        match self {
            Self::Outcomes(steps) => steps.len(),
            Self::Replay(steps) => steps.len(),
        }
    }

    fn is_replay(self) -> bool {
        matches!(self, Self::Replay(_))
    }

    fn outcome_at(self, index: usize, text: &str) -> Result<FakeOutputOutcome, FakeOutputError> {
        match self {
            Self::Outcomes(steps) => steps
                .get(index)
                .copied()
                .ok_or(FakeOutputError::MissingFixture),
            Self::Replay(steps) => {
                let sequence = index + 1;
                let step = steps.get(index).ok_or(FakeOutputError::Replay(
                    FakeReplayError::Exhausted { sequence },
                ))?;
                if step.expected_output != text {
                    return Err(FakeOutputError::Replay(FakeReplayError::Mismatch {
                        sequence,
                    }));
                }
                Ok(step.outcome)
            }
        }
    }
}

/// Concrete private adapter: no actual payload retention, files, console,
/// network, arbitrary callbacks for dispatch, or alternative real host.
pub(crate) struct FakeOutputHost<'fixture> {
    fixture: OutputFixture<'fixture>,
    max_effects: usize,
    poll: &'fixture dyn Fn() -> Option<ControlExit>,
    receipts: Vec<FakeOutputReceipt>,
    stop: Option<FakeOutputError>,
}

impl<'fixture> FakeOutputHost<'fixture> {
    fn new(
        fixture: OutputFixture<'fixture>,
        max_effects: usize,
        poll: &'fixture dyn Fn() -> Option<ControlExit>,
    ) -> Result<Self, FakeOutputError> {
        if fixture.len() > MAX_FAKE_OUTPUT_EFFECTS || max_effects > MAX_FAKE_OUTPUT_EFFECTS {
            return Err(FakeOutputError::FixtureLimit);
        }
        let mut receipts = Vec::new();
        // Reserve all possible receipt slots before any simulated dispatch.
        // Recording its outcome must not require another allocation.
        receipts
            .try_reserve_exact(fixture.len().min(max_effects))
            .map_err(|_| FakeOutputError::ReceiptAllocation)?;
        Ok(Self {
            fixture,
            max_effects,
            poll,
            receipts,
            stop: None,
        })
    }

    fn stop(&mut self, error: FakeOutputError) -> Result<(), String> {
        self.stop = Some(error);
        Err("simulated output stopped".into())
    }
}

impl RuntimeHost for FakeOutputHost<'_> {
    fn emit_output(&mut self, text: &str) -> Result<(), String> {
        if self.stop.is_some() {
            return Err("simulated output already stopped".into());
        }
        // Check control after rendering/byte charging, at the dispatch
        // boundary itself. A refused request creates no receipt.
        if let Some(reason) = (self.poll)() {
            return self.stop(control_error(reason));
        }
        let index = self.receipts.len();
        // An extra strict-replay request is divergence, even if its dispatch
        // would also exceed the effect quota. Neither case starts an effect.
        if self.fixture.is_replay() && index >= self.fixture.len() {
            return self.stop(FakeOutputError::Replay(FakeReplayError::Exhausted {
                sequence: index + 1,
            }));
        }
        if index >= self.max_effects {
            return self.stop(FakeOutputError::EffectBudgetExceeded);
        }
        let outcome = match self.fixture.outcome_at(index, text) {
            Ok(outcome) => outcome,
            Err(error) => return self.stop(error),
        };
        // Comparing bounded text may take time. Check again before replay
        // dispatch; preserve original outcome-only checkpoint behavior.
        if self.fixture.is_replay()
            && let Some(reason) = (self.poll)()
        {
            return self.stop(control_error(reason));
        }

        // Only this push models dispatch: the script contains outcomes, not
        // real operations. Preserve the receipt before observing control.
        self.receipts.push(FakeOutputReceipt {
            sequence: index + 1,
            outcome,
        });
        if let Some(reason) = (self.poll)() {
            return self.stop(control_error(reason));
        }
        match outcome {
            FakeOutputOutcome::Confirmed => Ok(()),
            FakeOutputOutcome::FailedKnown => self.stop(FakeOutputError::FailedKnown),
            FakeOutputOutcome::UnknownOutcome => self.stop(FakeOutputError::UnknownOutcome),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    #[test]
    fn controlled_dispatch_refusal_has_no_receipt() {
        let fixture = [FakeOutputOutcome::Confirmed];
        let poll = || Some(ControlExit::Cancelled);
        let mut host = FakeOutputHost::new(OutputFixture::Outcomes(&fixture), 1, &poll).unwrap();
        assert!(host.emit_output("synthetic").is_err());
        assert!(host.receipts.is_empty());
        assert_eq!(host.stop, Some(control_error(ControlExit::Cancelled)));
    }

    #[test]
    fn replay_checks_control_again_after_matching_before_dispatch() {
        let steps = [FakeReplayStep {
            sequence: 1,
            expected_output: "synthetic",
            outcome: FakeOutputOutcome::Confirmed,
        }];
        let calls = Cell::new(0);
        let poll = || {
            let prev = calls.get();
            calls.set(prev + 1);
            (prev > 0).then_some(ControlExit::Cancelled)
        };
        let mut host = FakeOutputHost::new(OutputFixture::Replay(&steps), 1, &poll).unwrap();
        assert!(host.emit_output("synthetic").is_err());
        assert!(host.receipts.is_empty());
        assert_eq!(host.stop, Some(control_error(ControlExit::Cancelled)));
    }

    #[test]
    fn cancellation_observed_after_dispatch_preserves_even_unknown_receipt() {
        for outcome in [
            FakeOutputOutcome::Confirmed,
            FakeOutputOutcome::UnknownOutcome,
        ] {
            let fixture = [outcome, FakeOutputOutcome::Confirmed];
            let calls = Cell::new(0);
            let poll = || {
                let prev = calls.get();
                calls.set(prev + 1);
                (prev > 0).then_some(ControlExit::Cancelled)
            };
            let mut host =
                FakeOutputHost::new(OutputFixture::Outcomes(&fixture), 2, &poll).unwrap();
            assert!(host.emit_output("synthetic").is_err());
            assert_eq!(host.stop, Some(control_error(ControlExit::Cancelled)));
            assert_eq!(
                host.receipts,
                [FakeOutputReceipt {
                    sequence: 1,
                    outcome
                }]
            );
            assert!(host.emit_output("never dispatched").is_err());
            assert_eq!(host.receipts.len(), 1);
        }
    }
}
