//! Experimental E2b local invocation of checked, effect-free entrypoints.
//!
//! Trusted Rust callers supply a checked program and an explicit allowlist.
//! No source, name from a request, host, grant, wire format or stable ABI.
//! Admission analyzes each allowlisted root and its potential callees.

use crate::backend_contract::{ContractError, ScalarContract, ScalarReturn, ScalarValue};
use crate::backend_control::{ControlExit, InvocationControl};
use crate::backend_usage::InvocationUsage;
use crate::effects::analyze_function_effects;
use crate::interpreter::{ScalarExecutionError, execute_scalar_function};
use crate::{CheckedFunction, CheckedProgram, DiagnosticCode, Effect, RuntimeLimits};

/// Only codes and contract metadata cross the invocation boundary, not
/// evaluator diagnostics (which can contain source spans or data).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvokeError {
    Contract(ContractError),
    UnsupportedProgram(DiagnosticCode),
    Analysis(DiagnosticCode),
    PotentialEffect(Effect),
    DuplicateEntrypoint,
    NotAllowlisted,
    ForeignEntrypoint,
    Runtime(DiagnosticCode),
    Control(ControlExit),
}

impl From<ContractError> for InvokeError {
    fn from(error: ContractError) -> Self {
        Self::Contract(error)
    }
}

/// Result and logical evaluator accounting. Absence of usage means the
/// evaluator was not entered; usage can be partial on failure/cancellation.
/// The returned value may contain input-derived data. Log usage alone, not
/// the entire outcome. This is not a stable network contract.
pub struct InvocationReport {
    pub outcome: Result<ScalarReturn, InvokeError>,
    pub usage: Option<InvocationUsage>,
}

impl InvocationReport {
    fn before_evaluator(error: InvokeError) -> Self {
        Self {
            outcome: Err(error),
            usage: None,
        }
    }
}

/// A borrow of an immutable checked program with a fixed allowlist.
/// This is not a loader or evidence of export visibility or sandboxing.
/// No caller-supplied runtime host is admitted.
pub struct PureBundle<'program> {
    program: &'program CheckedProgram,
    contracts: Vec<Option<ScalarContract>>,
}

/// An unforgeable safe-Rust borrow of one admitted declaration and its bundle.
/// It cannot outlive the bundle or be transferred to another bundle, even
/// another bundle built from the exact same program. It is not serializable.
pub struct PureEntrypoint<'bundle> {
    bundle: &'bundle PureBundle<'bundle>,
    function: &'bundle CheckedFunction,
    contract: &'bundle ScalarContract,
}

impl PureEntrypoint<'_> {
    pub fn contract(&self) -> &ScalarContract {
        self.contract
    }
}

impl<'program> PureBundle<'program> {
    /// Trusted local admission. Reject every potential effect reachable
    /// from an allowlisted root, including conditional and transitive effects.
    /// Unrelated declarations and the skipped top level are not callable
    /// through this boundary. No effect grants exist in this prototype.
    pub fn new(
        program: &'program CheckedProgram,
        allowed: &[&CheckedFunction],
    ) -> Result<Self, InvokeError> {
        program
            .require_non_table_execution()
            .map_err(|error| InvokeError::UnsupportedProgram(error.code))?;
        let mut contracts = vec![None; program.functions().len()];
        for function in allowed {
            let contract = ScalarContract::from_checked(program, function)?;
            let slot = &mut contracts[function.id().index()];
            if slot.is_some() {
                return Err(InvokeError::DuplicateEntrypoint);
            }
            let effects = analyze_function_effects(program, function)
                .map_err(|error| InvokeError::Analysis(error.code))?;
            if let Some(requirement) = effects.first() {
                return Err(InvokeError::PotentialEffect(requirement.effect));
            }
            *slot = Some(contract);
        }
        Ok(Self { program, contracts })
    }

    /// Select a previously allowlisted declaration, by its actual checked
    /// reference rather than an arbitrary name or numeric ID.
    pub fn entrypoint(
        &self,
        function: &CheckedFunction,
    ) -> Result<PureEntrypoint<'_>, InvokeError> {
        let index = function.id().index();
        let member = self
            .program
            .functions()
            .get(index)
            .filter(|member| std::ptr::eq(*member, function))
            .ok_or(ContractError::ForeignFunction)?;
        let contract = self.contracts[index]
            .as_ref()
            .ok_or(InvokeError::NotAllowlisted)?;
        Ok(PureEntrypoint {
            bundle: self,
            function: member,
            contract,
        })
    }

    /// Run only this declaration in a fresh interpreter: no top-level code,
    /// external effects, inherited slots, persistent budgets or host grants.
    /// Arguments already exist as owned Rust values; allocation before this
    /// boundary must be controlled separately by the trusted caller.
    pub fn invoke(
        &self,
        entrypoint: &PureEntrypoint<'_>,
        arguments: Vec<ScalarValue>,
        limits: RuntimeLimits,
    ) -> Result<ScalarReturn, InvokeError> {
        self.invoke_inner(entrypoint, arguments, limits, None)
            .outcome
    }

    /// Controlled local invocation. The operator creates an absolute
    /// monotonic deadline before scheduling and retains a cancellation
    /// token clone to signal this call. No thread is killed or detached.
    /// The context is consumed; no runtime state is shared across calls.
    pub fn invoke_controlled(
        &self,
        entrypoint: &PureEntrypoint<'_>,
        arguments: Vec<ScalarValue>,
        limits: RuntimeLimits,
        control: InvocationControl,
    ) -> Result<ScalarReturn, InvokeError> {
        self.invoke_controlled_report(entrypoint, arguments, limits, control)
            .outcome
    }

    /// Like invoke_controlled, plus a snapshot of accepted logical budget
    /// charges even when the evaluator fails or observes control.
    pub fn invoke_controlled_report(
        &self,
        entrypoint: &PureEntrypoint<'_>,
        arguments: Vec<ScalarValue>,
        limits: RuntimeLimits,
        control: InvocationControl,
    ) -> InvocationReport {
        self.invoke_inner(entrypoint, arguments, limits, Some(&|| control.reason()))
    }

    fn invoke_inner(
        &self,
        entrypoint: &PureEntrypoint<'_>,
        arguments: Vec<ScalarValue>,
        limits: RuntimeLimits,
        poll: Option<&dyn Fn() -> Option<ControlExit>>,
    ) -> InvocationReport {
        if !std::ptr::eq(self, entrypoint.bundle) {
            return InvocationReport::before_evaluator(InvokeError::ForeignEntrypoint);
        }
        if let Some(reason) = poll.and_then(|poll| poll()) {
            return InvocationReport::before_evaluator(InvokeError::Control(reason));
        }
        let arguments = match entrypoint.contract.prepare_arguments(arguments, &limits) {
            Ok(arguments) => arguments,
            Err(error) => return InvocationReport::before_evaluator(error.into()),
        };
        let execution =
            execute_scalar_function(self.program, entrypoint.function, arguments, limits, poll);
        let outcome = execution
            .outcome
            .map_err(|error| match error {
                ScalarExecutionError::Runtime(error) => InvokeError::Runtime(error.code),
                ScalarExecutionError::Control(reason) => InvokeError::Control(reason),
            })
            .and_then(|value| {
                let result = entrypoint.contract.validate_return(value, &limits)?;
                if let Some(reason) = poll.and_then(|poll| poll()) {
                    return Err(InvokeError::Control(reason));
                }
                Ok(result)
            });
        InvocationReport {
            outcome,
            usage: execution.usage,
        }
    }
}
