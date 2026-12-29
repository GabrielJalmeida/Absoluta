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
            fixture,
            max_effects,
        )
    }

    fn invoke_inner(
        &self,
        arguments: Vec<ScalarValue>,
        limits: RuntimeLimits,
        poll: &dyn Fn() -> Option<ControlExit>,
        fixture: &[FakeOutputOutcome],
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

/// Concrete private adapter: no payload retention, no files, console,
/// network, arbitrary callbacks for dispatch, or alternative real host.
pub(crate) struct FakeOutputHost<'fixture> {
    fixture: &'fixture [FakeOutputOutcome],
    max_effects: usize,
    poll: &'fixture dyn Fn() -> Option<ControlExit>,
    receipts: Vec<FakeOutputReceipt>,
    stop: Option<FakeOutputError>,
}

impl<'fixture> FakeOutputHost<'fixture> {
    fn new(
        fixture: &'fixture [FakeOutputOutcome],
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
    fn emit_output(&mut self, _text: &str) -> Result<(), String> {
        if self.stop.is_some() {
            return Err("simulated output already stopped".into());
        }
        // Check control after rendering/byte charging, at the dispatch
        // boundary itself. A refused request creates no receipt.
        if let Some(reason) = (self.poll)() {
            return self.stop(control_error(reason));
        }
        let index = self.receipts.len();
        if index >= self.max_effects {
            return self.stop(FakeOutputError::EffectBudgetExceeded);
        }
        let Some(&outcome) = self.fixture.get(index) else {
            return self.stop(FakeOutputError::MissingFixture);
        };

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
        let mut host = FakeOutputHost::new(&fixture, 1, &poll).unwrap();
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
            let mut host = FakeOutputHost::new(&fixture, 2, &poll).unwrap();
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
