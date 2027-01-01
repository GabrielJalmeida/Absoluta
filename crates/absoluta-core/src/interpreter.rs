use crate::backend_control::ControlExit;
use crate::backend_usage::{BudgetCounter, BudgetLedger, InvocationUsage};
use crate::checker::{
    CheckedExpr, CheckedExprKind, CheckedFunction, CheckedProgram, CheckedStmt, CheckedStmtKind,
};
use crate::checker::{CheckedModelProjection, CheckedWrapperAccess};
use crate::diag::{Diagnostic, DiagnosticCode};
pub use crate::host::RuntimeHost;
use crate::host::{AuthorizedHost, CapabilitySet};
use crate::input::parse_input;
use crate::intent::Builtin;
use crate::resolve::{AssignmentKind, FunctionId, SlotId};
use crate::source::Span;
use crate::syntax::{BinaryOp, DocumentView, ListActionKind, ScalarType, TextPart};
use crate::table::{
    Cell, ErrorKind, InspectionSpec, SchemaId, Separator, TableFormat, TableTarget,
};
use crate::table_runtime::{TableLimits, TableRuntime, TableRuntimeError};
use crate::types::Type;
use crate::value::{
    ListValue, RuntimeModel, RuntimeModelList, RuntimeTable, RuntimeWrapper, Value,
};

// Hard ceilings protect the native evaluator stack even when the host
// supplies unusually large limits. The descent budget is shared by
// expressions, statements and every called function; individual AST
// depth limits alone do not bound execution across a chain of calls.
const MAX_CALL_DEPTH: usize = 32;
const MAX_EVAL_DEPTH: usize = 136;
const MAX_INPUT_BYTES: usize = 64 * 1024;
const MAX_TOTAL_INPUT_BYTES: usize = 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeLimits {
    pub max_steps: usize,
    pub max_text_bytes: usize,
    pub max_total_text_bytes: usize,
    pub max_output_bytes: usize,
    pub max_input_bytes: usize,
    pub max_total_input_bytes: usize,
    pub max_list_items: usize,
    pub max_total_list_items: usize,
    // Maximum simultaneously executing user-function bodies.
    pub max_call_depth: usize,
}

impl Default for RuntimeLimits {
    fn default() -> Self {
        Self {
            max_steps: 500_000,
            max_text_bytes: 1024 * 1024,
            max_total_text_bytes: 8 * 1024 * 1024,
            max_output_bytes: 1024 * 1024,
            max_input_bytes: MAX_INPUT_BYTES,
            max_total_input_bytes: MAX_TOTAL_INPUT_BYTES,
            max_list_items: 10_000,
            max_total_list_items: 100_000,
            max_call_depth: MAX_CALL_DEPTH,
        }
    }
}

enum Flow {
    Continue,
    Return(Value),
}

// A deliberately private hook. The evaluator still propagates its existing
// Diagnostic type internally, but a latched control exit is never exported as
// a language diagnostic or confused with an ordinary runtime limit.
#[derive(Default)]
struct EvaluationControl<'a> {
    poll: Option<&'a dyn Fn() -> Option<ControlExit>>,
    exit: Option<ControlExit>,
}

impl EvaluationControl<'_> {
    fn checkpoint(&mut self, span: Span) -> Result<(), Diagnostic> {
        if let Some(poll) = self.poll {
            if self.exit.is_none() {
                self.exit = poll();
            }
            if self.exit.is_some() {
                return Err(limit_error("invocation interrupted", Some(span)));
            }
        }
        Ok(())
    }
}

struct Interpreter<'a, H: RuntimeHost> {
    program: &'a CheckedProgram,
    host: AuthorizedHost<'a, H>,
    // Only the currently executing frame is visible to expressions.
    slots: Vec<Option<Value>>,
    active_calls: usize,
    limits: RuntimeLimits,
    budget: BudgetLedger,
    tables: TableRuntime,
    control: EvaluationControl<'a>,
}

/// Compatibility entry point, granting only the existing console operations.
/// Restricted embeddings should use run_program_with_capabilities instead.
pub fn run_program(
    program: &CheckedProgram,
    host: &mut impl RuntimeHost,
    limits: RuntimeLimits,
) -> Result<(), Diagnostic> {
    run_program_with_capabilities(program, host, limits, CapabilitySet::console())
}

/// Strict entry point: the trusted caller supplies the entire grant set.
/// Preflight rejects missing grants before evaluating any statement.
pub fn run_program_with_capabilities(
    program: &CheckedProgram,
    host: &mut impl RuntimeHost,
    limits: RuntimeLimits,
    capabilities: CapabilitySet,
) -> Result<(), Diagnostic> {
    program.require_non_table_execution()?;
    capabilities.preflight(program)?;
    execute_program(program, AuthorizedHost::new(host, capabilities), limits)
}

/// Internal entry point for in-memory simulation. The public dry-run API
/// constructs its own in-memory console; no caller can install a file adapter.
pub(crate) fn run_program_with_simulated_files(
    program: &CheckedProgram,
    host: &mut impl RuntimeHost,
    limits: RuntimeLimits,
    capabilities: CapabilitySet,
    files: &mut crate::file_sim::FileSimulation,
) -> Result<(), Diagnostic> {
    run_program_with_simulated_host(program, host, limits, capabilities, files, None)
}

/// Only the private dry-run route can install this replay session. Real
/// execution has no way to install one even with an AI-aware checked program.
pub(crate) fn run_program_with_simulated_host(
    program: &CheckedProgram,
    host: &mut impl RuntimeHost,
    limits: RuntimeLimits,
    capabilities: CapabilitySet,
    files: &mut crate::file_sim::FileSimulation,
    ai: Option<&mut crate::ai::runtime::Session<crate::ai::runtime::ReplayProvider>>,
) -> Result<(), Diagnostic> {
    let authorized = ai.as_ref().is_some_and(|session| session.is_authorized());
    let plan = if authorized {
        files.preflight_with_ai(program, capabilities)?
    } else {
        files.preflight(program, capabilities)?
    };
    execute_program(
        program,
        AuthorizedHost::new(host, capabilities)
            .with_files(files, plan)
            .with_ai_replay(ai),
        limits,
    )
}

/// Experimental trusted embedding and explicitly enabled local CLI only.
/// The default CLI and dry-run never select this entry point. The supplied adapter is responsible for OS
/// containment, physical budgets and its durable journal.
#[cfg(feature = "experimental-files")]
pub fn run_program_with_file_port(
    program: &CheckedProgram,
    host: &mut impl RuntimeHost,
    limits: RuntimeLimits,
    capabilities: CapabilitySet,
    config: crate::file_port::FilePortConfig<'_>,
) -> crate::file_port::FilePortReport {
    run_experimental_file_host(program, host, limits, capabilities, config, None)
}

/// Only this explicitly authorized, experimental route may install live AI.
/// Simulation and ordinary file execution remain distinct.
#[cfg(feature = "experimental-files")]
pub fn run_program_with_live_ai(
    program: &CheckedProgram,
    host: &mut impl RuntimeHost,
    limits: RuntimeLimits,
    capabilities: CapabilitySet,
    config: crate::file_port::FilePortConfig<'_>,
    ai: &mut crate::ai::runtime::LiveSession,
) -> crate::file_port::FilePortReport {
    run_experimental_file_host(program, host, limits, capabilities, config, Some(ai))
}

#[cfg(feature = "experimental-files")]
fn run_experimental_file_host(
    program: &CheckedProgram,
    host: &mut impl RuntimeHost,
    limits: RuntimeLimits,
    capabilities: CapabilitySet,
    config: crate::file_port::FilePortConfig<'_>,
    ai: Option<&mut crate::ai::runtime::LiveSession>,
) -> crate::file_port::FilePortReport {
    use crate::file_port::{FilePortReport, FilePortSession};
    let checked = if ai.is_some() {
        program.require_live_file_execution()
    } else {
        program.require_file_port_execution()
    };
    if let Err(error) = checked {
        return FilePortReport {
            result: Err(error),
            records: Vec::new(),
        };
    }
    let plan = match crate::file_sim::preflight_file_targets_inner(
        program,
        capabilities,
        config.grants,
        config.ceiling,
        config.port.supports_xlsx(),
        ai.is_some(),
    ) {
        Ok(plan) => plan,
        Err(error) => {
            return FilePortReport {
                result: Err(error),
                records: Vec::new(),
            };
        }
    };
    let mut session = FilePortSession::new(config);
    let result = execute_program(
        program,
        AuthorizedHost::new(host, capabilities)
            .with_files(&mut session, plan)
            .with_ai_live(ai),
        limits,
    );
    FilePortReport {
        result,
        records: session.records().to_vec(),
    }
}

fn execute_program<'a>(
    program: &'a CheckedProgram,
    host: AuthorizedHost<'a, impl RuntimeHost>,
    limits: RuntimeLimits,
) -> Result<(), Diagnostic> {
    let mut slots = Vec::new();

    slots
        .try_reserve_exact(program.slot_types().len())
        .map_err(|_| limit_error("unable to allocate variable slots", None))?;

    // A branch may not execute. Its reserved slots must remain uninitialized.
    slots.resize_with(program.slot_types().len(), || None);

    let mut interpreter = Interpreter::new(program, host, limits, slots);

    for statement in program.statements() {
        if matches!(interpreter.statement(statement, 0)?, Flow::Return(_)) {
            return Err(internal_error("return outside function", statement.span));
        }
    }

    Ok(())
}

// The private invocation route never accepts an adapter or grants. Even if
// admission missed an effect, the authorized gateway has no authority, and
// this inert adapter cannot perform external I/O.
struct NoEffectsHost;

impl RuntimeHost for NoEffectsHost {
    fn emit_output(&mut self, _text: &str) -> Result<(), String> {
        Err("output unavailable in pure invocation".into())
    }
}

#[derive(Debug)]
pub(crate) enum ScalarExecutionError {
    Runtime(Diagnostic),
    Control(ControlExit),
}

pub(crate) struct ScalarExecutionReport {
    pub(crate) outcome: Result<Value, ScalarExecutionError>,
    pub(crate) usage: Option<InvocationUsage>,
}

/// Private evaluator entry used only after the bundle checks in backend_invoke.
/// Allocate no top-level slots and do not execute top-level code.
#[derive(Clone, Copy, PartialEq, Eq)]
enum RootInput {
    Scalar,
    Data,
    Domain,
}

pub(crate) fn execute_scalar_function(
    program: &CheckedProgram,
    function: &CheckedFunction,
    arguments: Vec<Value>,
    limits: RuntimeLimits,
    poll: Option<&dyn Fn() -> Option<ControlExit>>,
) -> ScalarExecutionReport {
    let mut adapter = NoEffectsHost;
    let host = AuthorizedHost::new(&mut adapter, CapabilitySet::none());
    execute_scalar_with_host(
        program,
        function,
        arguments,
        limits,
        poll,
        host,
        RootInput::Scalar,
    )
}

/// Separate internal list admission path; the scalar and simulated-output
/// paths still reject list arguments. No effects are granted here.
pub(crate) fn execute_compound_function(
    program: &CheckedProgram,
    function: &CheckedFunction,
    arguments: Vec<Value>,
    limits: RuntimeLimits,
    poll: Option<&dyn Fn() -> Option<ControlExit>>,
) -> ScalarExecutionReport {
    let mut adapter = NoEffectsHost;
    let host = AuthorizedHost::new(&mut adapter, CapabilitySet::none());
    execute_scalar_with_host(
        program,
        function,
        arguments,
        limits,
        poll,
        host,
        RootInput::Data,
    )
}

/// Local pure domain entry. The checked domain adapter verifies nominal
/// identity and bounded owned data before entering this evaluator.
pub(crate) fn execute_domain_function(
    program: &CheckedProgram,
    function: &CheckedFunction,
    arguments: Vec<Value>,
    limits: RuntimeLimits,
    poll: Option<&dyn Fn() -> Option<ControlExit>>,
) -> ScalarExecutionReport {
    let mut adapter = NoEffectsHost;
    let host = AuthorizedHost::new(&mut adapter, CapabilitySet::none());
    execute_scalar_with_host(
        program,
        function,
        arguments,
        limits,
        poll,
        host,
        RootInput::Domain,
    )
}

/// The only effectful local invocation experiment accepts the sealed
/// in-memory output adapter, not an arbitrary RuntimeHost.
pub(crate) fn execute_simulated_output_function(
    program: &CheckedProgram,
    function: &CheckedFunction,
    arguments: Vec<Value>,
    limits: RuntimeLimits,
    poll: &dyn Fn() -> Option<ControlExit>,
    adapter: &mut crate::backend_fake_output::FakeOutputHost<'_>,
    output_granted: bool,
) -> ScalarExecutionReport {
    let mut grants = CapabilitySet::none();
    if output_granted {
        grants = grants.with(crate::Effect::ConsoleWrite);
    }
    let host = AuthorizedHost::new(adapter, grants);
    execute_scalar_with_host(
        program,
        function,
        arguments,
        limits,
        Some(poll),
        host,
        RootInput::Scalar,
    )
}

fn execute_scalar_with_host<'a, H: RuntimeHost>(
    program: &'a CheckedProgram,
    function: &CheckedFunction,
    arguments: Vec<Value>,
    limits: RuntimeLimits,
    poll: Option<&'a dyn Fn() -> Option<ControlExit>>,
    host: AuthorizedHost<'a, H>,
    input: RootInput,
) -> ScalarExecutionReport {
    let span = function.span();
    // Defense in depth: the caller's function must belong to this program.
    if !program
        .functions()
        .get(function.id().index())
        .is_some_and(|member| std::ptr::eq(member, function))
    {
        return ScalarExecutionReport {
            outcome: Err(ScalarExecutionError::Runtime(internal_error(
                "foreign invocation function",
                span,
            ))),
            usage: None,
        };
    }
    let mut interpreter = Interpreter::new(program, host, limits, Vec::new());
    interpreter.control.poll = poll;
    let result = interpreter.scalar_call(function, arguments, input);
    let outcome = match interpreter.control.exit {
        Some(reason) => Err(ScalarExecutionError::Control(reason)),
        None => result.map_err(ScalarExecutionError::Runtime),
    };
    ScalarExecutionReport {
        outcome,
        usage: Some(interpreter.budget.snapshot()),
    }
}

impl<'a, H: RuntimeHost> Interpreter<'a, H> {
    fn new(
        program: &'a CheckedProgram,
        host: AuthorizedHost<'a, H>,
        limits: RuntimeLimits,
        slots: Vec<Option<Value>>,
    ) -> Self {
        Self {
            program,
            host,
            slots,
            active_calls: 0,
            limits,
            budget: BudgetLedger::new(limits, MAX_TOTAL_INPUT_BYTES),
            tables: TableRuntime::new(TableLimits::default()),
            control: EvaluationControl::default(),
        }
    }

    fn scalar_call(
        &mut self,
        function: &CheckedFunction,
        arguments: Vec<Value>,
        input: RootInput,
    ) -> Result<Value, Diagnostic> {
        let span = function.span();
        // Charge the root call as an expression, then the frame and each
        // materialized argument. All text shares one cumulative budget.
        let depth = descend(0, span)?;
        self.step(span)?;
        let (mut slots, body_depth) =
            self.prepare_function_frame(function, arguments.len(), span, depth)?;
        for (index, argument) in arguments.into_iter().enumerate() {
            self.step(span)?;
            match &argument {
                Value::Model(_) | Value::ModelList(_) | Value::Wrapper(_)
                    if input == RootInput::Domain =>
                {
                    self.charge_root_nominal(&argument, span)?;
                }
                _ => self.charge_root_data(&argument, input != RootInput::Scalar, span)?,
            }
            Self::push_function_argument(function, &mut slots, index, argument, span)?;
        }
        let value = self.execute_function_frame(function, slots, span, body_depth)?;
        self.control.checkpoint(span)?;
        Ok(value)
    }

    fn charge_root_list(&mut self, count: usize, span: Span) -> Result<(), Diagnostic> {
        if count > self.limits.max_list_items {
            return Err(limit_error("runtime list size limit exceeded", Some(span)));
        }
        charge(
            &mut self.budget.list_items,
            count,
            "runtime cumulative list budget exceeded",
            span,
        )
    }

    fn charge_root_data(
        &mut self,
        value: &Value,
        allow_lists: bool,
        span: Span,
    ) -> Result<(), Diagnostic> {
        match value {
            Value::Text(text) => charge_text(
                text.len(),
                self.limits.max_text_bytes,
                &mut self.budget.text_bytes,
                span,
            ),
            Value::Int(_) | Value::Float(_) | Value::Bool(_) => Ok(()),
            Value::List(list) if allow_lists => {
                self.charge_root_list(list.items().len(), span)?;
                for item in list.items() {
                    self.step(span)?;
                    self.charge_root_data(item, false, span)?;
                }
                Ok(())
            }
            _ => Err(internal_error("unsupported invocation argument", span)),
        }
    }

    fn charge_root_nominal(&mut self, value: &Value, span: Span) -> Result<(), Diagnostic> {
        match value {
            Value::Model(model) => {
                let Type::Model(id) = value.ty() else {
                    return Err(internal_error("invalid domain model", span));
                };
                self.charge_root_model(model, id, span)
            }
            Value::ModelList(list) => {
                self.charge_root_list(list.items().len(), span)?;
                for item in list.items() {
                    self.step(span)?;
                    let Value::Model(model) = item else {
                        return Err(internal_error("invalid domain model list", span));
                    };
                    self.charge_root_model(model, list.schema(), span)?;
                }
                Ok(())
            }
            Value::Wrapper(wrapper) => {
                if let Some(payload) = wrapper.payload() {
                    self.step(span)?;
                    self.charge_root_field(payload, payload.ty(), span)
                } else {
                    Ok(())
                }
            }
            _ => Err(internal_error("invalid nominal argument", span)),
        }
    }

    fn charge_root_model(
        &mut self,
        model: &RuntimeModel,
        id: crate::model_schema::ModelId,
        span: Span,
    ) -> Result<(), Diagnostic> {
        let program = self.program;
        let schema = program
            .models()
            .get(id)
            .ok_or_else(|| internal_error("invalid domain schema", span))?;
        for (position, field) in schema.fields().iter().enumerate() {
            self.step(span)?;
            let value = model
                .field(id, position)
                .filter(|value| value.ty() == field.ty())
                .ok_or_else(|| internal_error("invalid domain field", span))?;
            self.charge_root_field(value, field.ty(), span)?;
        }
        Ok(())
    }

    fn charge_root_field(&mut self, value: &Value, ty: Type, span: Span) -> Result<(), Diagnostic> {
        if value.ty() != ty {
            return Err(internal_error("invalid domain field", span));
        }
        match value {
            Value::Model(_) | Value::ModelList(_) | Value::Wrapper(_) => {
                self.charge_root_nominal(value, span)
            }
            _ => self.charge_root_data(value, true, span),
        }
    }

    fn statement(&mut self, statement: &CheckedStmt, depth: usize) -> Result<Flow, Diagnostic> {
        let depth = descend(depth, statement.span)?;
        self.step(statement.span)?;

        match &statement.kind {
            CheckedStmtKind::Ask {
                slot,
                action,
                name_span,
                input_type,
                prompt,
            } => {
                if let Some(prompt) = prompt {
                    let Value::Text(text) = self.expression(prompt, depth)? else {
                        return Err(internal_error("invalid checked input prompt", prompt.span));
                    };
                    self.emit_prompt(&text, prompt.span)?;
                }
                let value = self.read_input(*input_type, *name_span)?;
                self.store_slot(*slot, *action, *name_span, value)?;
            }
            CheckedStmtKind::Return(value) => {
                if self.active_calls == 0 {
                    return Err(internal_error(
                        "return outside executing function",
                        statement.span,
                    ));
                }
                let value = match value {
                    Some(value) => self.expression(value, depth)?,
                    None => Value::Unit,
                };
                return Ok(Flow::Return(value));
            }
            CheckedStmtKind::NominalWrapperBinding(binding) => {
                use crate::syntax::NominalWrapperInit;
                let span = statement.span;
                let value = match &binding.init {
                    NominalWrapperInit::Returned(value) => self.expression(value, depth)?,
                    init => {
                        let (active, payload) = match init {
                            NominalWrapperInit::None => (false, None),
                            NominalWrapperInit::Success(value)
                            | NominalWrapperInit::PresentOrReturned(value) => {
                                (true, Some(self.expression(value, depth)?))
                            }
                            NominalWrapperInit::Failure(value) => {
                                (false, Some(self.expression(value, depth)?))
                            }
                            NominalWrapperInit::Returned(_) => {
                                return Err(internal_error("invalid wrapper initializer", span));
                            }
                        };
                        Value::Wrapper(Box::new(RuntimeWrapper::new(
                            binding.kind,
                            active,
                            payload,
                            span,
                        )?))
                    }
                };
                if value.ty() != binding.kind.ty() {
                    return Err(internal_error("invalid wrapper binding", span));
                }
                self.control.checkpoint(span)?;
                self.store_slot(binding.slot, AssignmentKind::Create, span, value)?;
            }
            CheckedStmtKind::WrapperBinding(binding) => {
                let payload = binding
                    .payload
                    .as_ref()
                    .map(|(slot, value)| self.expression(value, depth).map(|value| (*slot, value)))
                    .transpose()?;
                self.control.checkpoint(statement.span)?;
                self.store_slot(
                    binding.flag,
                    AssignmentKind::Create,
                    statement.span,
                    Value::Bool(binding.active),
                )?;
                if let Some((slot, value)) = payload {
                    self.store_slot(slot, AssignmentKind::Create, statement.span, value)?;
                }
            }
            CheckedStmtKind::ModelBinding(binding) => {
                self.construct_local_model(binding, statement.span, depth)?;
            }
            CheckedStmtKind::ModelValueBinding(binding) => {
                let value = self.expression(&binding.value, depth)?;
                if value.ty() != binding.ty {
                    return Err(internal_error(
                        "invalid model return binding",
                        statement.span,
                    ));
                }
                self.control.checkpoint(statement.span)?;
                self.store_slot(binding.slot, AssignmentKind::Create, statement.span, value)?;
            }
            CheckedStmtKind::ModelListBinding(binding) => {
                self.construct_local_model_list(binding, statement.span, depth)?;
            }
            CheckedStmtKind::Assignment {
                slot,
                action,
                name_span,
                value,
            } => {
                let value = self.expression(value, depth)?;
                self.store_slot(*slot, *action, *name_span, value)?;
            }

            CheckedStmtKind::IndexAssignment {
                slot,
                name_span,
                index,
                value,
            } => {
                self.step(*name_span)?;
                let index_value = self.index_value(index, depth)?;

                // Check the index before evaluating the new item. No
                // mutation occurs until both index and value are valid.
                let position = match self.slots.get(slot.index()).and_then(Option::as_ref) {
                    Some(Value::List(list)) => list.checked_position(index_value, index.span)?,
                    Some(Value::ModelList(list)) => {
                        list.checked_position(index_value, index.span)?
                    }
                    _ => {
                        return Err(internal_error(
                            "invalid indexed assignment target",
                            *name_span,
                        ));
                    }
                };

                let value_span = value.span;
                let value = self.expression(value, depth)?;
                match self.slots.get_mut(slot.index()).and_then(Option::as_mut) {
                    Some(Value::List(list)) => {
                        list.replace(position, value, value_span)?;
                    }
                    Some(Value::ModelList(list)) => {
                        let old = list.set_item(position, value, value_span)?;
                        self.release_nominal(old, *name_span)?;
                    }
                    _ => {
                        return Err(internal_error(
                            "invalid indexed assignment target",
                            *name_span,
                        ));
                    }
                }
            }

            CheckedStmtKind::ListAction { .. } => {
                self.list_action(&statement.kind, statement.span, depth)?;
            }

            CheckedStmtKind::Call(expression) => {
                self.expression(expression, depth)?;
            }

            CheckedStmtKind::For {
                slot,
                name_span,
                iterable,
                body,
            } => {
                if matches!(iterable.ty, Type::ModelList(_)) {
                    return self.iterate_model_list(
                        *slot,
                        *name_span,
                        iterable,
                        body,
                        statement.span,
                        depth,
                    );
                }
                // Evaluate once. Move elements from the owned scalar-list snapshot.
                let Value::List(list) = self.expression(iterable, depth)? else {
                    return Err(internal_error("invalid checked iterable", iterable.span));
                };

                for item in list.into_items() {
                    self.step(statement.span)?;
                    let current = self
                        .slots
                        .get_mut(slot.index())
                        .ok_or_else(|| internal_error("invalid iteration slot", *name_span))?;
                    if current.is_some() {
                        return Err(internal_error(
                            "iteration slot already initialized",
                            *name_span,
                        ));
                    }
                    *current = Some(item);

                    // block() resets locals created in the body each time,
                    // including when control returns from the function.
                    let flow = self.block(body, depth)?;

                    let current = self
                        .slots
                        .get_mut(slot.index())
                        .ok_or_else(|| internal_error("invalid iteration slot", *name_span))?;
                    *current = None;
                    if matches!(&flow, Flow::Return(_)) {
                        return Ok(flow);
                    }
                }
            }

            CheckedStmtKind::If {
                branches,
                else_body,
            } => {
                for (condition, body) in branches {
                    match self.expression(condition, depth)? {
                        Value::Bool(true) => {
                            // Execute only the first selected branch.
                            return self.block(body, depth);
                        }

                        Value::Bool(false) => {}

                        _ => {
                            return Err(internal_error(
                                "conditional expression must be Bool",
                                condition.span,
                            ));
                        }
                    }
                }

                if let Some(body) = else_body {
                    return self.block(body, depth);
                }
            }
        }

        Ok(Flow::Continue)
    }

    /// The binding is immutable, so iterate its original sequence without
    /// materializing a second list. Each visited model is copied and charged
    /// independently; an early return never copies unvisited items.
    #[inline(never)]
    fn iterate_model_list(
        &mut self,
        slot: SlotId,
        name_span: Span,
        iterable: &CheckedExpr,
        body: &[CheckedStmt],
        span: Span,
        depth: usize,
    ) -> Result<Flow, Diagnostic> {
        self.step(iterable.span)?;
        // Borrowed path for a binding/field: copy each visited item only.
        if let Some(Value::ModelList(list)) = Self::expr_ref(&self.slots, iterable) {
            if iterable.ty != Type::ModelList(list.schema()) {
                return Err(internal_error("invalid model list iterable", iterable.span));
            }
            let length = list.items().len();
            for position in 0..length {
                self.step(span)?;
                let item = {
                    let Some(Value::ModelList(list)) = Self::expr_ref(&self.slots, iterable) else {
                        return Err(internal_error("missing model list iterable", iterable.span));
                    };
                    let item = list.items().get(position).ok_or_else(|| {
                        internal_error("invalid model list position", iterable.span)
                    })?;
                    Self::copy_value(
                        item,
                        self.limits,
                        &mut self.budget,
                        &mut self.tables,
                        &mut self.control,
                        iterable.span,
                    )?
                };
                let flow = self.iterate_model_item(slot, name_span, item, body, span, depth)?;
                if matches!(&flow, Flow::Return(_)) {
                    return Ok(flow);
                }
            }
            return Ok(Flow::Continue);
        }
        let value = self.expression(iterable, depth)?;
        let Value::ModelList(list) = value else {
            return Err(internal_error("invalid model list iterable", iterable.span));
        };
        if iterable.ty != Type::ModelList(list.schema()) {
            return Err(internal_error("invalid model list iterable", iterable.span));
        }
        let mut items = (*list).into_items().into_iter();
        while let Some(item) = items.next() {
            self.step(span)?;
            let flow = self.iterate_model_item(slot, name_span, item, body, span, depth)?;
            if matches!(&flow, Flow::Return(_)) {
                for other in items {
                    self.control.checkpoint(span)?;
                    self.release_nominal(other, span)?;
                }
                return Ok(flow);
            }
        }
        Ok(Flow::Continue)
    }

    fn iterate_model_item(
        &mut self,
        slot: SlotId,
        name_span: Span,
        item: Value,
        body: &[CheckedStmt],
        span: Span,
        depth: usize,
    ) -> Result<Flow, Diagnostic> {
        let current = self
            .slots
            .get_mut(slot.index())
            .ok_or_else(|| internal_error("invalid iteration slot", name_span))?;
        if current.is_some() {
            return Err(internal_error(
                "iteration slot already initialized",
                name_span,
            ));
        }
        *current = Some(item);
        let flow = self.block(body, depth)?;
        let current = self
            .slots
            .get_mut(slot.index())
            .ok_or_else(|| internal_error("invalid iteration slot", name_span))?;
        let Some(value) = current.take() else {
            return Err(internal_error("missing model iteration item", name_span));
        };
        self.release_nominal(value, span)?;
        Ok(flow)
    }

    /// Evaluate once in source order under the same ledger as scalar/list assignments.
    /// Do not publish any field before all initializer expressions have succeeded.
    #[inline(never)]
    fn construct_model(
        &mut self,
        model: crate::model_schema::ModelId,
        fields: &[crate::checker::CheckedModelField],
        span: Span,
        depth: usize,
    ) -> Result<Value, Diagnostic> {
        let mut values = Vec::new();
        values
            .try_reserve_exact(fields.len())
            .map_err(|_| limit_error("model field allocation failed", Some(span)))?;
        // Unit is only a private, unobservable initialization sentinel.
        // The checked schema contains no Unit fields.
        values.resize_with(fields.len(), || Value::Unit);
        for field in fields {
            self.control.checkpoint(field.name_span)?;
            let value = self.expression(&field.value, depth)?;
            if value.ty() != field.value.ty {
                return Err(internal_error(
                    "invalid model field runtime type",
                    field.name_span,
                ));
            }
            let target = values
                .get_mut(field.position)
                .ok_or_else(|| internal_error("invalid model field position", field.name_span))?;
            if !matches!(&*target, Value::Unit) {
                return Err(internal_error(
                    "duplicate runtime model field",
                    field.name_span,
                ));
            }
            *target = value;
        }
        let schema = self
            .program
            .models()
            .get(model)
            .ok_or_else(|| internal_error("invalid model schema", span))?;
        let value = RuntimeModel::new(schema, values, span)?;
        self.control.checkpoint(span)?;
        Ok(Value::Model(Box::new(value)))
    }

    #[inline(never)]
    fn construct_local_model(
        &mut self,
        binding: &crate::checker::CheckedModelBinding,
        span: Span,
        depth: usize,
    ) -> Result<(), Diagnostic> {
        if !self
            .slots
            .get(binding.slot.index())
            .is_some_and(Option::is_none)
        {
            return Err(internal_error("invalid model slot", span));
        }
        let value = self.construct_model(binding.model, &binding.fields, span, depth)?;
        self.store_slot(binding.slot, AssignmentKind::Create, span, value)
    }

    #[inline(never)]
    fn construct_local_model_list(
        &mut self,
        binding: &crate::checker::CheckedModelListBinding,
        span: Span,
        depth: usize,
    ) -> Result<(), Diagnostic> {
        if !self
            .slots
            .get(binding.slot.index())
            .is_some_and(Option::is_none)
            || self.program.models().get(binding.model).is_none()
        {
            return Err(internal_error("invalid model list slot or schema", span));
        }
        let mut items = allocate_list(
            binding.items.len(),
            self.limits.max_list_items,
            &mut self.budget.list_items,
            span,
        )?;
        for expression in &binding.items {
            self.control.checkpoint(expression.span)?;
            let value = self.expression(expression, depth)?;
            if value.ty() != Type::Model(binding.model) {
                return Err(internal_error(
                    "invalid runtime model list element",
                    expression.span,
                ));
            }
            items.push(value);
        }
        let list = RuntimeModelList::new(binding.model, items, span)?;
        self.control.checkpoint(span)?;
        self.store_slot(
            binding.slot,
            AssignmentKind::Create,
            span,
            Value::ModelList(Box::new(list)),
        )
    }

    fn store_slot(
        &mut self,
        slot: SlotId,
        action: AssignmentKind,
        span: Span,
        value: Value,
    ) -> Result<(), Diagnostic> {
        if matches!(value, Value::Unit) {
            return Err(internal_error("cannot store Unit", span));
        }
        let current = self
            .slots
            .get_mut(slot.index())
            .ok_or_else(|| internal_error("invalid variable slot", span))?;
        match action {
            AssignmentKind::Create if current.is_none() => {}
            AssignmentKind::Update
                if current.as_ref().is_some_and(|old| old.ty() == value.ty()) => {}
            AssignmentKind::Create => return Err(internal_error("slot already initialized", span)),
            AssignmentKind::Update => {
                return Err(internal_error("invalid slot update or type mismatch", span));
            }
        }
        *current = Some(value);
        Ok(())
    }

    fn emit_prompt(&mut self, text: &str, span: Span) -> Result<(), Diagnostic> {
        charge(
            &mut self.budget.console_output_bytes,
            text.len(),
            "runtime output limit exceeded",
            span,
        )?;
        self.host.write(text, span)
    }

    fn read_input(&mut self, ty: ScalarType, span: Span) -> Result<Value, Diagnostic> {
        let mut limit = self
            .limits
            .max_input_bytes
            .min(MAX_INPUT_BYTES)
            .min(self.budget.console_input_bytes.remaining());
        if ty == ScalarType::Text {
            // Limit the allocation itself, not just the resulting Value.
            limit = limit
                .min(self.limits.max_text_bytes)
                .min(self.budget.text_bytes.remaining());
        }
        let bytes = self.host.read(limit, span)?.ok_or_else(|| {
            Diagnostic::error(
                DiagnosticCode::EndOfInput,
                "end of input before a response",
                Some(span),
            )
        })?;

        // Recheck the bound even for a custom or misbehaving host.
        if bytes.len() > limit {
            return Err(limit_error(
                "runtime input size or cumulative budget exceeded",
                Some(span),
            ));
        }
        charge(
            &mut self.budget.console_input_bytes,
            bytes.len(),
            "runtime cumulative input budget exceeded",
            span,
        )?;
        if ty == ScalarType::Text {
            charge_text(
                bytes.len(),
                self.limits.max_text_bytes,
                &mut self.budget.text_bytes,
                span,
            )?;
        }
        parse_input(bytes, ty, span)
    }

    fn block(&mut self, statements: &[CheckedStmt], depth: usize) -> Result<Flow, Diagnostic> {
        let mut flow = Flow::Continue;
        let mut executed = statements.len();
        for (index, statement) in statements.iter().enumerate() {
            flow = self.statement(statement, depth)?;
            if matches!(&flow, Flow::Return(_)) {
                executed = index + 1;
                break;
            }
        }

        // Only variables created in the executed prefix of this block expire
        // here. Never traverse a large unexecuted suffix just to clear slots.
        // Updates to outer slots persist; nested blocks clean their own slots.
        for statement in &statements[..executed] {
            self.control.checkpoint(statement.span)?;
            if let CheckedStmtKind::WrapperBinding(binding) = &statement.kind {
                for slot in std::iter::once(binding.flag)
                    .chain(binding.payload.as_ref().map(|(slot, _)| *slot))
                {
                    let current = self.slots.get_mut(slot.index()).ok_or_else(|| {
                        internal_error("invalid wrapper block slot", statement.span)
                    })?;
                    *current = None;
                }
            }
            let nominal = match &statement.kind {
                CheckedStmtKind::ModelBinding(binding) => {
                    Some((binding.slot, Type::Model(binding.model)))
                }
                CheckedStmtKind::ModelValueBinding(binding) => Some((binding.slot, binding.ty)),
                CheckedStmtKind::NominalWrapperBinding(binding) => {
                    Some((binding.slot, binding.kind.ty()))
                }
                CheckedStmtKind::ModelListBinding(binding) => {
                    Some((binding.slot, Type::ModelList(binding.model)))
                }
                _ => None,
            };
            if let Some((slot, ty)) = nominal {
                let current = self
                    .slots
                    .get_mut(slot.index())
                    .ok_or_else(|| internal_error("invalid nominal block slot", statement.span))?;
                let value = current
                    .take()
                    .ok_or_else(|| internal_error("missing nominal block value", statement.span))?;
                if value.ty() != ty {
                    return Err(internal_error("invalid nominal block type", statement.span));
                }
                self.release_nominal(value, statement.span)?;
            }
            if let CheckedStmtKind::Assignment {
                slot,
                action: AssignmentKind::Create,
                name_span,
                ..
            }
            | CheckedStmtKind::Ask {
                slot,
                action: AssignmentKind::Create,
                name_span,
                ..
            } = &statement.kind
            {
                let current = self
                    .slots
                    .get_mut(slot.index())
                    .ok_or_else(|| internal_error("invalid block slot", *name_span))?;

                *current = None;
            }
        }

        Ok(flow)
    }

    fn expression(&mut self, expression: &CheckedExpr, depth: usize) -> Result<Value, Diagnostic> {
        let span = expression.span;

        let depth = descend(depth, span)?;
        self.step(span)?;

        let result = match &expression.kind {
            CheckedExprKind::Inspect { path, spec } => {
                self.inspect_document(path, spec, span, depth)?
            }
            CheckedExprKind::ShowDocument { slot, view } => {
                self.show_document_slot(*slot, *view, span)?;
                Value::Unit
            }
            CheckedExprKind::TableRead {
                schema,
                separator,
                path,
            } => self.table_read(*schema, *separator, path, span, depth)?,
            CheckedExprKind::TableReadXlsx {
                schema,
                sheet,
                path,
            } => self.table_read_xlsx(*schema, sheet, path, span, depth)?,
            CheckedExprKind::Classify(plan) => self.table_classify(plan, span)?,
            CheckedExprKind::Filter { table, predicate } => {
                self.table_filter(*table, predicate, span, depth)?
            }
            CheckedExprKind::Integer(value) => Value::Int(*value),
            CheckedExprKind::Float(value) => Value::Float(*value),

            CheckedExprKind::Text(value) => materialize_text(
                value,
                self.limits.max_text_bytes,
                &mut self.budget.text_bytes,
                span,
            )?,

            CheckedExprKind::Interpolated(parts) => self.interpolate(parts, span, depth)?,

            CheckedExprKind::Bool(value) => Value::Bool(*value),

            CheckedExprKind::List(items) => {
                let Type::List(element_type) = expression.ty else {
                    return Err(internal_error("invalid checked list type", span));
                };
                let mut values = allocate_list(
                    items.len(),
                    self.limits.max_list_items,
                    &mut self.budget.list_items,
                    span,
                )?;
                for item in items {
                    values.push(self.expression(item, depth)?);
                }
                Value::List(ListValue::new(element_type, values, span)?)
            }

            CheckedExprKind::Index { target, index } => self.read_index(target, index, depth)?,

            CheckedExprKind::ModelField(projection) => {
                self.read_model_field(projection, span, depth)?
            }
            CheckedExprKind::ModelConstruction(construction) => {
                self.construct_model(construction.model, &construction.fields, span, depth)?
            }
            CheckedExprKind::WrapperAccess(access) => self.read_wrapper(access, span, depth)?,
            CheckedExprKind::OptionalValue { kind, value } => {
                let payload = value
                    .as_ref()
                    .map(|value| self.expression(value, depth))
                    .transpose()?;
                Value::Wrapper(Box::new(RuntimeWrapper::new(
                    *kind,
                    payload.is_some(),
                    payload,
                    span,
                )?))
            }
            CheckedExprKind::ModelListLiteral { model, items } => {
                let mut values = allocate_list(
                    items.len(),
                    self.limits.max_list_items,
                    &mut self.budget.list_items,
                    span,
                )?;
                for item in items {
                    values.push(self.expression(item, depth)?);
                }
                Value::ModelList(Box::new(RuntimeModelList::new(*model, values, span)?))
            }
            CheckedExprKind::GuardedSlot(guard) => {
                let Value::Bool(active) = self.read_slot(guard.flag, span)? else {
                    return Err(internal_error("invalid wrapper flag", span));
                };
                if active != guard.expected {
                    return Err(Diagnostic::error(
                        DiagnosticCode::InvalidInput,
                        "optional/result payload is not available",
                        Some(span),
                    ));
                }
                let slot = guard
                    .payload
                    .ok_or_else(|| internal_error("missing active wrapper payload", span))?;
                self.read_slot(slot, span)?
            }
            CheckedExprKind::Variable(slot) => self.read_slot(*slot, span)?,

            CheckedExprKind::Unary { op, operand } => {
                let operand = self.expression(operand, depth)?;

                operand.unary(*op, span)?
            }

            CheckedExprKind::Binary { .. } => self.evaluate_binary_chain(expression, depth)?,

            CheckedExprKind::FunctionCall { callee, args } => {
                self.function_call(*callee, args, span, depth)?
            }
            CheckedExprKind::Call { callee, args } => {
                self.builtin_call(*callee, args, expression.ty, span, depth)?
            }
        };

        if result.ty() != expression.ty {
            return Err(internal_error("runtime expression type mismatch", span));
        }

        Ok(result)
    }

    // The root's depth and step were already charged by expression().
    // Suspend binary operations on a heap-backed work stack while
    // evaluating the left spine. Retain the logical depth of every node:
    // reducing native recursion must not enlarge the language budget.
    #[inline(never)]
    fn evaluate_binary_chain(
        &mut self,
        mut expression: &CheckedExpr,
        mut depth: usize,
    ) -> Result<Value, Diagnostic> {
        struct Pending<'a> {
            op: BinaryOp,
            left_span: Span,
            right: &'a CheckedExpr,
            span: Span,
            ty: Type,
            depth: usize,
        }

        let mut pending = Vec::new();
        let mut value = loop {
            let CheckedExprKind::Binary { op, left, right } = &expression.kind else {
                return Err(internal_error(
                    "expected checked binary expression",
                    expression.span,
                ));
            };
            pending.push(Pending {
                op: *op,
                left_span: left.span,
                right,
                span: expression.span,
                ty: expression.ty,
                depth,
            });
            if matches!(&left.kind, CheckedExprKind::Binary { .. }) {
                depth = descend(depth, left.span)?;
                self.step(left.span)?;
                expression = left;
            } else {
                break self.expression(left, depth)?;
            }
        };

        while let Some(Pending {
            op,
            left_span,
            right,
            span,
            ty,
            depth,
        }) = pending.pop()
        {
            self.control.checkpoint(span)?;
            // Each suspended operation is completed before its enclosing
            // operation. Short circuit never visits its skipped right side.
            value = if matches!(op, BinaryOp::And | BinaryOp::Or) {
                let Value::Bool(left_value) = value else {
                    return Err(internal_error("logical operand must be Bool", left_span));
                };
                let short_circuit =
                    (op == BinaryOp::And && !left_value) || (op == BinaryOp::Or && left_value);
                if short_circuit {
                    Value::Bool(left_value)
                } else {
                    let right_value = self.expression(right, depth)?;
                    Value::Bool(left_value).binary(
                        op,
                        right_value,
                        span,
                        self.limits.max_text_bytes,
                    )?
                }
            } else {
                let right_value = self.expression(right, depth)?;
                if let (BinaryOp::Add, Value::Text(left_text), Value::Text(right_text)) =
                    (op, &value, &right_value)
                {
                    let length = left_text
                        .len()
                        .checked_add(right_text.len())
                        .ok_or_else(|| limit_error("text size overflow", Some(span)))?;
                    charge_text(
                        length,
                        self.limits.max_text_bytes,
                        &mut self.budget.text_bytes,
                        span,
                    )?;
                }
                value.binary(op, right_value, span, self.limits.max_text_bytes)?
            };

            // This check was previously done on return from each
            // recursive expression frame, including the inner binaries.
            if value.ty() != ty {
                return Err(internal_error("runtime expression type mismatch", span));
            }
        }
        Ok(value)
    }

    // Keep host-call dispatch and its temporaries out of recursive scalar
    // evaluator frames. The caller still charges its step and checks type.
    #[inline(never)]
    fn builtin_call(
        &mut self,
        callee: Builtin,
        args: &[CheckedExpr],
        expected: Type,
        span: Span,
        depth: usize,
    ) -> Result<Value, Diagnostic> {
        let spec = callee.spec();
        if !spec.accepts_signature(args.iter().map(|argument| argument.ty), expected) {
            return Err(internal_error("invalid checked builtin signature", span));
        }
        Ok(match callee {
            // Only an explicitly installed, preflighted file session can authorize file calls.
            // The ordinary execution path still fails closed.
            Builtin::Read | Builtin::Save => self.file_call(callee, args, span, depth)?,
            Builtin::Show => {
                let [argument] = args else {
                    return Err(internal_error("invalid checked show signature", span));
                };

                let value = self.expression(argument, depth)?;

                self.emit(value, span)?;

                Value::Unit
            }

            Builtin::Len => {
                let [argument] = args else {
                    return Err(internal_error("invalid checked len signature", span));
                };
                if let Some(length) = self.direct_list_length(argument)? {
                    let length = i64::try_from(length).map_err(|_| {
                        Diagnostic::error(
                            DiagnosticCode::ArithmeticOverflow,
                            "list length exceeds Int range",
                            Some(span),
                        )
                    })?;
                    Value::Int(length)
                } else {
                    match self.expression(argument, depth)? {
                        Value::List(list) => {
                            let length = i64::try_from(list.items().len()).map_err(|_| {
                                Diagnostic::error(
                                    DiagnosticCode::ArithmeticOverflow,
                                    "list length exceeds Int range",
                                    Some(span),
                                )
                            })?;
                            Value::Int(length)
                        }
                        Value::ModelList(list) => {
                            let length = i64::try_from(list.items().len()).map_err(|_| {
                                Diagnostic::error(
                                    DiagnosticCode::ArithmeticOverflow,
                                    "list length exceeds Int range",
                                    Some(span),
                                )
                            })?;
                            Value::Int(length)
                        }
                        Value::Table(table) => Value::Int(
                            self.tables
                                .len(&table.value)
                                .map_err(|e| table_error(e, span))?,
                        ),
                        _ => return Err(internal_error("invalid checked len argument", span)),
                    }
                }
            }
            #[cfg(test)]
            Builtin::Rf06Probe => {
                let [number, enabled] = args else {
                    return Err(internal_error("invalid checked probe signature", span));
                };
                let number = self.expression(number, depth)?;
                let enabled = self.expression(enabled, depth)?;
                let (Value::Int(number), Value::Bool(enabled)) = (number, enabled) else {
                    return Err(internal_error("invalid checked probe arguments", span));
                };
                Value::Int(if enabled { number } else { 0 })
            }
        })
    }

    fn direct_list_length(&mut self, argument: &CheckedExpr) -> Result<Option<usize>, Diagnostic> {
        let Some(value) = Self::expr_ref(&self.slots, argument) else {
            return Ok(None);
        };
        let length = match value {
            Value::List(list) => list.items().len(),
            Value::ModelList(list) => list.items().len(),
            _ => return Ok(None),
        };
        if value.ty() != argument.ty {
            return Err(internal_error(
                "invalid checked len argument type",
                argument.span,
            ));
        }
        self.step(argument.span)?;
        Ok(Some(length))
    }

    #[inline(never)]
    fn list_action(
        &mut self,
        kind: &CheckedStmtKind,
        span: Span,
        depth: usize,
    ) -> Result<(), Diagnostic> {
        let CheckedStmtKind::ListAction {
            slot,
            name_span,
            action,
            action_span,
            argument,
        } = kind
        else {
            return Err(internal_error("invalid list action statement", span));
        };
        let (slot, name_span, action, action_span) = (*slot, *name_span, *action, *action_span);
        self.step(name_span)?;
        let (length, element_type) = match self.slots.get(slot.index()).and_then(Option::as_ref) {
            Some(Value::List(list)) => (list.items().len(), Type::from_scalar(list.element_type())),
            Some(Value::ModelList(list)) => (list.items().len(), Type::Model(list.schema())),
            _ => return Err(internal_error("invalid list action target", name_span)),
        };

        match action {
            ListActionKind::Add => {
                if length >= self.limits.max_list_items {
                    return Err(limit_error("runtime list size limit exceeded", Some(span)));
                }
                let item = self.expression(argument, depth)?;
                if item.ty() != element_type {
                    return Err(internal_error("invalid checked list add item", action_span));
                }
                charge(
                    &mut self.budget.list_items,
                    1,
                    "runtime cumulative list budget exceeded",
                    span,
                )?;
                self.step(action_span)?;
                self.control.checkpoint(span)?;
                match self.slots.get_mut(slot.index()).and_then(Option::as_mut) {
                    Some(Value::List(list)) => list.push(item, span),
                    Some(Value::ModelList(list)) => list.push(item, span),
                    _ => Err(internal_error("invalid list action target", name_span)),
                }
            }
            ListActionKind::Remove => {
                let index = self.index_value(argument, depth)?;
                let position = match self.slots.get(slot.index()).and_then(Option::as_ref) {
                    Some(Value::List(list)) => list.checked_position(index, argument.span)?,
                    Some(Value::ModelList(list)) => list.checked_position(index, argument.span)?,
                    _ => return Err(internal_error("invalid list action target", name_span)),
                };
                let shifted = length - position - 1;
                charge(
                    &mut self.budget.steps,
                    shifted,
                    "runtime execution step limit exceeded",
                    span,
                )?;
                self.step(action_span)?;
                self.control.checkpoint(span)?;
                let old = match self.slots.get_mut(slot.index()).and_then(Option::as_mut) {
                    Some(Value::List(list)) => list.remove(position, span)?,
                    Some(Value::ModelList(list)) => list.remove(position, span)?,
                    _ => return Err(internal_error("invalid list action target", name_span)),
                };
                self.release_transition_item(old, span)
            }
        }
    }

    fn release_transition_item(&mut self, value: Value, span: Span) -> Result<(), Diagnostic> {
        match value {
            Value::Model(_) | Value::ModelList(_) | Value::Wrapper(_) => {
                self.release_nominal(value, span)
            }
            _ => Ok(()),
        }
    }

    fn file_call(
        &mut self,
        callee: Builtin,
        args: &[CheckedExpr],
        span: Span,
        depth: usize,
    ) -> Result<Value, Diagnostic> {
        self.host.require_files(span)?;
        // The authorized host checks the actual path against the private
        // per-site plan and the concrete scope immediately before the effect.
        match (callee, args) {
            (Builtin::Read, [path]) => {
                let Value::Text(path) = self.expression(path, depth)? else {
                    return Err(internal_error("invalid read path type", span));
                };
                let max_bytes = self
                    .limits
                    .max_text_bytes
                    .min(self.budget.text_bytes.remaining());
                let text = self.host.read_file(&path, max_bytes, span)?;
                charge_text(
                    text.len(),
                    self.limits.max_text_bytes,
                    &mut self.budget.text_bytes,
                    span,
                )?;
                Ok(Value::Text(text))
            }
            (Builtin::Save, [content, path]) => {
                let content = self.expression(content, depth)?;
                let Value::Text(path) = self.expression(path, depth)? else {
                    return Err(internal_error("invalid save path type", span));
                };
                let text = match content {
                    Value::Text(text) => text,
                    Value::Table(table) => self.table_encode(&table, &path, span)?,
                    _ => return Err(internal_error("invalid save content type", span)),
                };
                self.host.save_file(&path, text, span)?;
                Ok(Value::Unit)
            }
            _ => Err(internal_error("invalid checked filesystem call", span)),
        }
    }

    #[inline(never)]
    fn inspect_document(
        &mut self,
        path: &CheckedExpr,
        spec: &InspectionSpec,
        span: Span,
        depth: usize,
    ) -> Result<Value, Diagnostic> {
        self.host.require_files(span)?;
        let Value::Text(path) = self.expression(path, depth)? else {
            return Err(internal_error("invalid document path", span));
        };
        if !spec.target().accepts(&path) {
            return Err(Diagnostic::error(
                DiagnosticCode::CapabilityDenied,
                "invalid inspection extension or option",
                Some(span),
            ));
        }
        let max_bytes = self
            .limits
            .max_text_bytes
            .min(self.budget.text_bytes.remaining())
            .min(self.tables.remaining().input_bytes)
            .min(crate::table::MAX_INPUT_BYTES);
        let value = if path.ends_with(".xlsx") {
            let sheet = match spec {
                InspectionSpec::Sheet(name) => Some(name.as_ref()),
                InspectionSpec::Auto => None,
                InspectionSpec::Csv(_) => {
                    return Err(internal_error("invalid checked XLSX inspection", span));
                }
            };
            let bytes = self.host.read_xlsx(&path, max_bytes, span)?;
            charge_text(
                bytes.len(),
                self.limits.max_text_bytes,
                &mut self.budget.text_bytes,
                span,
            )?;
            self.tables.inspect_xlsx(&bytes, sheet)
        } else {
            let text = self.host.read_file(&path, max_bytes, span)?;
            charge_text(
                text.len(),
                self.limits.max_text_bytes,
                &mut self.budget.text_bytes,
                span,
            )?;
            match spec {
                InspectionSpec::Csv(separator) => {
                    self.tables.inspect_csv(text.as_bytes(), *separator)
                }
                InspectionSpec::Auto if path.ends_with(".csv") => self
                    .tables
                    .inspect_csv(text.as_bytes(), Separator::default()),
                InspectionSpec::Auto => self.tables.inspect_json(text.as_bytes()),
                InspectionSpec::Sheet(_) => {
                    return Err(internal_error("invalid checked inspection", span));
                }
            }
        }
        .map_err(|e| table_error(e, span))?;
        Ok(Value::Document(value))
    }

    #[inline(never)]
    fn show_document_slot(
        &mut self,
        slot: SlotId,
        view: DocumentView,
        span: Span,
    ) -> Result<(), Diagnostic> {
        let Some(Value::Document(value)) = self.slots.get(slot.index()).and_then(Option::as_ref)
        else {
            return Err(internal_error("invalid checked document binding", span));
        };
        let text = self
            .tables
            .show_document(value, view, self.budget.console_output_bytes.remaining())
            .map_err(|e| table_error(e, span))?;
        charge(
            &mut self.budget.console_output_bytes,
            text.len(),
            "runtime output limit exceeded",
            span,
        )?;
        self.host.write(&text, span)
    }

    #[inline(never)]
    fn table_read(
        &mut self,
        schema: SchemaId,
        separator: Option<Separator>,
        path: &CheckedExpr,
        span: Span,
        depth: usize,
    ) -> Result<Value, Diagnostic> {
        self.host.require_files(span)?;
        let Value::Text(path) = self.expression(path, depth)? else {
            return Err(internal_error("invalid table read path", span));
        };
        let target = if separator.is_some() {
            TableTarget::ReadWithSeparator
        } else {
            TableTarget::ReadDefault
        };
        // Revalidate the options before any actual host read. The private
        // site proof and the file port independently enforce authorization.
        if !target.accepts(&path) {
            return Err(Diagnostic::error(
                DiagnosticCode::CapabilityDenied,
                "invalid table read extension or separator",
                Some(span),
            ));
        }
        let format = TableFormat::from_path(&path)
            .ok_or_else(|| internal_error("missing checked table format", span))?;
        let schema_value = self
            .program
            .table_schema(schema)
            .ok_or_else(|| internal_error("invalid table schema", span))?;
        let max_bytes = self
            .limits
            .max_text_bytes
            .min(self.budget.text_bytes.remaining())
            .min(self.tables.remaining().input_bytes)
            .min(crate::table::MAX_INPUT_BYTES);
        let text = self.host.read_file(&path, max_bytes, span)?;
        charge_text(
            text.len(),
            self.limits.max_text_bytes,
            &mut self.budget.text_bytes,
            span,
        )?;
        let value = match format {
            TableFormat::Json => self
                .tables
                .decode_json(text.as_bytes(), schema_value.clone()),
            TableFormat::Csv => self.tables.decode(
                text.as_bytes(),
                schema_value.clone(),
                separator.unwrap_or_default(),
            ),
        }
        .map_err(|e| table_error(e, span))?;
        Ok(Value::Table(Box::new(RuntimeTable { schema, value })))
    }

    #[inline(never)]
    fn table_read_xlsx(
        &mut self,
        schema: SchemaId,
        sheet: &str,
        path: &CheckedExpr,
        span: Span,
        depth: usize,
    ) -> Result<Value, Diagnostic> {
        self.host.require_files(span)?;
        let Value::Text(path) = self.expression(path, depth)? else {
            return Err(internal_error("invalid XLSX read path", span));
        };
        if !TableTarget::ReadXlsx.accepts(&path) {
            return Err(Diagnostic::error(
                DiagnosticCode::CapabilityDenied,
                "sheet: requires a .xlsx table read target",
                Some(span),
            ));
        }
        let schema_value = self
            .program
            .table_schema(schema)
            .ok_or_else(|| internal_error("invalid table schema", span))?;
        let max_bytes = self
            .limits
            .max_text_bytes
            .min(self.budget.text_bytes.remaining())
            .min(self.tables.remaining().input_bytes)
            .min(crate::table::MAX_INPUT_BYTES);
        let bytes = self.host.read_xlsx(&path, max_bytes, span)?;
        charge_text(
            bytes.len(),
            self.limits.max_text_bytes,
            &mut self.budget.text_bytes,
            span,
        )?;
        let value = self
            .tables
            .decode_xlsx(&bytes, sheet, schema_value.clone())
            .map_err(|e| table_error(e, span))?;
        Ok(Value::Table(Box::new(RuntimeTable { schema, value })))
    }

    #[inline(never)]
    fn table_filter(
        &mut self,
        slot: SlotId,
        predicate: &crate::checker::CheckedTableEquality,
        span: Span,
        depth: usize,
    ) -> Result<Value, Diagnostic> {
        let constant = self.expression(&predicate.constant, depth)?;
        let literal = match &constant {
            Value::Int(n) => Cell::Int(*n),
            Value::Float(n) => Cell::Float(*n),
            Value::Text(text) => Cell::Text(text),
            Value::Bool(b) => Cell::Bool(*b),
            _ => return Err(internal_error("invalid checked filter literal", span)),
        };
        let Some(Value::Table(table)) = self.slots.get(slot.index()).and_then(Option::as_ref)
        else {
            return Err(internal_error("invalid checked filter source", span));
        };
        let value = self
            .tables
            .filter_eq(&table.value, predicate.column, literal)
            .map_err(|e| table_error(e, span))?;
        Ok(Value::Table(Box::new(RuntimeTable {
            schema: table.schema,
            value,
        })))
    }

    #[inline(never)]
    fn table_classify(
        &mut self,
        plan: &crate::ai::CheckedClassify,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        let session = self.host.ai_session(span)?;
        let Some(Value::Table(table)) = self.slots.get(plan.table.index()).and_then(Option::as_ref)
        else {
            return Err(internal_error("invalid checked AI source", span));
        };
        let expected = self
            .program
            .table_schema(plan.output_schema)
            .ok_or_else(|| internal_error("invalid checked AI result schema", span))?;
        let value = self
            .tables
            .classify(&table.value, plan, expected, session)
            .map_err(|error| table_error(error, span))?;
        Ok(Value::Table(Box::new(RuntimeTable {
            schema: plan.output_schema,
            value,
        })))
    }

    #[inline(never)]
    fn table_encode(
        &mut self,
        table: &RuntimeTable,
        path: &str,
        span: Span,
    ) -> Result<String, Diagnostic> {
        let format = TableFormat::from_path(path).ok_or_else(|| {
            Diagnostic::error(
                DiagnosticCode::CapabilityDenied,
                "table save target must end in .csv or .json",
                Some(span),
            )
        })?;
        let max_bytes = self
            .limits
            .max_text_bytes
            .min(self.budget.text_bytes.remaining());
        let bytes = match format {
            TableFormat::Csv => {
                self.tables
                    .encode_bounded(&table.value, Separator::default(), max_bytes)
            }
            TableFormat::Json => self.tables.encode_json_bounded(&table.value, max_bytes),
        }
        .map_err(|e| table_error(e, span))?;
        charge_text(
            bytes.len(),
            self.limits.max_text_bytes,
            &mut self.budget.text_bytes,
            span,
        )?;
        String::from_utf8(bytes).map_err(|_| internal_error("invalid encoded table UTF-8", span))
    }

    fn function_call(
        &mut self,
        callee: FunctionId,
        args: &[CheckedExpr],
        span: Span,
        depth: usize,
    ) -> Result<Value, Diagnostic> {
        // Copy only the immutable program reference, not the function
        // body, so evaluation can borrow the interpreter mutably.
        let program = self.program;
        let function = program
            .functions()
            .get(callee.index())
            .ok_or_else(|| internal_error("invalid function reference", span))?;

        if function.id() != callee {
            return Err(internal_error("invalid checked function signature", span));
        }
        let (mut slots, body_depth) =
            self.prepare_function_frame(function, args.len(), span, depth)?;

        // Evaluate arguments exactly once, left to right, in the caller.
        // Move their owned values into slots; reads of existing Text/List/Model
        // values already charge their copies in expression()/read_slot().
        for (index, argument) in args.iter().enumerate() {
            let value = self.expression(argument, depth)?;
            Self::push_function_argument(function, &mut slots, index, value, argument.span)?;
        }
        self.execute_function_frame(function, slots, span, body_depth)
    }

    fn prepare_function_frame(
        &mut self,
        function: &CheckedFunction,
        argument_count: usize,
        span: Span,
        depth: usize,
    ) -> Result<(Vec<Option<Value>>, usize), Diagnostic> {
        self.control.checkpoint(span)?;
        if argument_count != function.parameter_types().len()
            || argument_count > function.slot_types().len()
        {
            return Err(internal_error("invalid checked function signature", span));
        }
        if self.active_calls >= self.limits.max_call_depth.min(MAX_CALL_DEPTH) {
            return Err(limit_error(
                "runtime function call depth limit exceeded",
                Some(span),
            ));
        }

        // Account for the extra native frames used to enter/leave a call.
        // The same evaluation descent budget applies to caller and callee.
        let body_depth = descend(descend(depth, span)?, span)?;
        let slot_count = function.slot_types().len();
        // Clearing and reserving a large frame repeatedly is work even if
        // most of its locals are never reached. Charge it before allocation.
        charge(
            &mut self.budget.steps,
            function.logical_slot_count(),
            "runtime execution step limit exceeded while allocating function frame",
            span,
        )?;
        let mut slots = Vec::new();
        slots
            .try_reserve_exact(slot_count)
            .map_err(|_| limit_error("unable to allocate function frame", Some(span)))?;

        Ok((slots, body_depth))
    }

    fn push_function_argument(
        function: &CheckedFunction,
        slots: &mut Vec<Option<Value>>,
        index: usize,
        value: Value,
        span: Span,
    ) -> Result<(), Diagnostic> {
        let expected = function.parameter_types().get(index);
        if expected != Some(&value.ty()) || function.slot_types().get(index) != expected {
            return Err(internal_error("invalid runtime argument type", span));
        }
        slots.push(Some(value));
        Ok(())
    }

    fn execute_function_frame(
        &mut self,
        function: &CheckedFunction,
        mut slots: Vec<Option<Value>>,
        span: Span,
        body_depth: usize,
    ) -> Result<Value, Diagnostic> {
        self.control.checkpoint(span)?;
        slots.resize_with(function.slot_types().len(), || None);

        let caller_slots = std::mem::replace(&mut self.slots, slots);
        self.active_calls += 1;
        self.budget.enter_frame(self.active_calls);
        let flow = self.block(function.statements(), body_depth);
        // Restore the caller on success or failure. All budgets and the
        // output host remain shared; only variable slots are exchanged.
        self.active_calls -= 1;
        let mut finished_slots = std::mem::replace(&mut self.slots, caller_slots);

        let value = match flow? {
            Flow::Continue => Value::Unit,
            Flow::Return(value) => value,
        };
        if value.ty() != function.return_type() {
            return Err(internal_error("invalid runtime function return type", span));
        }
        // Model parameters are now owned by the completed frame. Preserve
        // cooperative cleanup between fields before publishing the return.
        for (ty, slot) in function.parameter_types().iter().zip(&mut finished_slots) {
            if matches!(
                ty,
                Type::Model(_)
                    | Type::ModelList(_)
                    | Type::OptionalScalar(_)
                    | Type::OptionalModel(_)
                    | Type::OptionalModelList(_)
                    | Type::ResultModel(_)
                    | Type::ResultModelList(_)
                    | Type::ResultModelError(_)
                    | Type::ResultModelListError(_)
            ) {
                let value = slot
                    .take()
                    .ok_or_else(|| internal_error("invalid nominal parameter slot", span))?;
                if value.ty() != *ty {
                    return Err(internal_error("invalid nominal parameter type", span));
                }
                self.release_nominal(value, span)?;
            }
        }
        Ok(value)
    }

    /// Cooperatively release nominal data owned by a completed scope.
    fn release_nominal(&mut self, value: Value, span: Span) -> Result<(), Diagnostic> {
        match value {
            Value::Model(model) => {
                for field in (*model).into_fields() {
                    self.control.checkpoint(span)?;
                    match field {
                        Value::Model(_) | Value::ModelList(_) | Value::Wrapper(_) => {
                            self.release_nominal(field, span)?
                        }
                        _ => drop(field),
                    }
                }
            }
            Value::ModelList(list) => {
                for item in (*list).into_items() {
                    self.control.checkpoint(span)?;
                    self.release_nominal(item, span)?;
                }
            }
            Value::Wrapper(wrapper) => {
                if let Some(payload) = wrapper.into_payload() {
                    self.control.checkpoint(span)?;
                    match payload {
                        Value::Model(_) | Value::ModelList(_) | Value::Wrapper(_) => {
                            self.release_nominal(payload, span)?
                        }
                        _ => drop(payload),
                    }
                }
            }
            _ => return Err(internal_error("invalid nominal cleanup value", span)),
        }
        Ok(())
    }

    fn index_value(&mut self, index: &CheckedExpr, depth: usize) -> Result<i64, Diagnostic> {
        let Value::Int(value) = self.expression(index, depth)? else {
            return Err(internal_error("invalid checked index type", index.span));
        };
        Ok(value)
    }

    fn read_index(
        &mut self,
        target: &CheckedExpr,
        index: &CheckedExpr,
        depth: usize,
    ) -> Result<Value, Diagnostic> {
        if matches!(
            &target.kind,
            CheckedExprKind::Variable(_) | CheckedExprKind::ModelField(_)
        ) {
            // Direct indexing reads only the selected scalar, not a full
            // copy of the list, including a list held inside an immutable model.
            self.step(target.span)?;
            let numeric = self.index_value(index, depth)?;
            let value = Self::expr_ref(&self.slots, target);
            if let Some(Value::ModelList(list)) = value {
                let position = list.checked_position(numeric, index.span)?;
                let item = list
                    .items()
                    .get(position)
                    .ok_or_else(|| internal_error("invalid model list position", index.span))?;
                if item.ty() != Type::Model(list.schema()) {
                    return Err(internal_error("invalid model list item", target.span));
                }
                return Self::copy_value(
                    item,
                    self.limits,
                    &mut self.budget,
                    &mut self.tables,
                    &mut self.control,
                    target.span,
                );
            }
            let Some(Value::List(list)) = value else {
                return Err(internal_error("invalid indexed variable", target.span));
            };
            let position = list.checked_position(numeric, index.span)?;
            let item = list
                .items()
                .get(position)
                .ok_or_else(|| internal_error("invalid checked list position", index.span))?;
            return match item {
                Value::Int(value) => Ok(Value::Int(*value)),
                Value::Float(value) => Ok(Value::Float(*value)),
                Value::Bool(value) => Ok(Value::Bool(*value)),
                Value::Text(value) => materialize_text(
                    value,
                    self.limits.max_text_bytes,
                    &mut self.budget.text_bytes,
                    target.span,
                ),
                _ => Err(internal_error("invalid list element", target.span)),
            };
        }

        // Temporary list values are evaluated normally; move the selected
        // element out of the owned list, without creating another copy.
        let value = self.expression(target, depth)?;
        let numeric = self.index_value(index, depth)?;
        match value {
            Value::List(list) => {
                let position = list.checked_position(numeric, index.span)?;
                list.into_items()
                    .into_iter()
                    .nth(position)
                    .ok_or_else(|| internal_error("invalid checked list position", index.span))
            }
            Value::ModelList(list) => {
                let position = list.checked_position(numeric, index.span)?;
                let mut items = (*list).into_items();
                let item = items.swap_remove(position);
                for other in items {
                    self.control.checkpoint(target.span)?;
                    self.release_nominal(other, target.span)?;
                }
                Ok(item)
            }
            _ => Err(internal_error(
                "invalid checked indexed expression",
                target.span,
            )),
        }
    }

    fn interpolate(
        &mut self,
        parts: &[TextPart<CheckedExpr>],
        span: Span,
        depth: usize,
    ) -> Result<Value, Diagnostic> {
        let mut text = String::new();

        for part in parts {
            self.step(span)?;
            match part {
                TextPart::Literal(value) => append_interpolation(
                    &mut text,
                    value,
                    self.limits.max_text_bytes,
                    &mut self.budget.text_bytes,
                    span,
                )?,
                TextPart::Value(expression) => {
                    let value = match self.expression(expression, depth)? {
                        Value::Int(value) => value.to_string(),
                        Value::Float(value) => value.to_string(),
                        Value::Bool(value) => value.to_string(),
                        Value::Text(value) => value,
                        _ => {
                            return Err(internal_error(
                                "invalid interpolation value",
                                expression.span,
                            ));
                        }
                    };
                    append_interpolation(
                        &mut text,
                        &value,
                        self.limits.max_text_bytes,
                        &mut self.budget.text_bytes,
                        expression.span,
                    )?;
                }
            }
        }

        Ok(Value::Text(text))
    }

    fn expr_ref<'slot>(
        slots: &'slot [Option<Value>],
        expression: &CheckedExpr,
    ) -> Option<&'slot Value> {
        match &expression.kind {
            CheckedExprKind::Variable(slot) => slots.get(slot.index()).and_then(Option::as_ref),
            CheckedExprKind::ModelField(projection) => {
                let Value::Model(model) = Self::expr_ref(slots, &projection.target)? else {
                    return None;
                };
                let value = model.field(projection.model, projection.position)?;
                (value.ty() == projection.ty).then_some(value)
            }
            CheckedExprKind::Index { target, index } => {
                let CheckedExprKind::Integer(position) = index.kind else {
                    return None;
                };
                let position = usize::try_from(position).ok()?;
                match Self::expr_ref(slots, target)? {
                    Value::List(list) => list.items().get(position),
                    Value::ModelList(list) => list.items().get(position),
                    _ => None,
                }
            }
            CheckedExprKind::WrapperAccess(access)
                if access.inspection == crate::resolve::WrapperInspection::Success =>
            {
                let Value::Wrapper(wrapper) = Self::expr_ref(slots, &access.target)? else {
                    return None;
                };
                if wrapper.kind() != access.kind || !wrapper.active() {
                    return None;
                }
                wrapper.payload()
            }
            _ => None,
        }
    }

    fn model_field_ref<'slot>(
        slots: &'slot [Option<Value>],
        projection: &CheckedModelProjection,
    ) -> Option<&'slot Value> {
        let Value::Model(model) = Self::expr_ref(slots, &projection.target)? else {
            return None;
        };
        let value = model.field(projection.model, projection.position)?;
        (value.ty() == projection.ty).then_some(value)
    }

    fn read_model_field(
        &mut self,
        projection: &CheckedModelProjection,
        span: Span,
        depth: usize,
    ) -> Result<Value, Diagnostic> {
        if let Some(value) = Self::model_field_ref(&self.slots, projection) {
            return Self::copy_value(
                value,
                self.limits,
                &mut self.budget,
                &mut self.tables,
                &mut self.control,
                span,
            );
        }
        // Target is a temporary (call/index/construction): evaluate once and
        // move the field out. The target evaluation already charged its copy.
        let target = self.expression(&projection.target, depth)?;
        let Value::Model(model) = target else {
            return Err(internal_error("invalid model projection target", span));
        };
        if model.field(projection.model, projection.position).is_none() {
            return Err(internal_error("invalid model projection field", span));
        }
        let mut fields = (*model).into_fields();
        let value = fields.swap_remove(projection.position);
        for other in fields {
            self.control.checkpoint(span)?;
            drop(other);
        }
        if value.ty() != projection.ty {
            return Err(internal_error("invalid model projection type", span));
        }
        Ok(value)
    }

    fn read_wrapper(
        &mut self,
        access: &CheckedWrapperAccess,
        span: Span,
        depth: usize,
    ) -> Result<Value, Diagnostic> {
        use crate::resolve::WrapperInspection;
        if let Some(Value::Wrapper(wrapper)) = Self::expr_ref(&self.slots, &access.target) {
            if wrapper.kind() != access.kind {
                return Err(internal_error("invalid wrapper kind", span));
            }
            if access.inspection == WrapperInspection::Active {
                return Ok(Value::Bool(wrapper.active()));
            }
            if wrapper.active() != (access.inspection == WrapperInspection::Success) {
                return Err(Diagnostic::error(
                    DiagnosticCode::InvalidInput,
                    "optional/result payload is not available",
                    Some(span),
                ));
            }
            let payload = wrapper
                .payload()
                .ok_or_else(|| internal_error("missing active wrapper payload", span))?;
            return Self::copy_value(
                payload,
                self.limits,
                &mut self.budget,
                &mut self.tables,
                &mut self.control,
                span,
            );
        }
        let target = self.expression(&access.target, depth)?;
        let Value::Wrapper(wrapper) = target else {
            return Err(internal_error("invalid wrapper target", span));
        };
        if wrapper.kind() != access.kind {
            return Err(internal_error("invalid wrapper kind", span));
        }
        if access.inspection == WrapperInspection::Active {
            return Ok(Value::Bool(wrapper.active()));
        }
        if wrapper.active() != (access.inspection == WrapperInspection::Success) {
            return Err(Diagnostic::error(
                DiagnosticCode::InvalidInput,
                "optional/result payload is not available",
                Some(span),
            ));
        }
        wrapper
            .into_payload()
            .ok_or_else(|| internal_error("missing active wrapper payload", span))
    }

    fn read_slot(&mut self, slot: SlotId, span: Span) -> Result<Value, Diagnostic> {
        let value = self
            .slots
            .get(slot.index())
            .and_then(Option::as_ref)
            .ok_or_else(|| internal_error("uninitialized or invalid runtime slot", span))?;
        Self::copy_value(
            value,
            self.limits,
            &mut self.budget,
            &mut self.tables,
            &mut self.control,
            span,
        )
    }

    fn copy_value(
        value: &Value,
        limits: RuntimeLimits,
        budget: &mut BudgetLedger,
        tables: &mut TableRuntime,
        control: &mut EvaluationControl<'_>,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        match value {
            Value::Int(value) => Ok(Value::Int(*value)),
            Value::Float(value) => Ok(Value::Float(*value)),

            Value::Bool(value) => Ok(Value::Bool(*value)),

            Value::Text(value) => {
                materialize_text(value, limits.max_text_bytes, &mut budget.text_bytes, span)
            }

            Value::List(list) => {
                let mut items = allocate_list(
                    list.items().len(),
                    limits.max_list_items,
                    &mut budget.list_items,
                    span,
                )?;
                charge(
                    &mut budget.steps,
                    list.items().len(),
                    "runtime execution step limit exceeded",
                    span,
                )?;

                for item in list.items() {
                    control.checkpoint(span)?;
                    let copied = match item {
                        Value::Int(value) => Value::Int(*value),
                        Value::Float(value) => Value::Float(*value),
                        Value::Bool(value) => Value::Bool(*value),
                        Value::Text(value) => materialize_text(
                            value,
                            limits.max_text_bytes,
                            &mut budget.text_bytes,
                            span,
                        )?,
                        _ => return Err(internal_error("invalid list element", span)),
                    };
                    items.push(copied);
                }
                Ok(Value::List(ListValue::new(
                    list.element_type(),
                    items,
                    span,
                )?))
            }

            Value::Table(table) => {
                let value = tables
                    .share(&table.value)
                    .map_err(|e| table_error(e, span))?;
                Ok(Value::Table(Box::new(RuntimeTable {
                    schema: table.schema,
                    value,
                })))
            }
            Value::Document(value) => Ok(Value::Document(
                tables
                    .share_document(value)
                    .map_err(|e| table_error(e, span))?,
            )),
            Value::ModelList(list) => {
                let mut items = allocate_list(
                    list.items().len(),
                    limits.max_list_items,
                    &mut budget.list_items,
                    span,
                )?;
                charge(
                    &mut budget.steps,
                    list.items().len(),
                    "runtime execution step limit exceeded",
                    span,
                )?;
                for item in list.items() {
                    control.checkpoint(span)?;
                    if item.ty() != Type::Model(list.schema()) {
                        return Err(internal_error("invalid model list item", span));
                    }
                    items.push(Self::copy_value(
                        item, limits, budget, tables, control, span,
                    )?);
                }
                let list = RuntimeModelList::new(list.schema(), items, span)?;
                control.checkpoint(span)?;
                Ok(Value::ModelList(Box::new(list)))
            }
            Value::Wrapper(wrapper) => {
                control.checkpoint(span)?;
                let payload = if let Some(payload) = wrapper.payload() {
                    charge(
                        &mut budget.steps,
                        1,
                        "runtime execution step limit exceeded",
                        span,
                    )?;
                    Some(Self::copy_value(
                        payload, limits, budget, tables, control, span,
                    )?)
                } else {
                    None
                };
                Ok(Value::Wrapper(Box::new(RuntimeWrapper::new(
                    wrapper.kind(),
                    wrapper.active(),
                    payload,
                    span,
                )?)))
            }
            Value::Unit => Err(internal_error("invalid Unit variable", span)),
            Value::Model(model) => {
                let model = model.copy_with(
                    |field| {
                        control.checkpoint(span)?;
                        charge(
                            &mut budget.steps,
                            1,
                            "runtime execution step limit exceeded while copying model",
                            span,
                        )?;
                        Self::copy_value(field, limits, budget, tables, control, span)
                    },
                    span,
                )?;
                control.checkpoint(span)?;
                Ok(Value::Model(Box::new(model)))
            }
        }
    }

    fn emit(&mut self, value: Value, span: Span) -> Result<(), Diagnostic> {
        let mut text = match value {
            Value::Int(value) => value.to_string(),
            Value::Float(value) => value.to_string(),

            Value::Bool(value) => value.to_string(),

            Value::Text(value) => value,

            Value::List(list) => {
                // The evaluation already charged list materialization. Also
                // charge the rendering traversal before building its buffer.
                charge(
                    &mut self.budget.steps,
                    list.items().len(),
                    "runtime execution step limit exceeded",
                    span,
                )?;

                let max_bytes = self
                    .budget
                    .console_output_bytes
                    .remaining()
                    .checked_sub(1)
                    .ok_or_else(|| limit_error("runtime output limit exceeded", Some(span)))?;
                render_list(&list, max_bytes, span)?
            }

            Value::Table(table) => {
                let text = self
                    .tables
                    .show_bounded(&table.value, self.budget.console_output_bytes.remaining())
                    .map_err(|e| table_error(e, span))?;
                charge(
                    &mut self.budget.console_output_bytes,
                    text.len(),
                    "runtime output limit exceeded",
                    span,
                )?;
                return self.host.write(&text, span);
            }
            Value::Document(value) => {
                let text = self
                    .tables
                    .show_document(
                        &value,
                        DocumentView::Preview,
                        self.budget.console_output_bytes.remaining(),
                    )
                    .map_err(|e| table_error(e, span))?;
                charge(
                    &mut self.budget.console_output_bytes,
                    text.len(),
                    "runtime output limit exceeded",
                    span,
                )?;
                return self.host.write(&text, span);
            }
            Value::Unit | Value::Model(_) | Value::ModelList(_) | Value::Wrapper(_) => {
                return Err(internal_error("cannot display non-printable value", span));
            }
        };

        let length = text
            .len()
            .checked_add(1)
            .ok_or_else(|| limit_error("output size overflow", Some(span)))?;

        charge(
            &mut self.budget.console_output_bytes,
            length,
            "runtime output limit exceeded",
            span,
        )?;

        text.try_reserve_exact(1)
            .map_err(|_| limit_error("unable to allocate output", Some(span)))?;

        text.push('\n');

        self.host.write(&text, span)
    }

    fn step(&mut self, span: Span) -> Result<(), Diagnostic> {
        self.control.checkpoint(span)?;
        charge(
            &mut self.budget.steps,
            1,
            "runtime execution step limit exceeded",
            span,
        )
    }
}

fn table_error(error: TableRuntimeError, span: Span) -> Diagnostic {
    match error {
        TableRuntimeError::Data(data) => {
            let code = match data.kind {
                ErrorKind::InputLimit
                | ErrorKind::OutputLimit
                | ErrorKind::RowLimit
                | ErrorKind::ColumnLimit
                | ErrorKind::CellLimit
                | ErrorKind::FieldLimit => DiagnosticCode::RuntimeLimit,
                ErrorKind::CodecDisagreement => DiagnosticCode::InternalError,
                _ => DiagnosticCode::FileOperationFailed,
            };
            Diagnostic::error(code, format!("table data: {data}"), Some(span))
        }
        TableRuntimeError::Json(data) => {
            use crate::table::JsonErrorKind;
            let code = match data.kind {
                JsonErrorKind::InputLimit
                | JsonErrorKind::OutputLimit
                | JsonErrorKind::RowLimit
                | JsonErrorKind::CellLimit
                | JsonErrorKind::FieldLimit
                | JsonErrorKind::DepthLimit => DiagnosticCode::RuntimeLimit,
                JsonErrorKind::CodecDisagreement => DiagnosticCode::InternalError,
                _ => DiagnosticCode::FileOperationFailed,
            };
            Diagnostic::error(code, format!("JSON table data: {data}"), Some(span))
        }
        TableRuntimeError::Xlsx(data) => {
            let code = if data == crate::table::XlsxError::CodecDisagreement {
                DiagnosticCode::InternalError
            } else if data.is_limit() {
                DiagnosticCode::RuntimeLimit
            } else {
                DiagnosticCode::FileOperationFailed
            };
            Diagnostic::error(code, format!("XLSX table data: {data}"), Some(span))
        }
        TableRuntimeError::Ai(failure) => {
            use crate::ai::runtime::{FailureKind, ProviderFailure};
            let code = match failure.kind {
                FailureKind::Provider(
                    ProviderFailure::FixtureExhausted | ProviderFailure::FixtureMismatch,
                ) => DiagnosticCode::DryRunIncomplete,
                FailureKind::Denied | FailureKind::Provider(ProviderFailure::Denied) => {
                    DiagnosticCode::CapabilityDenied
                }
                FailureKind::TableLimit
                | FailureKind::TextLimit
                | FailureKind::CallBudget
                | FailureKind::InputBudget
                | FailureKind::ResponseBudget
                | FailureKind::ResponseLimit
                | FailureKind::MaterializationBudget => DiagnosticCode::RuntimeLimit,
                FailureKind::InvalidLimits
                | FailureKind::InvalidOptions
                | FailureKind::InvalidSchema
                | FailureKind::Internal => DiagnosticCode::InternalError,
                _ => DiagnosticCode::AiOperationFailed,
            };
            Diagnostic::error(code, format!("AI replay: {failure}"), Some(span))
        }
        TableRuntimeError::InvalidDocumentView => Diagnostic::error(
            DiagnosticCode::FileOperationFailed,
            "requested document view is unavailable; select an XLSX sheet for columns, or inspect an XLSX workbook for sheets",
            Some(span),
        ),
        TableRuntimeError::ForeignValue => internal_error("foreign table value", span),
        _ => limit_error("table runtime budget exceeded", Some(span)),
    }
}

// Each recursive entry consumes a unit of the same native descent
// allowance. Unlike the cumulative step counter, depth unwinds naturally
// with the Rust call stack and is passed by value to sibling expressions.
fn descend(depth: usize, span: Span) -> Result<usize, Diagnostic> {
    if depth >= MAX_EVAL_DEPTH {
        Err(limit_error(
            "runtime evaluation depth limit exceeded",
            Some(span),
        ))
    } else {
        Ok(depth + 1)
    }
}

// Append only after checking the logical output budget. The caller reserves
// one byte for LF and emits a complete line only after rendering succeeds.
fn append_output(
    output: &mut String,
    chunk: &str,
    max_bytes: usize,
    span: Span,
) -> Result<(), Diagnostic> {
    if output
        .len()
        .checked_add(chunk.len())
        .is_none_or(|len| len > max_bytes)
    {
        return Err(limit_error("runtime output limit exceeded", Some(span)));
    }
    output
        .try_reserve(chunk.len())
        .map_err(|_| limit_error("unable to allocate output", Some(span)))?;
    output.push_str(chunk);
    Ok(())
}

fn append_output_char(
    output: &mut String,
    character: char,
    max_bytes: usize,
    span: Span,
) -> Result<(), Diagnostic> {
    let mut bytes = [0; 4];
    append_output(output, character.encode_utf8(&mut bytes), max_bytes, span)
}

fn render_list(list: &ListValue, max_bytes: usize, span: Span) -> Result<String, Diagnostic> {
    let mut output = String::new();
    append_output(&mut output, "[", max_bytes, span)?;

    for (index, item) in list.items().iter().enumerate() {
        if index != 0 {
            append_output(&mut output, ", ", max_bytes, span)?;
        }

        match item {
            Value::Int(value) => {
                append_output(&mut output, &value.to_string(), max_bytes, span)?;
            }
            Value::Float(value) => {
                append_output(&mut output, &value.to_string(), max_bytes, span)?;
            }
            Value::Bool(value) => {
                append_output(
                    &mut output,
                    if *value { "true" } else { "false" },
                    max_bytes,
                    span,
                )?;
            }
            Value::Text(value) => {
                append_output(&mut output, "\"", max_bytes, span)?;
                for character in value.chars() {
                    let escaped = match character {
                        '"' => Some(r#"\""#),
                        '\\' => Some(r"\\"),
                        '\n' => Some(r"\n"),
                        '\r' => Some(r"\r"),
                        '\t' => Some(r"\t"),
                        _ => None,
                    };
                    if let Some(escaped) = escaped {
                        append_output(&mut output, escaped, max_bytes, span)?;
                    } else if character.is_control()
                        || matches!(
                            character,
                            '\u{061c}' | '\u{200e}' | '\u{200f}'
                                | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
                        )
                    {
                        // Do not emit terminal controls or bidi overrides
                        // directly inside the textual representation.
                        for escaped in character.escape_default() {
                            append_output_char(&mut output, escaped, max_bytes, span)?;
                        }
                    } else {
                        append_output_char(&mut output, character, max_bytes, span)?;
                    }
                }
                append_output(&mut output, "\"", max_bytes, span)?;
            }
            _ => return Err(internal_error("invalid list element for display", span)),
        }
    }

    append_output(&mut output, "]", max_bytes, span)?;
    Ok(output)
}

fn allocate_list(
    length: usize,
    max_items: usize,
    remaining: &mut BudgetCounter,
    span: Span,
) -> Result<Vec<Value>, Diagnostic> {
    if length > max_items {
        return Err(limit_error("runtime list size limit exceeded", Some(span)));
    }
    charge(
        remaining,
        length,
        "runtime cumulative list budget exceeded",
        span,
    )?;
    let mut items = Vec::new();
    items
        .try_reserve_exact(length)
        .map_err(|_| limit_error("unable to allocate list", Some(span)))?;
    Ok(items)
}

fn append_interpolation(
    output: &mut String,
    chunk: &str,
    max_bytes: usize,
    remaining: &mut BudgetCounter,
    span: Span,
) -> Result<(), Diagnostic> {
    if output
        .len()
        .checked_add(chunk.len())
        .is_none_or(|len| len > max_bytes)
    {
        return Err(limit_error("runtime text size limit exceeded", Some(span)));
    }
    // The inserted Text value has already been charged at evaluation;
    // charge these bytes again for the distinct interpolated result.
    charge(
        remaining,
        chunk.len(),
        "runtime cumulative text budget exceeded",
        span,
    )?;
    output
        .try_reserve(chunk.len())
        .map_err(|_| limit_error("unable to allocate text", Some(span)))?;
    output.push_str(chunk);
    Ok(())
}

fn materialize_text(
    text: &str,
    max_text_bytes: usize,
    remaining: &mut BudgetCounter,
    span: Span,
) -> Result<Value, Diagnostic> {
    charge_text(text.len(), max_text_bytes, remaining, span)?;

    let mut result = String::new();

    result
        .try_reserve_exact(text.len())
        .map_err(|_| limit_error("unable to allocate text", Some(span)))?;

    result.push_str(text);

    Ok(Value::Text(result))
}

fn charge_text(
    length: usize,
    max_text_bytes: usize,
    remaining: &mut BudgetCounter,
    span: Span,
) -> Result<(), Diagnostic> {
    if length > max_text_bytes {
        return Err(limit_error("runtime text size limit exceeded", Some(span)));
    }

    charge(
        remaining,
        length,
        "runtime cumulative text budget exceeded",
        span,
    )
}

fn charge(
    remaining: &mut BudgetCounter,
    amount: usize,
    message: &str,
    span: Span,
) -> Result<(), Diagnostic> {
    if remaining.try_charge(amount) {
        Ok(())
    } else {
        Err(limit_error(message, Some(span)))
    }
}

fn limit_error(message: &str, span: Option<Span>) -> Diagnostic {
    Diagnostic::error(DiagnosticCode::RuntimeLimit, message, span)
}

fn internal_error(message: &str, span: Span) -> Diagnostic {
    Diagnostic::error(DiagnosticCode::InternalError, message, Some(span))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Effect, InputError};
    use crate::{FileId, SourceFile, check_program, lower_program, parse_program, resolve_program};

    #[derive(Default)]
    struct SpyHost {
        output: String,
    }

    impl RuntimeHost for SpyHost {
        fn emit_output(&mut self, text: &str) -> Result<(), String> {
            self.output.push_str(text);

            Ok(())
        }
    }

    fn run(
        text: &str,
        host: &mut impl RuntimeHost,
        limits: RuntimeLimits,
    ) -> Result<(), Diagnostic> {
        let source = SourceFile::from_bytes(
            FileId::new(1),
            "test.abs".to_string(),
            text.as_bytes().to_vec(),
        )
        .unwrap();

        let parsed = parse_program(&source)?;
        let lowered = lower_program(parsed);
        let resolved = resolve_program(lowered)?;
        let checked = check_program(resolved)?;

        run_program(&checked, host, limits)
    }

    #[test]
    fn scalar_evaluator_has_no_effect_authority_even_without_admission() {
        for text in [
            "fn hidden():\n    show 9",
            "fn hidden():\n    ask int n",
            "fn hidden():\n    return read(\"synthetic.txt\")",
            "fn hidden():\n    save \"fixture\" to: \"out.txt\"",
        ] {
            let source =
                SourceFile::from_bytes(FileId::new(1), "test.abs".into(), text.as_bytes().to_vec())
                    .unwrap();
            let program = check_program(
                resolve_program(lower_program(parse_program(&source).unwrap())).unwrap(),
            )
            .unwrap();
            let error = execute_scalar_function(
                &program,
                &program.functions()[0],
                vec![],
                RuntimeLimits::default(),
                None,
            )
            .outcome
            .unwrap_err();
            assert!(matches!(
                error,
                ScalarExecutionError::Runtime(error)
                    if error.code == DiagnosticCode::CapabilityDenied
            ));
        }
    }

    #[test]
    fn scalar_evaluator_observes_control_during_a_loop_and_recovers() {
        let text = "fn total():\n    sum = 0\n    for n in [1, 2, 3, 4]:\n        sum = sum + n\n    return sum";
        let source =
            SourceFile::from_bytes(FileId::new(1), "test.abs".into(), text.as_bytes().to_vec())
                .unwrap();
        let program =
            check_program(resolve_program(lower_program(parse_program(&source).unwrap())).unwrap())
                .unwrap();
        let function = &program.functions()[0];
        let polls = std::cell::Cell::new(0);
        let poll = || {
            let count = polls.get() + 1;
            polls.set(count);
            (count >= 12).then_some(ControlExit::Cancelled)
        };
        let interrupted = execute_scalar_function(
            &program,
            function,
            vec![],
            RuntimeLimits::default(),
            Some(&poll),
        );
        assert!(matches!(
            interrupted.outcome,
            Err(ScalarExecutionError::Control(ControlExit::Cancelled))
        ));
        assert_eq!(polls.get(), 12);
        let partial = interrupted.usage.unwrap();
        assert!(partial.steps.charged > 0);
        assert!(!partial.steps.denied_charge);
        assert_eq!(partial.list_items.charged, 4);
        let complete =
            execute_scalar_function(&program, function, vec![], RuntimeLimits::default(), None);
        assert_eq!(complete.outcome.unwrap(), Value::Int(10));
        assert!(complete.usage.unwrap().steps.charged > partial.steps.charged);
    }

    #[test]
    fn scalar_control_sweep_covers_large_text_and_nested_frames() {
        const DEPTH: usize = 8;
        const TEXT_BYTES: usize = 64 * 1024;
        let mut text = String::from("fn layer0(text n) -> text:\n    n");
        for layer in 1..DEPTH {
            text.push_str(&format!(
                "\nfn layer{layer}(text n) -> text:\n    layer{}(n)",
                layer - 1
            ));
        }
        let source =
            SourceFile::from_bytes(FileId::new(1), "test.abs".into(), text.into_bytes()).unwrap();
        let program =
            check_program(resolve_program(lower_program(parse_program(&source).unwrap())).unwrap())
                .unwrap();
        let function = &program.functions()[DEPTH - 1];
        let value = || "é".repeat(TEXT_BYTES / 2);
        let input = || vec![Value::Text(value())];
        let limits = RuntimeLimits::default();
        let polls = std::cell::Cell::new(0usize);
        let count = || {
            polls.set(polls.get() + 1);
            None
        };
        let complete = execute_scalar_function(&program, function, input(), limits, Some(&count));
        assert_eq!(complete.outcome.unwrap(), Value::Text(value()));
        let full = complete.usage.unwrap();
        let checkpoints = polls.get();
        assert!(checkpoints > DEPTH);
        assert_eq!(full.frames_entered, DEPTH);
        assert_eq!(full.peak_call_depth, DEPTH);
        assert!(full.text_bytes.charged >= 2 * TEXT_BYTES);

        for reason in [ControlExit::Cancelled, ControlExit::DeadlineExceeded] {
            let mut interrupted_in_nested_work = false;
            for stop in 1..=checkpoints {
                polls.set(0);
                let poll = || {
                    polls.set(polls.get() + 1);
                    (polls.get() >= stop).then_some(reason)
                };
                let partial =
                    execute_scalar_function(&program, function, input(), limits, Some(&poll));
                assert!(matches!(
                    partial.outcome,
                    Err(ScalarExecutionError::Control(observed)) if observed == reason
                ));
                assert_eq!(polls.get(), stop);
                let usage = partial.usage.unwrap();
                assert!(usage.steps.charged <= full.steps.charged);
                assert!(usage.text_bytes.charged <= full.text_bytes.charged);
                assert!(usage.frames_entered <= full.frames_entered);
                assert!(usage.peak_call_depth <= full.peak_call_depth);
                assert!(!usage.steps.denied_charge);
                assert!(!usage.text_bytes.denied_charge);
                interrupted_in_nested_work |= usage.peak_call_depth >= DEPTH / 2
                    && usage.text_bytes.charged >= 2 * TEXT_BYTES;
            }
            assert!(interrupted_in_nested_work);
        }

        let recovered = execute_scalar_function(&program, function, input(), limits, None);
        assert_eq!(recovered.outcome.unwrap(), Value::Text(value()));
        assert_eq!(recovered.usage.unwrap(), full);
    }

    #[test]
    fn executes_simulated_catalog_entry_using_generic_calls() {
        let mut host = SpyHost::default();
        run(
            "rf06_probe(7, true)\nfn selecionar(numero, habilitado):\n    return rf06_probe(numero, habilitado)\nshow selecionar(42, true)\nshow rf06_probe(99, false)",
            &mut host,
            RuntimeLimits::default(),
        )
        .unwrap();
        assert_eq!(host.output, "42\n0\n");
    }

    #[test]
    fn refuses_invalid_simulated_call_before_any_host_output() {
        let mut host = SpyHost::default();
        let error = run(
            "show 1\nrf06_probe(1, 2)",
            &mut host,
            RuntimeLimits::default(),
        )
        .unwrap_err();
        assert_eq!(error.code, DiagnosticCode::InvalidSignature);
        assert!(host.output.is_empty());
    }

    #[test]
    fn executes_hello_world() {
        let mut host = SpyHost::default();

        run(
            "show \"Hello, World!\"",
            &mut host,
            RuntimeLimits::default(),
        )
        .unwrap();

        assert_eq!(host.output, "Hello, World!\n");
    }

    #[test]
    fn evaluates_expressions_and_updates_slots() {
        let mut host = SpyHost::default();

        run(
            "total = 10 + 5 * 2\n\
             show total\n\
             total = total + 10\n\
             show total\n\
             show (10 + 5) * 2",
            &mut host,
            RuntimeLimits::default(),
        )
        .unwrap();

        assert_eq!(host.output, "20\n30\n30\n");
    }

    #[test]
    fn executes_text_and_boolean_operations() {
        let mut host = SpyHost::default();

        run(
            "nome = \"Gabriel\" + \" Almeida\"\n\
             show nome\n\
             show 20 >= 18\n\
             show \"Absoluta\" == \"Absoluta\"",
            &mut host,
            RuntimeLimits::default(),
        )
        .unwrap();

        assert_eq!(host.output, "Gabriel Almeida\ntrue\ntrue\n");
    }

    #[test]
    fn executes_empty_program() {
        let mut host = SpyHost::default();

        run("", &mut host, RuntimeLimits::default()).unwrap();

        assert!(host.output.is_empty());
    }

    #[test]
    fn stops_after_division_by_zero() {
        let mut host = SpyHost::default();

        let error = run(
            "show \"antes\"\n\
             show 10 / 0\n\
             show \"depois\"",
            &mut host,
            RuntimeLimits::default(),
        )
        .unwrap_err();

        assert_eq!(error.code, DiagnosticCode::DivisionByZero);

        assert_eq!(host.output, "antes\n");
    }

    #[test]
    fn rejects_runtime_overflow() {
        let mut host = SpyHost::default();

        let error = run(
            "show 9223372036854775807 + 1",
            &mut host,
            RuntimeLimits::default(),
        )
        .unwrap_err();

        assert_eq!(error.code, DiagnosticCode::ArithmeticOverflow);

        assert!(host.output.is_empty());
    }

    #[test]
    fn enforces_execution_step_limit() {
        let mut host = SpyHost::default();

        let limits = RuntimeLimits {
            max_steps: 2,
            ..RuntimeLimits::default()
        };

        let error = run("show 1", &mut host, limits).unwrap_err();

        assert_eq!(error.code, DiagnosticCode::RuntimeLimit);

        assert!(host.output.is_empty());

        let limits = RuntimeLimits {
            max_steps: 3,
            ..RuntimeLimits::default()
        };

        run("show 1", &mut host, limits).unwrap();

        assert_eq!(host.output, "1\n");
    }

    #[test]
    fn long_binary_spine_retains_exact_step_accounting_and_associativity() {
        let text = format!("total = 256{}\nshow total", "-1".repeat(127));
        // 1 assignment + (127 binaries + 128 literals) + 3 show steps.
        let mut host = SpyHost::default();
        let limits = RuntimeLimits {
            max_steps: 258,
            ..RuntimeLimits::default()
        };
        let error = run(&text, &mut host, limits).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::RuntimeLimit);
        assert!(host.output.is_empty());

        let limits = RuntimeLimits {
            max_steps: 259,
            ..RuntimeLimits::default()
        };
        run(&text, &mut host, limits).unwrap();
        assert_eq!(host.output, "129\n");
    }

    #[test]
    fn enforces_individual_text_limit() {
        let limits = RuntimeLimits {
            max_text_bytes: 3,
            ..RuntimeLimits::default()
        };

        for text in ["show \"éé\"", "show \"é\" + \"é\""] {
            let mut host = SpyHost::default();

            let error = run(text, &mut host, limits).unwrap_err();

            assert_eq!(error.code, DiagnosticCode::RuntimeLimit);

            assert!(host.output.is_empty());
        }
    }

    #[test]
    fn enforces_cumulative_text_budget() {
        let limits = RuntimeLimits {
            max_total_text_bytes: 3,
            ..RuntimeLimits::default()
        };

        for text in ["nome = \"ab\"\nshow nome", "show \"a\" + \"b\""] {
            let mut host = SpyHost::default();

            let error = run(text, &mut host, limits).unwrap_err();

            assert_eq!(error.code, DiagnosticCode::RuntimeLimit);

            assert!(host.output.is_empty());
        }

        let mut host = SpyHost::default();

        let limits = RuntimeLimits {
            max_total_text_bytes: 4,
            ..RuntimeLimits::default()
        };

        run("show \"a\" + \"b\"", &mut host, limits).unwrap();

        assert_eq!(host.output, "ab\n");
    }

    #[test]
    fn enforces_cumulative_output_limit() {
        let mut host = SpyHost::default();

        let limits = RuntimeLimits {
            max_output_bytes: 3,
            ..RuntimeLimits::default()
        };

        let error = run("show 1\nshow 2", &mut host, limits).unwrap_err();

        assert_eq!(error.code, DiagnosticCode::RuntimeLimit);

        assert_eq!(host.output, "1\n");
    }

    #[test]
    fn stops_when_output_host_fails() {
        struct FailingHost {
            attempts: usize,
        }

        impl RuntimeHost for FailingHost {
            fn emit_output(&mut self, _text: &str) -> Result<(), String> {
                self.attempts += 1;

                Err("output unavailable".to_string())
            }
        }

        let mut host = FailingHost { attempts: 0 };

        let error = run("show 1\nshow 2", &mut host, RuntimeLimits::default()).unwrap_err();

        assert_eq!(error.code, DiagnosticCode::InternalError);

        assert_eq!(host.attempts, 1);
    }

    #[test]
    fn rejects_semantic_errors_before_execution() {
        let mut host = SpyHost::default();

        let error = run(
            "show \"inicio\"\n\
             total = 10\n\
             total = \"invalido\"",
            &mut host,
            RuntimeLimits::default(),
        )
        .unwrap_err();

        assert_eq!(error.code, DiagnosticCode::TypeMismatch);

        assert!(host.output.is_empty());
    }

    #[test]
    fn executes_only_the_first_matching_conditional_branch() {
        let mut host = SpyHost::default();
        run(
            "if (false):\n    show 10 / 0\nelse if (true):\n    show 2\nelse if (10 / 0 == 0):\n    show 3\nelse:\n    show 4\nshow 5",
            &mut host,
            RuntimeLimits::default(),
        )
        .unwrap();

        assert_eq!(host.output, "2\n5\n");
    }

    #[test]
    fn executes_else_and_skips_if_without_else() {
        let mut host = SpyHost::default();
        run(
            "if (false):\n    show 1\nif (false):\n    show 2\nelse:\n    show 3",
            &mut host,
            RuntimeLimits::default(),
        )
        .unwrap();

        assert_eq!(host.output, "3\n");
    }

    #[test]
    fn updates_outer_slots_and_supports_nested_blocks() {
        let mut host = SpyHost::default();
        run(
            "total = 10\nif (true):\n    local = 5\n    if (true):\n        total = total + local\n        local = local + 1\n    show local\nshow total",
            &mut host,
            RuntimeLimits::default(),
        )
        .unwrap();

        assert_eq!(host.output, "6\n15\n");
    }

    #[test]
    fn permits_sparse_slots_and_reusing_names_after_a_block() {
        let mut host = SpyHost::default();
        run(
            "if (false):\n    local = 1\nelse:\n    local = \"texto\"\n    show local\nlocal = true\nshow local",
            &mut host,
            RuntimeLimits::default(),
        )
        .unwrap();

        assert_eq!(host.output, "texto\ntrue\n");
    }

    #[test]
    fn rejects_semantic_errors_in_any_branch_before_output() {
        let mut host = SpyHost::default();
        let error = run(
            "show 1\nif (true):\n    show 2\nelse:\n    x = 10 + true",
            &mut host,
            RuntimeLimits::default(),
        )
        .unwrap_err();

        assert_eq!(error.code, DiagnosticCode::TypeMismatch);
        assert!(host.output.is_empty());
    }

    #[test]
    fn reports_runtime_error_in_selected_branch() {
        let mut host = SpyHost::default();
        let error = run(
            "if (true):\n    show 1\n    show 10 / 0\nelse:\n    show 2\nshow 3",
            &mut host,
            RuntimeLimits::default(),
        )
        .unwrap_err();

        assert_eq!(error.code, DiagnosticCode::DivisionByZero);
        assert_eq!(host.output, "1\n");
    }

    #[test]
    fn counts_conditional_steps_without_charging_skipped_branch() {
        let mut host = SpyHost::default();
        let text = "if (false):\n    show 10 / 0\nelse:\n    show 1";

        let limits = RuntimeLimits {
            max_steps: 4,
            ..RuntimeLimits::default()
        };
        let error = run(text, &mut host, limits).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::RuntimeLimit);
        assert!(host.output.is_empty());

        let limits = RuntimeLimits {
            max_steps: 5,
            ..RuntimeLimits::default()
        };
        run(text, &mut host, limits).unwrap();
        assert_eq!(host.output, "1\n");
    }

    #[test]
    fn executes_logical_expressions_and_precedence() {
        let mut host = SpyHost::default();
        run(
            "show true and false\nshow false or true\nshow not false\nshow true or false and false\nshow not 1 == 2\nshow (true or false) and false\nshow not true and false",
            &mut host,
            RuntimeLimits::default(),
        )
        .unwrap();
        assert_eq!(host.output, "false\ntrue\ntrue\ntrue\ntrue\nfalse\nfalse\n");
    }

    #[test]
    fn skips_unneeded_right_operand_of_and_or() {
        let mut host = SpyHost::default();
        run(
            "show false and (10 / 0 == 1)\nshow true or (10 / 0 == 1)\nif not false and true:\n    show \"ok\"",
            &mut host,
            RuntimeLimits::default(),
        )
        .unwrap();
        assert_eq!(host.output, "false\ntrue\nok\n");
    }

    #[test]
    fn evaluates_required_right_operand_of_and_or() {
        for text in ["show true and (10 / 0 == 1)", "show false or (10 / 0 == 1)"] {
            let mut host = SpyHost::default();
            let error = run(text, &mut host, RuntimeLimits::default()).unwrap_err();
            assert_eq!(error.code, DiagnosticCode::DivisionByZero);
            assert!(host.output.is_empty());
        }
    }

    #[test]
    fn still_rejects_invalid_short_circuit_operands_before_output() {
        for (text, code) in [
            ("show 1\nshow false and 5", DiagnosticCode::TypeMismatch),
            (
                "show 1\nshow true or unknown",
                DiagnosticCode::UndefinedName,
            ),
        ] {
            let mut host = SpyHost::default();
            let error = run(text, &mut host, RuntimeLimits::default()).unwrap_err();
            assert_eq!(error.code, code);
            assert!(host.output.is_empty());
        }
    }

    #[test]
    fn does_not_charge_step_limit_for_skipped_logical_operands() {
        for (text, expected) in [
            ("show false and true", "false\n"),
            ("show true or false", "true\n"),
        ] {
            let mut host = SpyHost::default();
            let limits = RuntimeLimits {
                max_steps: 4,
                ..RuntimeLimits::default()
            };
            run(text, &mut host, limits).unwrap();
            assert_eq!(host.output, expected);
        }

        let mut host = SpyHost::default();
        let limits = RuntimeLimits {
            max_steps: 4,
            ..RuntimeLimits::default()
        };
        let error = run("show true and false", &mut host, limits).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::RuntimeLimit);
        assert!(host.output.is_empty());
    }

    #[test]
    fn skips_text_materialization_for_unneeded_logical_operands() {
        let mut host = SpyHost::default();
        let limits = RuntimeLimits {
            max_text_bytes: 1,
            max_total_text_bytes: 1,
            ..RuntimeLimits::default()
        };
        run("show true or (\"long\" == \"long\")", &mut host, limits).unwrap();
        assert_eq!(host.output, "true\n");
    }

    #[test]
    fn evaluates_list_equality_and_copies() {
        let mut host = SpyHost::default();
        run(
            "numeros = [1, 2 + 1]\ncopia = numeros\nnumeros = []\nshow numeros == []\nshow [] == numeros\nshow copia == [1, 3]\nshow copia != [3, 1]\ntext nomes = []\nnomes = [\"Gabriel\"]\nshow nomes == [\"Gabriel\"]\nshow [true, false] == [true, false]",
            &mut host,
            RuntimeLimits::default(),
        ).unwrap();
        assert_eq!(host.output, "true\ntrue\ntrue\ntrue\ntrue\ntrue\n");
    }

    #[test]
    fn enforces_per_list_item_limit() {
        let mut host = SpyHost::default();
        let limits = RuntimeLimits {
            max_list_items: 2,
            ..RuntimeLimits::default()
        };
        let error = run("x = [1, 2, 3]", &mut host, limits).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::RuntimeLimit);
        run("x = [1, 2]", &mut host, limits).unwrap();
    }

    #[test]
    fn charges_list_copies_to_cumulative_budget() {
        let mut host = SpyHost::default();
        let limits = RuntimeLimits {
            max_total_list_items: 3,
            ..RuntimeLimits::default()
        };
        let error = run("x = [1, 2]\ny = x", &mut host, limits).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::RuntimeLimit);
        let limits = RuntimeLimits {
            max_total_list_items: 4,
            ..RuntimeLimits::default()
        };
        run("x = [1, 2]\ny = x", &mut host, limits).unwrap();
    }

    #[test]
    fn charges_text_copies_inside_lists() {
        let mut host = SpyHost::default();
        let limits = RuntimeLimits {
            max_total_text_bytes: 3,
            ..RuntimeLimits::default()
        };
        let error = run("x = [\"ab\"]\ny = x", &mut host, limits).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::RuntimeLimit);
    }

    #[test]
    fn does_not_allocate_lists_in_skipped_expressions() {
        let mut host = SpyHost::default();
        let limits = RuntimeLimits {
            max_list_items: 0,
            max_total_list_items: 0,
            ..RuntimeLimits::default()
        };
        run("show true or ([1] == [1])", &mut host, limits).unwrap();
        assert_eq!(host.output, "true\n");
    }

    #[test]
    fn displays_lists_of_each_scalar_type() {
        let mut host = SpyHost::default();
        run(
            "numeros = [-10, 20]\nshow numeros\nshow [true, false]\nshow [\"Gabriel\", \"ação\"]\ntext vazia = []\nshow vazia",
            &mut host,
            RuntimeLimits::default(),
        ).unwrap();
        assert_eq!(
            host.output,
            "[-10, 20]\n[true, false]\n[\"Gabriel\", \"ação\"]\n[]\n"
        );
    }

    #[test]
    fn displays_list_text_with_escaped_quotes_and_controls() {
        let mut host = SpyHost::default();
        run(
            r#"show ["a\nb", "a\"b", "a\\b", "\t\r"]"#,
            &mut host,
            RuntimeLimits::default(),
        )
        .unwrap();
        assert_eq!(
            host.output,
            concat!(r#"["a\nb", "a\"b", "a\\b", "\t\r"]"#, "\n")
        );

        let source = format!("show [\"{}\", \"{}\"]", '\u{1b}', '\u{202e}');
        let mut host = SpyHost::default();
        run(&source, &mut host, RuntimeLimits::default()).unwrap();
        assert_eq!(host.output, concat!(r#"["\u{1b}", "\u{202e}"]"#, "\n"));
    }

    #[test]
    fn list_output_budget_counts_utf8_and_line_feed_without_partial_output() {
        let mut host = SpyHost::default();
        let limits = RuntimeLimits {
            max_output_bytes: 7,
            ..RuntimeLimits::default()
        };
        run("show [\"é\"]", &mut host, limits).unwrap();
        assert_eq!(host.output, "[\"é\"]\n");

        let mut host = SpyHost::default();
        let limits = RuntimeLimits {
            max_output_bytes: 6,
            ..RuntimeLimits::default()
        };
        let error = run("show [\"é\"]", &mut host, limits).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::RuntimeLimit);
        assert!(host.output.is_empty());

        let limits = RuntimeLimits {
            max_output_bytes: 8,
            ..RuntimeLimits::default()
        };
        let error = run("show 1\nshow [\"é\"]", &mut host, limits).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::RuntimeLimit);
        assert_eq!(host.output, "1\n");
    }

    #[test]
    fn list_output_budget_counts_escaped_bytes() {
        let mut host = SpyHost::default();
        let limits = RuntimeLimits {
            max_output_bytes: 6,
            ..RuntimeLimits::default()
        };
        let error = run(r#"show ["\n"]"#, &mut host, limits).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::RuntimeLimit);
        assert!(host.output.is_empty());
        let limits = RuntimeLimits {
            max_output_bytes: 7,
            ..RuntimeLimits::default()
        };
        run(r#"show ["\n"]"#, &mut host, limits).unwrap();
        assert_eq!(host.output, concat!(r#"["\n"]"#, "\n"));
    }

    #[test]
    fn charges_output_traversal_for_each_list_item() {
        let mut host = SpyHost::default();
        let limits = RuntimeLimits {
            max_steps: 6,
            ..RuntimeLimits::default()
        };
        let error = run("show [1, 2]", &mut host, limits).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::RuntimeLimit);
        assert!(host.output.is_empty());
        let limits = RuntimeLimits {
            max_steps: 7,
            ..RuntimeLimits::default()
        };
        run("show [1, 2]", &mut host, limits).unwrap();
        assert_eq!(host.output, "[1, 2]\n");
    }

    #[test]
    fn executes_len_and_iteration_in_insertion_order() {
        let mut host = SpyHost::default();
        run(
            "numeros = [3, 1, 2]\nshow len(numeros)\nsoma = 0\nfor n in numeros:\n    show n\n    soma = soma + n\nshow soma\ntext nomes = []\nshow len(nomes)\nfor nome in nomes:\n    show nome",
            &mut host,
            RuntimeLimits::default(),
        ).unwrap();
        assert_eq!(host.output, "3\n3\n1\n2\n6\n0\n");
    }

    #[test]
    fn iteration_evaluates_snapshot_once_and_uses_fresh_body_locals() {
        let mut host = SpyHost::default();
        run(
            "numeros = [1, 2, 3]\nfor n in numeros:\n    dobro = n * 2\n    show dobro\n    numeros = [99]\n    n = n + 10\nshow numeros\nfor n in [4]:\n    show n",
            &mut host,
            RuntimeLimits::default(),
        ).unwrap();
        assert_eq!(host.output, "2\n4\n6\n[99]\n4\n");
    }

    #[test]
    fn nested_iteration_resets_nested_block_slots() {
        let mut host = SpyHost::default();
        run(
            "for n in [1, 2]:\n    for m in [3, 4]:\n        if m > 3:\n            produto = n * m\n            show produto\n        else:\n            produto = n * m\n            show produto\nshow 0",
            &mut host,
            RuntimeLimits::default(),
        ).unwrap();
        assert_eq!(host.output, "3\n4\n6\n8\n0\n");
    }

    #[test]
    fn iterates_text_and_boolean_elements() {
        let mut host = SpyHost::default();
        run(
            "for nome in [\"Gabriel\", \"Maria\"]:\n    show nome\nfor flag in [true, false]:\n    show flag",
            &mut host,
            RuntimeLimits::default(),
        ).unwrap();
        assert_eq!(host.output, "Gabriel\nMaria\ntrue\nfalse\n");
    }

    #[test]
    fn charges_each_iteration_and_stops_at_runtime_limit() {
        let mut host = SpyHost::default();
        let limits = RuntimeLimits {
            max_steps: 11,
            ..RuntimeLimits::default()
        };
        let error = run("for n in [1, 2]:\n    show n", &mut host, limits).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::RuntimeLimit);
        assert_eq!(host.output, "1\n");

        let mut host = SpyHost::default();
        let limits = RuntimeLimits {
            max_steps: 12,
            ..RuntimeLimits::default()
        };
        run("for n in [1, 2]:\n    show n", &mut host, limits).unwrap();
        assert_eq!(host.output, "1\n2\n");
    }

    #[test]
    fn rejects_invalid_loop_body_before_any_output_even_when_empty() {
        let mut host = SpyHost::default();
        let error = run(
            "show 1\nint numeros = []\nfor n in numeros:\n    show n + \"x\"",
            &mut host,
            RuntimeLimits::default(),
        )
        .unwrap_err();
        assert_eq!(error.code, DiagnosticCode::TypeMismatch);
        assert!(host.output.is_empty());
    }

    #[test]
    fn interpolates_values_in_conditionals_and_concatenation() {
        let mut host = SpyHost::default();
        run(
            "nome = \"Gabriel\"\nidade = 14\nativo = true\nif idade >= 18:\n    show \"{nome} é Maior de idade\"\nelse if idade >= 16:\n    show \"{nome} é Adolescente\"\nelse:\n    show \"{nome} é Menor de idade\"\nmensagem = \"{nome}: {idade}, {ativo}\"\nshow mensagem + \"!\"",
            &mut host,
            RuntimeLimits::default(),
        ).unwrap();
        assert_eq!(
            host.output,
            "Gabriel é Menor de idade\nGabriel: 14, true!\n"
        );
    }

    #[test]
    fn interpolates_loop_variables_and_text_list_elements() {
        let mut host = SpyHost::default();
        run(
            "nomes = [\"Gabriel\", \"Maria\"]\nfor nome in nomes:\n    show \"Olá {nome}!\"\n    frases = [\"{nome}\", \"Oi {nome}\"]\n    show frases",
            &mut host,
            RuntimeLimits::default(),
        ).unwrap();
        assert_eq!(
            host.output,
            "Olá Gabriel!\n[\"Gabriel\", \"Oi Gabriel\"]\nOlá Maria!\n[\"Maria\", \"Oi Maria\"]\n"
        );
    }

    #[test]
    fn interpolates_literal_braces_without_reinterpreting_values() {
        let mut host = SpyHost::default();
        run(
            "nome = \"Gabriel\"\nshow \"{{{nome}}}\"\ntexto = \"{{perigo}}\"\nshow \"valor={texto}\"",
            &mut host,
            RuntimeLimits::default(),
        ).unwrap();
        assert_eq!(host.output, "{Gabriel}\nvalor={perigo}\n");
    }

    #[test]
    fn enforces_interpolation_utf8_text_size_and_cumulative_budget() {
        let source = "nome = \"é\"\nshow \"{nome}!\"";
        let mut host = SpyHost::default();
        let limits = RuntimeLimits {
            max_text_bytes: 2,
            ..RuntimeLimits::default()
        };
        let error = run(source, &mut host, limits).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::RuntimeLimit);
        assert!(host.output.is_empty());

        let limits = RuntimeLimits {
            max_total_text_bytes: 6,
            ..RuntimeLimits::default()
        };
        let error = run(source, &mut host, limits).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::RuntimeLimit);
        assert!(host.output.is_empty());

        let limits = RuntimeLimits {
            max_text_bytes: 3,
            max_total_text_bytes: 7,
            ..RuntimeLimits::default()
        };
        run(source, &mut host, limits).unwrap();
        assert_eq!(host.output, "é!\n");
    }

    #[test]
    fn charges_interpolation_steps() {
        let mut host = SpyHost::default();
        let source = "n = 1\nshow \"{n}\"";
        let limits = RuntimeLimits {
            max_steps: 6,
            ..RuntimeLimits::default()
        };
        let error = run(source, &mut host, limits).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::RuntimeLimit);
        assert!(host.output.is_empty());

        let limits = RuntimeLimits {
            max_steps: 7,
            ..RuntimeLimits::default()
        };
        run(source, &mut host, limits).unwrap();
        assert_eq!(host.output, "1\n");
    }

    #[test]
    fn reads_and_replaces_list_elements_of_each_type() {
        let mut host = SpyHost::default();
        run(
            "nomes = [\"Gabriel\", \"Maria\", \"Pedro\"]\nshow nomes[0]\nshow nomes[1]\nnomes[1] = \"Ana\"\nshow nomes\nnumeros = [1, 2, 3]\ni = 1\nnumeros[i] = numeros[i] + 10\nshow numeros\nflags = [true, false]\nflags[1] = not flags[0]\nflags[0] = flags[1]\nshow flags",
            &mut host, RuntimeLimits::default(),
        ).unwrap();
        assert_eq!(
            host.output,
            "Gabriel\nMaria\n[\"Gabriel\", \"Ana\", \"Pedro\"]\n[1, 12, 3]\n[false, false]\n"
        );
    }

    #[test]
    fn indexes_temporary_lists_and_computed_indexes() {
        let mut host = SpyHost::default();
        run(
            "show [10, 20, 30][1 + 1]\nshow ([10, 20])[0]\nshow -[1, 2][1] * 3\nshow [true][0]",
            &mut host,
            RuntimeLimits::default(),
        )
        .unwrap();
        assert_eq!(host.output, "30\n10\n-6\ntrue\n");
    }

    #[test]
    fn indexed_updates_do_not_alias_copied_lists() {
        let mut host = SpyHost::default();
        run(
            "nomes = [\"Ana\", \"Maria\"]\ncopia = nomes\nnome = nomes[0]\nnomes[0] = \"Gabriel\"\nshow copia\nshow nome\nshow nomes",
            &mut host, RuntimeLimits::default(),
        ).unwrap();
        assert_eq!(
            host.output,
            "[\"Ana\", \"Maria\"]\nAna\n[\"Gabriel\", \"Maria\"]\n"
        );
    }

    #[test]
    fn indexed_updates_persist_across_blocks_and_keep_iteration_snapshot() {
        let mut host = SpyHost::default();
        run(
            "numeros = [1, 2]\nfor n in numeros:\n    show n\n    numeros[1] = 9\n    locais = [n]\n    locais[0] = locais[0] + 1\n    show locais[0]\nif true:\n    numeros[0] = 7\nshow numeros",
            &mut host, RuntimeLimits::default(),
        ).unwrap();
        assert_eq!(host.output, "1\n2\n2\n3\n[7, 9]\n");
    }

    #[test]
    fn rejects_invalid_bounds_and_points_to_index_expression() {
        for (source, bad_index) in [
            ("numeros = [1]\nshow numeros[-1]", "-1"),
            ("numeros = [1]\nshow numeros[1]", "1"),
            ("int numeros = []\nshow numeros[0]", "0"),
            (
                "numeros = [1]\nnumeros[-9223372036854775808] = 2",
                "-9223372036854775808",
            ),
            (
                "numeros = [1]\nnumeros[9223372036854775807] = 2",
                "9223372036854775807",
            ),
            ("show [1][2]", "2"),
        ] {
            let mut host = SpyHost::default();
            let error = run(source, &mut host, RuntimeLimits::default()).unwrap_err();
            assert_eq!(error.code, DiagnosticCode::IndexOutOfBounds, "{source}");
            let span = error.primary_span.unwrap();
            assert_eq!(&source[span.start_byte()..span.end_byte()], bad_index);
            assert!(host.output.is_empty());
        }
    }

    #[test]
    fn validates_bounds_before_replacement_and_stops_execution() {
        let mut host = SpyHost::default();
        let error = run(
            "numeros = [1]\nshow numeros[0]\nnumeros[1] = 1 / 0\nshow 2",
            &mut host,
            RuntimeLimits::default(),
        )
        .unwrap_err();
        assert_eq!(error.code, DiagnosticCode::IndexOutOfBounds);
        assert_eq!(host.output, "1\n");
    }

    #[test]
    fn invalid_index_types_are_rejected_before_any_output() {
        let mut host = SpyHost::default();
        let error = run(
            "show 1\nnumeros = [1]\nif false:\n    numeros[0] = \"x\"",
            &mut host,
            RuntimeLimits::default(),
        )
        .unwrap_err();
        assert_eq!(error.code, DiagnosticCode::TypeMismatch);
        assert!(host.output.is_empty());
    }

    #[test]
    fn short_circuit_skips_runtime_bounds_checks() {
        let mut host = SpyHost::default();
        run(
            "flags = [true]\nshow false and flags[10]\nshow true or flags[-1]\nif false:\n    flags[10] = false",
            &mut host, RuntimeLimits::default(),
        ).unwrap();
        assert_eq!(host.output, "false\ntrue\n");
    }

    #[test]
    fn direct_indexing_and_replacement_do_not_materialize_new_lists() {
        let mut host = SpyHost::default();
        let limits = RuntimeLimits {
            max_list_items: 2,
            max_total_list_items: 2,
            ..RuntimeLimits::default()
        };
        run(
            "numeros = [1, 2]\nnumeros[1] = numeros[0]\nshow numeros[1]",
            &mut host,
            limits,
        )
        .unwrap();
        assert_eq!(host.output, "1\n");
    }

    #[test]
    fn direct_text_indexing_charges_only_selected_text_copy() {
        let source = "nomes = [\"é\", \"abc\"]\nshow nomes[0]";
        let mut host = SpyHost::default();
        let limits = RuntimeLimits {
            max_total_text_bytes: 6,
            ..RuntimeLimits::default()
        };
        assert_eq!(
            run(source, &mut host, limits).unwrap_err().code,
            DiagnosticCode::RuntimeLimit
        );
        assert!(host.output.is_empty());
        let limits = RuntimeLimits {
            max_total_text_bytes: 7,
            ..RuntimeLimits::default()
        };
        run(source, &mut host, limits).unwrap();
        assert_eq!(host.output, "é\n");
    }

    #[test]
    fn charges_steps_for_indexed_assignment_and_access() {
        let source = "numeros = [1]\nnumeros[0] = 2\nshow numeros[0]";
        let mut host = SpyHost::default();
        let limits = RuntimeLimits {
            max_steps: 11,
            ..RuntimeLimits::default()
        };
        let error = run(source, &mut host, limits).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::RuntimeLimit);
        assert!(host.output.is_empty());

        let limits = RuntimeLimits {
            max_steps: 12,
            ..RuntimeLimits::default()
        };
        run(source, &mut host, limits).unwrap();
        assert_eq!(host.output, "2\n");
    }

    #[test]
    fn executes_both_function_forms_and_command_style_calls() {
        let mut host = SpyHost::default();
        run(
            "fn soma(a, b):\n    return a + b\nfn multiplicar(int a, int b) -> int:\n    a * b\nfn dobro(n):\n    return n * 2\nresultado = dobro 21\nshow resultado\nshow soma(10, 5)\nshow multiplicar(3, 4)",
            &mut host, RuntimeLimits::default(),
        ).unwrap();
        assert_eq!(host.output, "42\n15\n12\n");
    }

    #[test]
    fn declarations_do_not_execute_their_bodies() {
        let mut host = SpyHost::default();
        run(
            "show 1\nfn nao_chamada():\n    show 999\nshow 2",
            &mut host,
            RuntimeLimits::default(),
        )
        .unwrap();
        assert_eq!(host.output, "1\n2\n");
    }

    #[test]
    fn executes_forward_calls_and_restores_caller_frames() {
        let mut host = SpyHost::default();
        run(
            "x = 10\nshow calcular(x)\nfn calcular(x):\n    local = dobro(x)\n    x = x + 1\n    return local + x\nfn dobro(x):\n    local = x * 2\n    return local\nshow x\nshow calcular(3)\nshow x",
            &mut host, RuntimeLimits::default(),
        ).unwrap();
        assert_eq!(host.output, "31\n10\n10\n10\n");
    }

    #[test]
    fn evaluates_arguments_once_in_left_to_right_order_in_the_caller() {
        let mut host = SpyHost::default();
        run(
            "fn registrar(n):\n    show n\n    return n\nfn juntar(a, b):\n    return a * 10 + b\nx = 2\nshow juntar(registrar(1), registrar(x))\nshow x",
            &mut host, RuntimeLimits::default(),
        ).unwrap();
        assert_eq!(host.output, "1\n2\n12\n2\n");
    }

    #[test]
    fn permits_nested_arguments_without_treating_them_as_recursive_bodies() {
        let mut host = SpyHost::default();
        let limits = RuntimeLimits {
            max_call_depth: 1,
            ..RuntimeLimits::default()
        };
        run(
            "fn dobro(n):\n    return n * 2\nshow dobro(dobro(3))\nshow dobro(2)",
            &mut host,
            limits,
        )
        .unwrap();
        assert_eq!(host.output, "12\n4\n");
    }

    #[test]
    fn exits_actions_by_bare_return_or_fallthrough() {
        let mut host = SpyHost::default();
        run(
            "fn cumprimentar(nome):\n    show \"Olá {nome}\"\nfn parar(cond):\n    if cond:\n        return\n    show \"continua\"\ncumprimentar(\"Gabriel\")\nparar(true)\nparar(false)\nshow \"fim\"",
            &mut host, RuntimeLimits::default(),
        ).unwrap();
        assert_eq!(host.output, "Olá Gabriel\ncontinua\nfim\n");
    }

    #[test]
    fn propagates_returns_through_nested_for_and_if_blocks() {
        let mut host = SpyHost::default();
        run(
            "fn procurar(itens):\n    for n in itens:\n        local = n + 1\n        if n > 1:\n            return local\n        show n\n    return 0\nshow procurar([1, 3, 5])\nshow procurar([])\nshow procurar([4])",
            &mut host, RuntimeLimits::default(),
        ).unwrap();
        assert_eq!(host.output, "1\n4\n0\n5\n");
    }

    #[test]
    fn propagates_else_returns_and_skips_unreachable_statements() {
        let mut host = SpyHost::default();
        run(
            "fn escolher(cond):\n    if cond:\n        return 1\n    else:\n        return 2\n    show \"não executar\"\nshow escolher(true)\nshow escolher(false)",
            &mut host, RuntimeLimits::default(),
        ).unwrap();
        assert_eq!(host.output, "1\n2\n");
    }

    #[test]
    fn passes_lists_by_value_and_moves_returns_without_aliasing_caller_slots() {
        let mut host = SpyHost::default();
        run(
            "fn alterar(numeros):\n    numeros[0] = 9\n    return numeros\nlista = [1, 2]\nresultado = alterar(lista)\nshow resultado\nshow lista\nshow alterar(lista)[0]\nfn vazio():\n    return []\ntext nomes = vazio()\nshow nomes",
            &mut host, RuntimeLimits::default(),
        ).unwrap();
        assert_eq!(host.output, "[9, 2]\n[1, 2]\n9\n[]\n");
    }

    #[test]
    fn recreates_function_and_iteration_locals_across_calls() {
        let mut host = SpyHost::default();
        run(
            "fn somar(itens):\n    total = 0\n    for n in itens:\n        local = n * 2\n        total = total + local\n    return total\nfor n in [1, 2]:\n    show somar([n, n])\nshow somar([5])",
            &mut host, RuntimeLimits::default(),
        ).unwrap();
        assert_eq!(host.output, "4\n8\n10\n");
    }

    #[test]
    fn skipped_logical_operands_do_not_execute_function_bodies() {
        let mut host = SpyHost::default();
        run(
            "fn perigosa():\n    show \"não executar\"\n    return 1 / 0 == 0\nshow false and perigosa()\nshow true or perigosa()",
            &mut host, RuntimeLimits { max_call_depth: 0, ..RuntimeLimits::default() },
        ).unwrap();
        assert_eq!(host.output, "false\ntrue\n");
    }

    #[test]
    fn function_failure_preserves_body_span_and_stops_caller() {
        let mut host = SpyHost::default();
        let source = "fn falha(n):\n    show \"dentro\"\n    return 10 / n\nshow \"antes\"\nshow falha(0)\nshow \"depois\"";
        let error = run(source, &mut host, RuntimeLimits::default()).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::DivisionByZero);
        let span = error.primary_span.unwrap();
        assert_eq!(&source[span.start_byte()..span.end_byte()], "10 / n");
        assert_eq!(host.output, "antes\ndentro\n");
    }

    #[test]
    fn checks_invalid_functions_before_any_host_output() {
        let mut host = SpyHost::default();
        let error = run(
            "show 1\nfn dobro(n):\n    return n * 2\nshow dobro(true)",
            &mut host,
            RuntimeLimits::default(),
        )
        .unwrap_err();
        assert_eq!(error.code, DiagnosticCode::TypeMismatch);
        assert!(host.output.is_empty());
    }

    #[test]
    fn charges_function_frame_slots_and_body_to_the_shared_step_budget() {
        let source = "fn dobro(n):\n    return n * 2\nshow dobro(21)";
        let mut host = SpyHost::default();
        let error = run(
            source,
            &mut host,
            RuntimeLimits {
                max_steps: 8,
                ..RuntimeLimits::default()
            },
        )
        .unwrap_err();
        assert_eq!(error.code, DiagnosticCode::RuntimeLimit);
        assert!(host.output.is_empty());
        run(
            source,
            &mut host,
            RuntimeLimits {
                max_steps: 9,
                ..RuntimeLimits::default()
            },
        )
        .unwrap();
        assert_eq!(host.output, "42\n");

        let source = "fn f():\n    return 1\n    a = 2\n    b = 3\n    c = 4\n    d = 5\nshow f()";
        let error = run(
            source,
            &mut SpyHost::default(),
            RuntimeLimits {
                max_steps: 5,
                ..RuntimeLimits::default()
            },
        )
        .unwrap_err();
        assert_eq!(error.code, DiagnosticCode::RuntimeLimit);
        assert!(error.message.contains("allocating function frame"));
    }

    #[test]
    fn function_calls_share_cumulative_text_list_and_output_budgets() {
        let mut host = SpyHost::default();
        let source = "fn copiar(t):\n    return t\nshow copiar(\"ab\")";
        let error = run(
            source,
            &mut host,
            RuntimeLimits {
                max_total_text_bytes: 3,
                ..RuntimeLimits::default()
            },
        )
        .unwrap_err();
        assert_eq!(error.code, DiagnosticCode::RuntimeLimit);
        assert!(host.output.is_empty());
        run(
            source,
            &mut host,
            RuntimeLimits {
                max_total_text_bytes: 4,
                ..RuntimeLimits::default()
            },
        )
        .unwrap();
        assert_eq!(host.output, "ab\n");

        let mut host = SpyHost::default();
        let source = "fn copiar(itens):\n    return itens\nshow copiar([1, 2])";
        let error = run(
            source,
            &mut host,
            RuntimeLimits {
                max_total_list_items: 3,
                ..RuntimeLimits::default()
            },
        )
        .unwrap_err();
        assert_eq!(error.code, DiagnosticCode::RuntimeLimit);
        assert!(host.output.is_empty());
        run(
            source,
            &mut host,
            RuntimeLimits {
                max_total_list_items: 4,
                ..RuntimeLimits::default()
            },
        )
        .unwrap();
        assert_eq!(host.output, "[1, 2]\n");

        let mut host = SpyHost::default();
        let error = run(
            "fn diga():\n    show \"ab\"\ndiga()\ndiga()",
            &mut host,
            RuntimeLimits {
                max_output_bytes: 5,
                ..RuntimeLimits::default()
            },
        )
        .unwrap_err();
        assert_eq!(error.code, DiagnosticCode::RuntimeLimit);
        assert_eq!(host.output, "ab\n");
    }

    #[test]
    fn enforces_configured_call_depth_and_resets_it_between_calls() {
        let source = "fn externo(n):\n    return interno(n)\nfn interno(n):\n    return n * 2\nshow externo(3)\nshow externo(4)";
        let mut host = SpyHost::default();
        let error = run(
            source,
            &mut host,
            RuntimeLimits {
                max_call_depth: 1,
                ..RuntimeLimits::default()
            },
        )
        .unwrap_err();
        assert_eq!(error.code, DiagnosticCode::RuntimeLimit);
        assert!(error.message.contains("call depth"));
        assert!(host.output.is_empty());
        run(
            source,
            &mut host,
            RuntimeLimits {
                max_call_depth: 2,
                ..RuntimeLimits::default()
            },
        )
        .unwrap();
        assert_eq!(host.output, "6\n8\n");
    }

    #[test]
    fn enforces_hard_call_depth_ceiling_even_if_host_requests_more() {
        use std::fmt::Write;
        fn chain(count: usize) -> String {
            let mut source = String::from("show f0(1)\n");
            for n in 0..count - 1 {
                writeln!(&mut source, "fn f{n}(x):\n    return f{}(x)", n + 1).unwrap();
            }
            writeln!(&mut source, "fn f{}(x):\n    return x", count - 1).unwrap();
            source
        }
        let mut host = SpyHost::default();
        run(&chain(MAX_CALL_DEPTH), &mut host, RuntimeLimits::default()).unwrap();
        assert_eq!(host.output, "1\n");

        let mut host = SpyHost::default();
        let error = run(
            &chain(MAX_CALL_DEPTH + 1),
            &mut host,
            RuntimeLimits {
                max_call_depth: usize::MAX,
                ..RuntimeLimits::default()
            },
        )
        .unwrap_err();
        assert_eq!(error.code, DiagnosticCode::RuntimeLimit);
        assert!(error.message.contains("call depth"));
        assert!(host.output.is_empty());
    }

    #[test]
    fn shares_native_evaluation_descent_budget_across_function_bodies() {
        // Each individual expression is within parser depth limits; the
        // suspended arithmetic chain in f0 and active chain in f1 together
        // exceed the safe evaluator descent.
        let additions = " + 1".repeat(72);
        let source = format!(
            "fn f0(n):\n    return f1(n){additions}\nfn f1(n):\n    return n{additions}\nshow f0(1)"
        );
        let mut host = SpyHost::default();
        let error = run(&source, &mut host, RuntimeLimits::default()).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::RuntimeLimit);
        assert!(error.message.contains("evaluation depth"));
        assert!(host.output.is_empty());
    }

    #[test]
    fn function_errors_do_not_reset_host_failure_handling() {
        struct RejectingHost;
        impl RuntimeHost for RejectingHost {
            fn emit_output(&mut self, _: &str) -> Result<(), String> {
                Err("host unavailable".into())
            }
        }
        let error = run(
            "fn falar():\n    show 1\nfalar()",
            &mut RejectingHost,
            RuntimeLimits::default(),
        )
        .unwrap_err();
        assert_eq!(error.code, DiagnosticCode::InternalError);
        assert!(error.message.contains("host unavailable"));
    }

    #[test]
    fn executes_float_arithmetic_with_distinct_integer_division_and_decimal_display() {
        let mut host = SpyHost::default();
        run("show 10 / 4\nshow 10.0 / 4.0\nshow 2.0 * 3.0\nshow -5.5 % 2.0\nshow -0.0\nshow 0.1 + 0.2\nshow 1.5 < 2.0",
            &mut host, RuntimeLimits::default()).unwrap();
        assert_eq!(
            host.output,
            "2\n2.5\n6.0\n-1.5\n0.0\n0.30000000000000004\ntrue\n"
        );
    }

    #[test]
    fn executes_float_lists_indexing_iteration_interpolation_and_function_frames() {
        let mut host = SpyHost::default();
        run("fn dobro(x):\n    return x * 2.0\nfn media(float a, float b) -> float:\n    (a + b) / 2.0\nfn alterar(itens):\n    itens[0] = 7.5\n    return itens\nfloat medidas = [1.25, 2.0]\nfor medida in medidas:\n    show dobro(medida)\nshow media(medidas[0], medidas[1])\nshow alterar(medidas)\nshow medidas\nvalor = medidas[1]\nshow \"Medida: {valor}\"\nshow medidas == [1.25, 2.0]",
            &mut host, RuntimeLimits::default()).unwrap();
        assert_eq!(
            host.output,
            "2.5\n4.0\n1.625\n[7.5, 2.0]\n[1.25, 2.0]\nMedida: 2.0\ntrue\n"
        );
    }

    #[test]
    fn stops_on_float_division_and_overflow_without_non_finite_output() {
        for operation in ["1.0 / -0.0", "1.0 % 0.0"] {
            let mut host = SpyHost::default();
            let error = run(
                &format!("show 1\nshow {operation}\nshow 2"),
                &mut host,
                RuntimeLimits::default(),
            )
            .unwrap_err();
            assert_eq!(error.code, DiagnosticCode::DivisionByZero);
            assert_eq!(host.output, "1\n");
        }
        let mut host = SpyHost::default();
        let source = format!("show 1\nshow 1{}.0 * 10.0\nshow 2", "0".repeat(308));
        let error = run(&source, &mut host, RuntimeLimits::default()).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::ArithmeticOverflow);
        assert_eq!(host.output, "1\n");
    }

    #[test]
    fn applies_existing_output_and_text_budgets_to_float_rendering() {
        let mut host = SpyHost::default();
        let error = run(
            "show 2.0",
            &mut host,
            RuntimeLimits {
                max_output_bytes: 3,
                ..RuntimeLimits::default()
            },
        )
        .unwrap_err();
        assert_eq!(error.code, DiagnosticCode::RuntimeLimit);
        assert!(host.output.is_empty());
        run(
            "show 2.0",
            &mut host,
            RuntimeLimits {
                max_output_bytes: 4,
                ..RuntimeLimits::default()
            },
        )
        .unwrap();
        assert_eq!(host.output, "2.0\n");
        let mut host = SpyHost::default();
        let error = run(
            "n = 2.0\nshow \"{n}\"",
            &mut host,
            RuntimeLimits {
                max_text_bytes: 2,
                ..RuntimeLimits::default()
            },
        )
        .unwrap_err();
        assert_eq!(error.code, DiagnosticCode::RuntimeLimit);
        assert!(host.output.is_empty());
    }

    #[derive(Default)]
    struct InputHost {
        input: std::collections::VecDeque<Vec<u8>>,
        output: String,
        read_limits: Vec<usize>,
        output_at_read: Vec<String>,
        failure: Option<InputError>,
    }

    impl InputHost {
        fn with_lines(lines: &[&str]) -> Self {
            Self {
                input: lines.iter().map(|line| line.as_bytes().to_vec()).collect(),
                ..Self::default()
            }
        }
    }

    impl RuntimeHost for InputHost {
        fn emit_output(&mut self, text: &str) -> Result<(), String> {
            self.output.push_str(text);
            Ok(())
        }

        fn read_input(&mut self, max_bytes: usize) -> Result<Option<Vec<u8>>, InputError> {
            self.read_limits.push(max_bytes);
            self.output_at_read.push(self.output.clone());
            if let Some(error) = self.failure {
                return Err(error);
            }
            // Deliberately permit an over-limit response to test Core's
            // second validation even when the host violates its contract.
            Ok(self.input.pop_front())
        }
    }

    fn run_restricted(
        text: &str,
        host: &mut impl RuntimeHost,
        capabilities: CapabilitySet,
    ) -> Result<(), Diagnostic> {
        let source = SourceFile::from_bytes(
            FileId::new(1),
            "test.abs".to_string(),
            text.as_bytes().to_vec(),
        )
        .unwrap();
        let checked = check_program(resolve_program(lower_program(parse_program(&source)?))?)?;
        run_program_with_capabilities(&checked, host, RuntimeLimits::default(), capabilities)
    }

    #[test]
    fn restricted_pure_program_needs_no_permissions() {
        let mut host = InputHost::default();
        run_restricted("x = len([1, 2]) + 1", &mut host, CapabilitySet::none()).unwrap();
        assert!(host.output.is_empty());
        assert!(host.read_limits.is_empty());
    }

    #[test]
    fn missing_write_grant_prevents_any_output() {
        let mut host = InputHost::default();
        let error = run_restricted("show 42", &mut host, CapabilitySet::none()).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::CapabilityDenied);
        assert_eq!(error.code.as_str(), "ABS-CAP-001");
        assert!(error.message.contains("console.write"));
        assert_eq!(error.primary_span.unwrap().start_byte(), 0);
        assert!(host.output.is_empty());
        assert!(host.read_limits.is_empty());
    }

    #[test]
    fn missing_read_grant_prevents_even_earlier_allowed_output() {
        let mut host = InputHost::with_lines(&["Gabriel"]);
        let error = run_restricted(
            "show 1\nask nome = \"Nome? \"",
            &mut host,
            CapabilitySet::none().with(Effect::ConsoleWrite),
        )
        .unwrap_err();
        assert_eq!(error.code, DiagnosticCode::CapabilityDenied);
        assert_eq!(error.primary_span.unwrap().start_byte(), 7);
        assert!(error.message.contains("console.read"));
        assert!(host.output.is_empty());
        assert!(host.read_limits.is_empty());
        assert_eq!(host.input.len(), 1);
    }

    #[test]
    fn read_grant_does_not_allow_prompt() {
        let mut host = InputHost::with_lines(&["Gabriel"]);
        let error = run_restricted(
            "ask nome = \"Nome? \"",
            &mut host,
            CapabilitySet::none().with(Effect::ConsoleRead),
        )
        .unwrap_err();
        assert_eq!(error.code, DiagnosticCode::CapabilityDenied);
        assert!(error.message.contains("console.write"));
        assert!(host.output.is_empty());
        assert!(host.read_limits.is_empty());
    }

    #[test]
    fn conservative_preflight_checks_potentially_unexecuted_effects() {
        for text in [
            "if false:\n    ask nome",
            "int itens = []\nfor item in itens:\n    ask int numero",
            "fn teste():\n    ask bool resposta\n    return resposta\nx = false and teste()",
        ] {
            let mut host = InputHost::default();
            let error = run_restricted(text, &mut host, CapabilitySet::none()).unwrap_err();
            assert_eq!(error.code, DiagnosticCode::CapabilityDenied, "{text}");
            assert!(host.read_limits.is_empty());
            assert!(host.output.is_empty());
        }
    }

    #[test]
    fn restricted_run_follows_reachable_functions_transitively() {
        let mut host = InputHost::default();
        let error = run_restricted(
            "fn a():\n    b()\nfn b():\n    ask nome\nshow 1\na()",
            &mut host,
            CapabilitySet::none().with(Effect::ConsoleWrite),
        )
        .unwrap_err();
        assert_eq!(error.code, DiagnosticCode::CapabilityDenied);
        assert!(host.output.is_empty());
        assert!(host.read_limits.is_empty());
    }

    #[test]
    fn uncalled_function_does_not_require_authority() {
        let mut host = InputHost::default();
        run_restricted(
            "fn unused():\n    ask nome\n    show nome\nx = 1",
            &mut host,
            CapabilitySet::none(),
        )
        .unwrap();
        assert!(host.output.is_empty());
        assert!(host.read_limits.is_empty());
    }

    #[test]
    fn restricted_run_can_grant_read_or_write_separately() {
        let mut host = InputHost::with_lines(&["Gabriel"]);
        run_restricted(
            "ask nome",
            &mut host,
            CapabilitySet::none().with(Effect::ConsoleRead),
        )
        .unwrap();
        assert_eq!(host.read_limits.len(), 1);
        assert!(host.output.is_empty());
        run_restricted(
            "show 42",
            &mut host,
            CapabilitySet::none().with(Effect::ConsoleWrite),
        )
        .unwrap();
        assert_eq!(host.output, "42\n");
        assert_eq!(host.read_limits.len(), 1);
    }

    #[test]
    fn explicit_console_grants_preserve_interactive_execution() {
        let mut host = InputHost::with_lines(&["42"]);
        run_restricted(
            "ask int numero = \"Numero? \"\nshow numero",
            &mut host,
            CapabilitySet::console(),
        )
        .unwrap();
        assert_eq!(host.output, "Numero? 42\n");
        assert_eq!(host.output_at_read, ["Numero? "]);
    }

    #[test]
    fn executes_typed_and_untyped_ask_and_emits_prompts_before_reading() {
        let mut host = InputHost::with_lines(&["Gabriel", "25", "1.75", "true"]);
        run("ask nome = \"Nome: \"\nask int idade = \"Idade: \"\nask float altura\nask bool ativo\nshow \"Olá, {nome}!\"\nshow idade + 1\nshow altura\nshow ativo", &mut host, RuntimeLimits::default()).unwrap();
        assert_eq!(host.output, "Nome: Idade: Olá, Gabriel!\n26\n1.75\ntrue\n");
        assert_eq!(
            host.output_at_read,
            ["Nome: ", "Nome: Idade: ", "Nome: Idade: ", "Nome: Idade: "]
        );
        assert_eq!(host.read_limits.len(), 4);
    }

    #[test]
    fn preserves_existing_scalar_types_without_explicit_input_annotation() {
        let mut host = InputHost::with_lines(&["30", "2", "false", ""]);
        run("idade = 25\naltura = 1.75\nativo = true\nnome = \"Gabriel\"\nask idade = \"Idade anterior: {idade}; nova: \"\nask altura\nask ativo\nask nome\nshow idade\nshow altura\nshow ativo\nshow nome", &mut host, RuntimeLimits::default()).unwrap();
        assert_eq!(host.output, "Idade anterior: 25; nova: 30\n2.0\nfalse\n\n");
    }

    #[test]
    fn executes_ask_inside_functions_and_repeated_block_scopes() {
        let mut host = InputHost::with_lines(&["2", "3", "4"]);
        run("fn ler() -> int:\n    ask int n\n    n\ntotal = 0\nfor i in [1, 2]:\n    ask int quantidade\n    total = total + quantidade\nshow total\nshow ler()", &mut host, RuntimeLimits::default()).unwrap();
        assert_eq!(host.output, "5\n4\n");
        assert_eq!(host.read_limits.len(), 3);
    }

    #[test]
    fn skips_reads_in_unselected_branches_and_uninvoked_functions() {
        let mut host = InputHost::default();
        run("fn ler():\n    ask nome = \"Não ler: \"\n    return nome\nif false:\n    ask nome\nfor i in [1, 2]:\n    if false:\n        ask int valor\nshow 1", &mut host, RuntimeLimits::default()).unwrap();
        assert!(host.read_limits.is_empty());
        assert_eq!(host.output, "1\n");
    }

    #[test]
    fn does_not_read_or_emit_prompt_when_static_analysis_fails() {
        let mut host = InputHost::with_lines(&["secret"]);
        let error = run(
            "ask nome = \"Nome: \"\nshow nome + 1",
            &mut host,
            RuntimeLimits::default(),
        )
        .unwrap_err();
        assert_eq!(error.code, DiagnosticCode::TypeMismatch);
        assert!(host.read_limits.is_empty());
        assert!(host.output.is_empty());
    }

    #[test]
    fn stops_on_bad_input_without_echoing_it_or_running_later_statements() {
        let mut host = InputHost::with_lines(&["segredo"]);
        let error = run(
            "show 1\nask int idade = \"Idade: \"\nshow idade\nshow 2",
            &mut host,
            RuntimeLimits::default(),
        )
        .unwrap_err();
        assert_eq!(error.code, DiagnosticCode::InvalidInput);
        assert_eq!(host.output, "1\nIdade: ");
        assert!(!error.message.contains("segredo"));
        assert_eq!(host.read_limits.len(), 1);
    }

    #[test]
    fn distinguishes_empty_text_eof_and_host_failures() {
        let mut host = InputHost::with_lines(&[""]);
        run("ask nome\nshow nome", &mut host, RuntimeLimits::default()).unwrap();
        assert_eq!(host.output, "\n");
        let error = run("ask nome", &mut host, RuntimeLimits::default()).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::EndOfInput);
        host.failure = Some(InputError::Io);
        let error = run("ask nome", &mut host, RuntimeLimits::default()).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::InputUnavailable);
        let error = run(
            "ask nome",
            &mut SpyHost::default(),
            RuntimeLimits::default(),
        )
        .unwrap_err();
        assert_eq!(error.code, DiagnosticCode::InputUnavailable);
    }

    #[test]
    fn enforces_per_line_total_input_and_text_limits_before_host_allocation() {
        let mut host = InputHost::with_lines(&["1234"]);
        let error = run(
            "ask int n",
            &mut host,
            RuntimeLimits {
                max_input_bytes: 3,
                ..RuntimeLimits::default()
            },
        )
        .unwrap_err();
        assert_eq!(error.code, DiagnosticCode::RuntimeLimit);
        assert_eq!(host.read_limits, [3]);

        let mut host = InputHost::with_lines(&["12", "34"]);
        let error = run(
            "ask int a\nask int b",
            &mut host,
            RuntimeLimits {
                max_total_input_bytes: 3,
                ..RuntimeLimits::default()
            },
        )
        .unwrap_err();
        assert_eq!(error.code, DiagnosticCode::RuntimeLimit);
        assert_eq!(host.read_limits, [3, 1]);

        let mut host = InputHost::with_lines(&["abc", "de"]);
        let error = run(
            "ask a\nask b",
            &mut host,
            RuntimeLimits {
                max_total_text_bytes: 4,
                ..RuntimeLimits::default()
            },
        )
        .unwrap_err();
        assert_eq!(error.code, DiagnosticCode::RuntimeLimit);
        assert_eq!(host.read_limits, [4, 1]);

        let mut host = InputHost::with_lines(&["abc"]);
        let error = run(
            "ask a",
            &mut host,
            RuntimeLimits {
                max_text_bytes: 2,
                ..RuntimeLimits::default()
            },
        )
        .unwrap_err();
        assert_eq!(error.code, DiagnosticCode::RuntimeLimit);
        assert_eq!(host.read_limits, [2]);
    }

    #[test]
    fn checks_output_budget_before_reading_and_propagates_host_limit() {
        let mut host = InputHost::with_lines(&["1"]);
        let error = run(
            "ask int n = \"abc\"",
            &mut host,
            RuntimeLimits {
                max_output_bytes: 2,
                ..RuntimeLimits::default()
            },
        )
        .unwrap_err();
        assert_eq!(error.code, DiagnosticCode::RuntimeLimit);
        assert!(host.read_limits.is_empty());
        assert!(host.output.is_empty());

        host.failure = Some(InputError::TooLarge);
        let error = run("ask int n", &mut host, RuntimeLimits::default()).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::RuntimeLimit);
    }

    #[test]
    fn counts_input_budgets_across_function_frames_and_rejects_controls() {
        let mut host = InputHost::with_lines(&["12", "34"]);
        let error = run(
            "fn ler():\n    ask int x\n    return x\nshow ler()\nshow ler()",
            &mut host,
            RuntimeLimits {
                max_total_input_bytes: 3,
                ..RuntimeLimits::default()
            },
        )
        .unwrap_err();
        assert_eq!(host.output, "12\n");
        assert_eq!(error.code, DiagnosticCode::RuntimeLimit);
        assert_eq!(host.read_limits, [3, 1]);

        let mut host = InputHost::with_lines(&["\u{1b}[31m"]);
        let error = run("ask nome\nshow nome", &mut host, RuntimeLimits::default()).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::InvalidInput);
        assert!(host.output.is_empty());
    }
}
