//! Experimental E2b local invocation of checked, effect-free entrypoints.
//!
//! Trusted Rust callers supply a checked program and an explicit allowlist.
//! No source, name from a request, host, grant, wire format or stable ABI.
//! Admission analyzes each allowlisted root and its potential callees.

use crate::backend_contract::{ContractError, ScalarContract, ScalarReturn, ScalarValue};
use crate::backend_control::{ControlExit, InvocationControl};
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
        self.invoke_inner(entrypoint, arguments, limits, Some(&|| control.reason()))
    }

    fn invoke_inner(
        &self,
        entrypoint: &PureEntrypoint<'_>,
        arguments: Vec<ScalarValue>,
        limits: RuntimeLimits,
        poll: Option<&dyn Fn() -> Option<ControlExit>>,
    ) -> Result<ScalarReturn, InvokeError> {
        if !std::ptr::eq(self, entrypoint.bundle) {
            return Err(InvokeError::ForeignEntrypoint);
        }
        if let Some(reason) = poll.and_then(|poll| poll()) {
            return Err(InvokeError::Control(reason));
        }
        let arguments = entrypoint.contract.prepare_arguments(arguments, &limits)?;
        let value = execute_scalar_function(
            self.program,
            entrypoint.function,
            arguments,
            limits,
            poll,
        )
        .map_err(|error| match error {
            ScalarExecutionError::Runtime(error) => InvokeError::Runtime(error.code),
            ScalarExecutionError::Control(reason) => InvokeError::Control(reason),
        })?;
        let result = entrypoint.contract.validate_return(value, &limits)?;
        if let Some(reason) = poll.and_then(|poll| poll()) {
            return Err(InvokeError::Control(reason));
        }
        Ok(result)
    }
}
