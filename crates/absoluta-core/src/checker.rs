use crate::diag::{Diagnostic, DiagnosticCode};
use crate::float::FiniteFloat;
use crate::infer::{Signature, infer_signatures};
use crate::intent::Builtin;
use crate::lower::{LoweredExpr, LoweredExprKind};
use crate::resolve::{
    AssignmentKind, FunctionId, ResolvedClassify, ResolvedExpr, ResolvedExprKind, ResolvedProgram,
    ResolvedStmt, ResolvedStmtKind, ResolvedTableEquality, ResolvedTableFilter, SlotId,
};
use crate::source::Span;
use crate::syntax::{BinaryOp, ColumnDecl, ScalarType, TextPart, TypeAnnotation, UnaryOp};
use crate::table::{ColumnSpec, MAX_COLUMNS, MAX_SCHEMAS, Schema, SchemaId, Separator, identifier};
use crate::types::Type;

#[derive(Debug, PartialEq, Eq)]
pub struct CheckedProgram {
    models: crate::model_schema::ModelRegistry,
    statements: Vec<CheckedStmt>,
    slot_types: Vec<Type>,
    functions: Vec<CheckedFunction>,
    table_schemas: Vec<Schema>,
    first_table_span: Option<Span>,
    first_inspection_span: Option<Span>,
    first_ai_span: Option<Span>,
    // An explicit checker choice, not a grant. Only the trusted experimental
    // port may consume this mode, and must independently preflight.
    #[cfg(feature = "experimental-files")]
    file_data_execution: bool,
}

impl CheckedProgram {
    pub fn models(&self) -> &crate::model_schema::ModelRegistry {
        &self.models
    }

    pub fn statements(&self) -> &[CheckedStmt] {
        &self.statements
    }

    pub fn slot_types(&self) -> &[Type] {
        &self.slot_types
    }

    pub fn functions(&self) -> &[CheckedFunction] {
        &self.functions
    }

    pub(crate) fn table_schema(&self, id: SchemaId) -> Option<&Schema> {
        self.table_schemas.get(id.index())
    }

    pub fn requires_ai(&self) -> bool {
        self.first_ai_span.is_some()
    }

    pub(crate) fn ai_span(&self) -> Option<Span> {
        self.first_ai_span
    }

    fn require_no_ai(&self) -> Result<(), Diagnostic> {
        match self.first_ai_span {
            Some(span) => Err(ai_unavailable(span)),
            None => Ok(()),
        }
    }

    /// The ordinary console-only path never executes table or document programs.
    pub(crate) fn require_non_table_execution(&self) -> Result<(), Diagnostic> {
        self.require_no_ai()?;
        if let Some(span) = self.first_inspection_span {
            return Err(Diagnostic::error(
                DiagnosticCode::UnsupportedFeature,
                "document inspection requires explicit simulation or authorized experimental file execution",
                Some(span),
            ));
        }
        if self.table_schemas.is_empty() {
            Ok(())
        } else {
            Err(Diagnostic::error(
                DiagnosticCode::UnsupportedFeature,
                "table execution requires explicit simulation or authorized experimental file execution",
                self.first_table_span,
            ))
        }
    }

    /// Simulation-checked tables and documents never authorize a real file port.
    /// Ordinary scalar programs retain the existing port API.
    #[cfg(feature = "experimental-files")]
    pub(crate) fn require_file_port_execution(&self) -> Result<(), Diagnostic> {
        self.require_no_ai()?;
        self.require_file_data_execution()
    }

    #[cfg(feature = "experimental-files")]
    pub(crate) fn require_live_file_execution(&self) -> Result<(), Diagnostic> {
        if !self.file_data_execution {
            return Err(Diagnostic::error(
                DiagnosticCode::UnsupportedFeature,
                "live AI requires explicit experimental execution checking",
                self.first_ai_span,
            ));
        }
        self.require_file_data_execution()
    }

    #[cfg(feature = "experimental-files")]
    fn require_file_data_execution(&self) -> Result<(), Diagnostic> {
        if !self.file_data_execution
            && let Some(span) = self.first_inspection_span
        {
            return Err(Diagnostic::error(
                DiagnosticCode::UnsupportedFeature,
                "document inspection requires the explicit experimental checker",
                Some(span),
            ));
        }
        if self.table_schemas.is_empty() || self.file_data_execution {
            Ok(())
        } else {
            Err(Diagnostic::error(
                DiagnosticCode::UnsupportedFeature,
                "table file execution requires the explicit experimental checker",
                self.first_table_span,
            ))
        }
    }
}

/// A fully typed analysis, possibly containing table operations that are
/// executable only through explicitly selected file hosts. The checker owns executable
/// construction; the analysis preview is not an executable program.
///
/// ```compile_fail
/// use absoluta_core::{CheckedAnalysis, analyze_effects};
/// fn cannot_run_effect_analysis(preview: &CheckedAnalysis) {
///     let _ = analyze_effects(preview);
/// }
/// ```
#[derive(Debug, PartialEq, Eq)]
pub struct CheckedAnalysis {
    models: crate::model_schema::ModelRegistry,
    statements: Vec<CheckedStmt>,
    slot_types: Vec<Type>,
    functions: Vec<CheckedFunction>,
    table_schemas: Vec<Schema>,
    first_table_span: Option<Span>,
    first_inspection_span: Option<Span>,
    first_ai_span: Option<Span>,
}

impl CheckedAnalysis {
    pub fn models(&self) -> &crate::model_schema::ModelRegistry {
        &self.models
    }

    pub fn statements(&self) -> &[CheckedStmt] {
        &self.statements
    }

    pub fn slot_types(&self) -> &[Type] {
        &self.slot_types
    }

    pub fn functions(&self) -> &[CheckedFunction] {
        &self.functions
    }

    pub fn table_schemas(&self) -> &[Schema] {
        &self.table_schemas
    }

    /// Static AI intent exists somewhere in the source, even in an
    /// unselected branch. This is a potential requirement, not a grant.
    pub fn requires_ai(&self) -> bool {
        self.first_ai_span.is_some()
    }

    pub fn schema(&self, id: SchemaId) -> Option<&Schema> {
        self.table_schemas.get(id.index())
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct CheckedFunction {
    id: FunctionId,
    name: String,
    span: Span,
    parameter_types: Vec<Type>,
    return_type: Type,
    statements: Vec<CheckedStmt>,
    slot_types: Vec<Type>,
    // Preserve the previous logical frame charge for every model field.
    logical_slot_count: usize,
}

impl CheckedFunction {
    pub fn id(&self) -> FunctionId {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn span(&self) -> Span {
        self.span
    }

    pub fn parameter_types(&self) -> &[Type] {
        &self.parameter_types
    }

    pub fn return_type(&self) -> Type {
        self.return_type
    }

    pub fn statements(&self) -> &[CheckedStmt] {
        &self.statements
    }

    pub fn slot_types(&self) -> &[Type] {
        &self.slot_types
    }

    pub(crate) fn logical_slot_count(&self) -> usize {
        self.logical_slot_count
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct CheckedStmt {
    pub kind: CheckedStmtKind,
    pub span: Span,
}

#[derive(Debug, PartialEq, Eq)]
pub struct CheckedModelBinding {
    pub model: crate::model_schema::ModelId,
    pub slot: SlotId,
    pub fields: Vec<CheckedModelField>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct CheckedModelConstruction {
    pub model: crate::model_schema::ModelId,
    pub fields: Vec<CheckedModelField>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct CheckedModelValueBinding {
    pub ty: Type,
    pub slot: SlotId,
    pub value: CheckedExpr,
}

#[derive(Debug, PartialEq, Eq)]
pub struct CheckedModelListBinding {
    pub model: crate::model_schema::ModelId,
    pub slot: SlotId,
    pub items: Vec<CheckedExpr>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct CheckedModelField {
    pub position: usize,
    pub name_span: Span,
    pub value: CheckedExpr,
}

#[derive(Debug, PartialEq, Eq)]
pub struct CheckedNominalWrapperBinding {
    pub kind: crate::types::NominalWrapper,
    pub slot: SlotId,
    pub init: crate::syntax::NominalWrapperInit<CheckedExpr>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct CheckedWrapperBinding {
    pub flag: SlotId,
    pub active: bool,
    pub payload: Option<(SlotId, CheckedExpr)>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum CheckedStmtKind {
    WrapperBinding(Box<CheckedWrapperBinding>),
    NominalWrapperBinding(Box<CheckedNominalWrapperBinding>),
    ModelBinding(Box<CheckedModelBinding>),
    ModelValueBinding(Box<CheckedModelValueBinding>),
    ModelListBinding(Box<CheckedModelListBinding>),
    Ask {
        slot: SlotId,
        action: AssignmentKind,
        name_span: Span,
        input_type: ScalarType,
        prompt: Option<Box<CheckedExpr>>,
    },
    Return(Option<Box<CheckedExpr>>),

    Assignment {
        slot: SlotId,
        action: AssignmentKind,
        name_span: Span,
        value: CheckedExpr,
    },

    IndexAssignment {
        slot: SlotId,
        name_span: Span,
        index: Box<CheckedExpr>,
        value: CheckedExpr,
    },

    ListAction {
        slot: SlotId,
        name_span: Span,
        action: crate::syntax::ListActionKind,
        action_span: Span,
        argument: CheckedExpr,
    },

    Call(CheckedExpr),

    For {
        slot: SlotId,
        name_span: Span,
        iterable: CheckedExpr,
        body: Vec<CheckedStmt>,
    },

    If {
        branches: Vec<(CheckedExpr, Vec<CheckedStmt>)>,
        else_body: Option<Vec<CheckedStmt>>,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub struct CheckedWrapperAccess {
    pub target: Box<CheckedExpr>,
    pub kind: crate::types::NominalWrapper,
    pub inspection: crate::resolve::WrapperInspection,
    pub ty: Type,
}

#[derive(Debug, PartialEq, Eq)]
pub struct CheckedModelProjection {
    pub target: Box<CheckedExpr>,
    pub model: crate::model_schema::ModelId,
    pub position: usize,
    pub ty: Type,
}

#[derive(Debug, PartialEq, Eq)]
pub struct CheckedExpr {
    pub kind: CheckedExprKind,
    pub ty: Type,
    pub span: Span,
}

#[derive(Debug, PartialEq, Eq)]
pub enum CheckedExprKind {
    Inspect {
        path: Box<CheckedExpr>,
        spec: Box<crate::table::InspectionSpec>,
    },
    ShowDocument {
        slot: SlotId,
        view: crate::syntax::DocumentView,
    },
    TableRead {
        schema: SchemaId,
        separator: Option<Separator>,
        path: Box<CheckedExpr>,
    },
    TableReadXlsx {
        schema: SchemaId,
        sheet: Box<str>,
        path: Box<CheckedExpr>,
    },
    Filter {
        table: SlotId,
        predicate: Box<CheckedTableEquality>,
    },
    Classify(Box<crate::ai::CheckedClassify>),
    Integer(i64),
    Float(FiniteFloat),
    Text(String),
    Interpolated(Vec<TextPart<CheckedExpr>>),
    Bool(bool),
    List(Vec<CheckedExpr>),
    Index {
        target: Box<CheckedExpr>,
        index: Box<CheckedExpr>,
    },
    Variable(SlotId),
    GuardedSlot(Box<crate::resolve::GuardedSlot>),
    WrapperAccess(Box<CheckedWrapperAccess>),
    ModelField(Box<CheckedModelProjection>),
    OptionalValue {
        kind: crate::types::NominalWrapper,
        value: Option<Box<CheckedExpr>>,
    },
    ModelListLiteral {
        model: crate::model_schema::ModelId,
        items: Vec<CheckedExpr>,
    },
    ModelConstruction(Box<CheckedModelConstruction>),

    Unary {
        op: UnaryOp,
        operand: Box<CheckedExpr>,
    },

    Binary {
        op: BinaryOp,
        left: Box<CheckedExpr>,
        right: Box<CheckedExpr>,
    },

    Call {
        callee: Builtin,
        args: Vec<CheckedExpr>,
    },
    FunctionCall {
        callee: FunctionId,
        args: Vec<CheckedExpr>,
    },
}

struct TypeChecker<'a> {
    models: &'a crate::model_schema::ModelRegistry,
    table_schemas: &'a mut Vec<Schema>,
    first_ai_span: Option<Span>,
    slot_types: Vec<Type>,
    signatures: &'a [Signature],
    return_type: Option<Type>,
}

pub(crate) fn ai_unavailable(span: Span) -> Diagnostic {
    Diagnostic::error(
        DiagnosticCode::UnsupportedFeature,
        "ai.classify is analysis-only outside explicit AI replay simulation",
        Some(span),
    )
}

pub fn check_program(program: ResolvedProgram) -> Result<CheckedProgram, Diagnostic> {
    let checked = check_program_for_simulation(program)?;
    checked.require_non_table_execution()?;
    Ok(checked)
}

/// Prepare typed table and document programs for fixture-backed simulation.
/// This checker does not authorize execution through the real file port.
pub fn check_program_for_simulation(
    program: ResolvedProgram,
) -> Result<CheckedProgram, Diagnostic> {
    let analysis = analyze_program(program)?;
    if let Some(span) = analysis.first_ai_span {
        return Err(ai_unavailable(span));
    }
    Ok(simulation_program(analysis))
}

/// Prepare an AI-aware checked program only for the explicit in-memory replay
/// route. This conveys no authority; console and real file ports reject it even
/// if passed directly by a trusted embedding.
pub fn check_program_for_ai_simulation(
    program: ResolvedProgram,
) -> Result<CheckedProgram, Diagnostic> {
    Ok(simulation_program(analyze_program(program)?))
}

fn simulation_program(analysis: CheckedAnalysis) -> CheckedProgram {
    CheckedProgram {
        models: analysis.models,
        statements: analysis.statements,
        slot_types: analysis.slot_types,
        functions: analysis.functions,
        table_schemas: analysis.table_schemas,
        first_table_span: analysis.first_table_span,
        first_inspection_span: analysis.first_inspection_span,
        first_ai_span: analysis.first_ai_span,
        #[cfg(feature = "experimental-files")]
        file_data_execution: false,
    }
}

/// Explicit experimental file execution preparation. This accepts the same
/// checked operations as simulation; it provides no grants and performs no
/// I/O. Both port preflight and execution must still validate every effect.
/// The ordinary console-only entry point continues to reject tables and documents.
#[cfg(feature = "experimental-files")]
pub fn check_program_for_file_execution(
    program: ResolvedProgram,
) -> Result<CheckedProgram, Diagnostic> {
    let mut checked = check_program_for_simulation(program)?;
    checked.file_data_execution = true;
    Ok(checked)
}

/// Explicit experimental AI/file checker. Only a separate authorized live
/// host can execute this checked program; analysis conveys no authority.
#[cfg(feature = "experimental-files")]
pub fn check_program_for_ai_execution(
    program: ResolvedProgram,
) -> Result<CheckedProgram, Diagnostic> {
    let mut checked = simulation_program(analyze_program(program)?);
    checked.file_data_execution = true;
    Ok(checked)
}

/// Type-check all statements and functions, including table operations.
/// This preview cannot be passed to effects, simulation, or execution.
pub fn analyze_program(program: ResolvedProgram) -> Result<CheckedAnalysis, Diagnostic> {
    let signatures = infer_signatures(&program)?;
    let mut functions = Vec::with_capacity(program.functions.len());

    for function in program.functions {
        let signature = signatures.get(function.id.index()).ok_or_else(|| {
            internal_error("missing function signature", Some(function.name_span))
        })?;
        let mut schemas = Vec::new();
        let mut checker = TypeChecker {
            models: &program.models,
            table_schemas: &mut schemas,
            first_ai_span: None,
            slot_types: signature.parameters.clone(),
            signatures: &signatures,
            return_type: Some(signature.result),
        };
        let statements = checker.block(function.body)?;
        if checker.slot_types.len() != function.slot_count {
            return Err(internal_error(
                "inconsistent function slot count",
                Some(function.span),
            ));
        }
        let logical_slot_count = checker.slot_types.iter().try_fold(0usize, |count, ty| {
            let weight = match ty {
                Type::Model(id) => program
                    .models
                    .get(*id)
                    .ok_or_else(|| internal_error("invalid model schema", Some(function.span)))?
                    .fields()
                    .len(),
                _ => 1,
            };
            count
                .checked_add(weight)
                .ok_or_else(|| internal_error("invalid logical slot count", Some(function.span)))
        })?;
        functions.push(CheckedFunction {
            id: function.id,
            name: function.name,
            span: function.span,
            parameter_types: signature.parameters.clone(),
            return_type: signature.result,
            statements,
            slot_types: checker.slot_types,
            logical_slot_count,
        });
    }

    let mut schemas = program.table_schemas;
    let mut checker = TypeChecker {
        models: &program.models,
        table_schemas: &mut schemas,
        first_ai_span: None,
        slot_types: Vec::new(),
        signatures: &signatures,
        return_type: None,
    };

    let statements = checker.block(program.statements)?;

    if checker.slot_types.len() != program.slot_count {
        return Err(internal_error("inconsistent slot count", None));
    }

    let first_ai_span = checker.first_ai_span;
    let slot_types = checker.slot_types;
    Ok(CheckedAnalysis {
        models: program.models,
        statements,
        slot_types,
        functions,
        table_schemas: schemas,
        first_ai_span,
        first_table_span: program.first_table_span,
        first_inspection_span: program.first_inspection_span,
    })
}

impl TypeChecker<'_> {
    fn statement(&mut self, statement: ResolvedStmt) -> Result<CheckedStmt, Diagnostic> {
        let kind = match statement.kind {
            ResolvedStmtKind::Ask {
                annotation,
                slot,
                action,
                name_span,
                prompt,
            } => {
                let prompt = prompt
                    .map(|value| self.expression(*value).map(Box::new))
                    .transpose()?;
                if let Some(value) = &prompt
                    && value.ty != Type::Text
                {
                    return Err(type_error("ask prompt must be Text", value.span));
                }
                let input_type = match action {
                    AssignmentKind::Create => {
                        let ty = annotation.unwrap_or(ScalarType::Text);
                        if slot.index() != self.slot_types.len() {
                            return Err(internal_error(
                                "invalid input slot creation",
                                Some(name_span),
                            ));
                        }
                        self.slot_types.push(Type::from_scalar(ty));
                        ty
                    }
                    AssignmentKind::Update => {
                        let existing =
                            self.slot_type(slot, name_span)?
                                .as_scalar()
                                .ok_or_else(|| {
                                    type_error("ask requires a scalar variable", name_span)
                                })?;
                        if annotation.is_some_and(|ty| ty != existing) {
                            return Err(type_error(
                                "input annotation cannot change the variable type",
                                name_span,
                            ));
                        }
                        existing
                    }
                };
                CheckedStmtKind::Ask {
                    slot,
                    action,
                    name_span,
                    input_type,
                    prompt,
                }
            }
            ResolvedStmtKind::Return(value) => {
                let expected = self.return_type.ok_or_else(|| {
                    internal_error("return outside function", Some(statement.span))
                })?;
                let value = value
                    .map(|value| {
                        self.expression_with_list_context(*value, expected.list_element())
                            .map(Box::new)
                    })
                    .transpose()?;
                let actual = value.as_ref().map_or(Type::Unit, |value| value.ty);
                if actual != expected || (value.is_some() && actual == Type::Unit) {
                    return Err(type_error(
                        format!(
                            "function returns {}, expected {}",
                            actual.as_str(),
                            expected.as_str()
                        ),
                        statement.span,
                    ));
                }
                CheckedStmtKind::Return(value)
            }
            ResolvedStmtKind::NominalWrapperBinding(binding) => {
                self.check_nominal_wrapper(*binding)?
            }
            ResolvedStmtKind::WrapperBinding(binding) => {
                let payload = binding
                    .payload
                    .map(|payload| {
                        let value = self.expression(payload.value)?;
                        if value.ty != payload.ty || payload.ty.as_scalar().is_none() {
                            return Err(type_error(
                                "optional/result payload has incompatible type",
                                value.span,
                            ));
                        }
                        Ok((payload.slot, value))
                    })
                    .transpose()?;
                if binding.flag.index() != self.slot_types.len() {
                    return Err(internal_error(
                        "invalid wrapper flag slot",
                        Some(statement.span),
                    ));
                }
                self.slot_types.push(Type::Bool);
                if let Some((slot, value)) = &payload {
                    if slot.index() != self.slot_types.len() {
                        return Err(internal_error(
                            "invalid wrapper payload slot",
                            Some(statement.span),
                        ));
                    }
                    self.slot_types.push(value.ty);
                }
                CheckedStmtKind::WrapperBinding(Box::new(CheckedWrapperBinding {
                    flag: binding.flag,
                    active: binding.active,
                    payload,
                }))
            }
            ResolvedStmtKind::ModelBinding(binding) => self.check_model_binding(*binding)?,
            ResolvedStmtKind::ModelValueBinding(binding) => {
                self.check_model_value_binding(*binding)?
            }
            ResolvedStmtKind::ModelListBinding(binding) => {
                self.check_model_list_binding(*binding)?
            }
            ResolvedStmtKind::Assignment {
                annotation,
                slot,
                action,
                name_span,
                value,
            } => {
                let existing_type = match action {
                    AssignmentKind::Create => None,
                    AssignmentKind::Update => Some(self.slot_type(slot, name_span)?),
                };
                let context = existing_type
                    .and_then(Type::list_element)
                    .or(annotation.map(TypeAnnotation::element));
                let value = self.check_binding_value(value, context)?;

                if let Some(expected) = annotation
                    && !value.ty.accepts_binding_annotation(expected)
                {
                    return Err(type_error(
                        format!(
                            "type annotation {} does not match {}",
                            Type::from_annotation(expected).as_str(),
                            value.ty.as_str()
                        ),
                        value.span,
                    ));
                }

                if value.ty == Type::Unit {
                    return Err(type_error("cannot assign a Unit value", value.span));
                }
                if matches!(
                    value.ty,
                    Type::OptionalModel(_)
                        | Type::OptionalModelList(_)
                        | Type::ResultModel(_)
                        | Type::ResultModelList(_)
                ) || (action == AssignmentKind::Create
                    && matches!(value.ty, Type::Model(_) | Type::ModelList(_)))
                {
                    return Err(Diagnostic::error(
                        DiagnosticCode::UnsupportedFeature,
                        "whole model or model-list copy requires a typed binding; reassignment requires an existing exact-typed variable",
                        Some(value.span),
                    ));
                }

                match action {
                    AssignmentKind::Create => {
                        if slot.index() != self.slot_types.len() {
                            return Err(internal_error("invalid slot creation", Some(name_span)));
                        }

                        self.slot_types.push(value.ty);
                    }

                    AssignmentKind::Update => {
                        let expected = self.slot_type(slot, name_span)?;

                        if expected != value.ty {
                            if expected.table_schema().is_some()
                                && value.ty.table_schema().is_some()
                            {
                                return Err(type_error(
                                    "cannot change table schema (column names, order or types)",
                                    value.span,
                                ));
                            }
                            return Err(type_error(
                                format!(
                                    "cannot assign {} to variable of type {}",
                                    value.ty.as_str(),
                                    expected.as_str()
                                ),
                                value.span,
                            ));
                        }
                    }
                }

                CheckedStmtKind::Assignment {
                    slot,
                    action,
                    name_span,
                    value,
                }
            }

            ResolvedStmtKind::IndexAssignment {
                slot,
                name_span,
                index,
                value,
            } => {
                let target_type = self.slot_type(slot, name_span)?;
                let element = indexed_element_type(target_type, name_span)?;
                let index = self.check_index(*index)?;
                let value = self.expression(value)?;

                if value.ty != element {
                    return Err(type_error(
                        format!(
                            "cannot assign {} to list element of type {}",
                            value.ty.as_str(),
                            element.as_str()
                        ),
                        value.span,
                    ));
                }

                CheckedStmtKind::IndexAssignment {
                    slot,
                    name_span,
                    index: Box::new(index),
                    value,
                }
            }

            ResolvedStmtKind::ListAction {
                slot,
                name_span,
                action,
                action_span,
                argument,
            } => {
                let target_type = self.slot_type(slot, name_span)?;
                let element = target_type
                    .element_type()
                    .ok_or_else(|| type_error("list action requires a list variable", name_span))?;
                let argument = self.expression(argument)?;
                match action {
                    crate::syntax::ListActionKind::Add if argument.ty != element => {
                        return Err(type_error(
                            format!(
                                "cannot add {} to list of {}",
                                argument.ty.as_str(),
                                element.as_str()
                            ),
                            argument.span,
                        ));
                    }
                    crate::syntax::ListActionKind::Remove if argument.ty != Type::Int => {
                        return Err(type_error(
                            "list remove expects an Int index",
                            argument.span,
                        ));
                    }
                    _ => {}
                }
                CheckedStmtKind::ListAction {
                    slot,
                    name_span,
                    action,
                    action_span,
                    argument,
                }
            }

            ResolvedStmtKind::Call(expression) => {
                let expression = self.expression(expression)?;

                if !matches!(
                    &expression.kind,
                    CheckedExprKind::Call { .. }
                        | CheckedExprKind::FunctionCall { .. }
                        | CheckedExprKind::ShowDocument { .. }
                ) {
                    return Err(internal_error(
                        "expected call expression",
                        Some(expression.span),
                    ));
                }

                CheckedStmtKind::Call(expression)
            }

            ResolvedStmtKind::For {
                slot,
                name_span,
                iterable,
                body,
            } => {
                let iterable = self.expression(iterable)?;
                let element_type = match iterable.ty {
                    Type::ModelList(model)
                        if matches!(
                            &iterable.kind,
                            CheckedExprKind::Variable(_)
                                | CheckedExprKind::ModelField(_)
                                | CheckedExprKind::WrapperAccess(_)
                        ) =>
                    {
                        Type::Model(model)
                    }
                    ty => ty.list_element().map(Type::from_scalar).ok_or_else(|| {
                        type_error(
                            format!("for expects a list, got {}", iterable.ty.as_str()),
                            iterable.span,
                        )
                    })?,
                };
                if slot.index() != self.slot_types.len() {
                    return Err(internal_error(
                        "invalid iteration slot creation",
                        Some(name_span),
                    ));
                }
                self.slot_types.push(element_type);
                let body = self.block(body)?;
                CheckedStmtKind::For {
                    slot,
                    name_span,
                    iterable,
                    body,
                }
            }

            ResolvedStmtKind::If {
                branches,
                else_body,
            } => {
                let mut checked_branches = Vec::with_capacity(branches.len());

                for (condition, body) in branches {
                    let condition = self.expression(condition)?;

                    if condition.ty != Type::Bool {
                        return Err(type_error(
                            format!("condition must be Bool, got {}", condition.ty.as_str()),
                            condition.span,
                        ));
                    }

                    let body = self.block(body)?;
                    checked_branches.push((condition, body));
                }

                CheckedStmtKind::If {
                    branches: checked_branches,
                    else_body: else_body.map(|body| self.block(body)).transpose()?,
                }
            }
        };

        Ok(CheckedStmt {
            kind,
            span: statement.span,
        })
    }

    #[inline(never)]
    fn check_nominal_wrapper(
        &mut self,
        binding: crate::resolve::ResolvedNominalWrapperBinding,
    ) -> Result<CheckedStmtKind, Diagnostic> {
        use crate::syntax::NominalWrapperInit;
        use crate::types::NominalWrapper;
        let ty = binding.kind.ty();
        let success = binding.kind.success().ty();
        let optional = matches!(binding.kind, NominalWrapper::Optional(_));
        let mismatch = |span| type_error("nominal wrapper initializer has incompatible type", span);
        let init = match binding.init {
            NominalWrapperInit::None if optional => NominalWrapperInit::None,
            NominalWrapperInit::PresentOrReturned(value) if optional => {
                let value = self.expression(value)?;
                if value.ty == success {
                    NominalWrapperInit::PresentOrReturned(value)
                } else if value.ty == ty
                    && matches!(&value.kind, CheckedExprKind::FunctionCall { .. })
                {
                    NominalWrapperInit::Returned(value)
                } else {
                    return Err(mismatch(value.span));
                }
            }
            NominalWrapperInit::Success(value) if !optional => {
                let value = self.expression(value)?;
                if value.ty != success {
                    return Err(mismatch(value.span));
                }
                NominalWrapperInit::Success(value)
            }
            NominalWrapperInit::Failure(value) if !optional => {
                let value = self.expression(value)?;
                if value.ty != Type::Text {
                    return Err(mismatch(value.span));
                }
                NominalWrapperInit::Failure(value)
            }
            NominalWrapperInit::Returned(value) => {
                let value = self.expression(value)?;
                if value.ty != ty || !matches!(&value.kind, CheckedExprKind::FunctionCall { .. }) {
                    return Err(mismatch(value.span));
                }
                NominalWrapperInit::Returned(value)
            }
            _ => return Err(internal_error("invalid nominal wrapper initializer", None)),
        };
        if binding.slot.index() != self.slot_types.len() {
            return Err(internal_error("invalid nominal wrapper slot", None));
        }
        self.slot_types.push(ty);
        Ok(CheckedStmtKind::NominalWrapperBinding(Box::new(
            CheckedNominalWrapperBinding {
                kind: binding.kind,
                slot: binding.slot,
                init,
            },
        )))
    }

    #[inline(never)]
    fn check_model_value_binding(
        &mut self,
        binding: crate::resolve::ResolvedModelValueBinding,
    ) -> Result<CheckedStmtKind, Diagnostic> {
        if self.models.get(binding.model).is_none() || binding.slot.index() != self.slot_types.len()
        {
            return Err(internal_error("invalid model value schema or slot", None));
        }
        let value = self.expression(binding.value)?;
        let ty = if binding.list {
            Type::ModelList(binding.model)
        } else {
            Type::Model(binding.model)
        };
        let supported = matches!(
            &value.kind,
            CheckedExprKind::FunctionCall { .. }
                | CheckedExprKind::WrapperAccess(_)
                | CheckedExprKind::Variable(_)
                | CheckedExprKind::ModelField(_)
                | CheckedExprKind::Index { .. }
        );
        if !supported || value.ty != ty {
            return Err(type_error(
                "model binding requires a function or an existing value of the exact model type",
                value.span,
            ));
        }
        self.slot_types.push(ty);
        Ok(CheckedStmtKind::ModelValueBinding(Box::new(
            CheckedModelValueBinding {
                ty,
                slot: binding.slot,
                value,
            },
        )))
    }

    #[inline(never)]
    fn check_model_list_binding(
        &mut self,
        binding: crate::resolve::ResolvedModelListBinding,
    ) -> Result<CheckedStmtKind, Diagnostic> {
        if self.models.get(binding.model).is_none() || binding.slot.index() != self.slot_types.len()
        {
            return Err(internal_error("invalid model list schema or slot", None));
        }
        let mut items = Vec::with_capacity(binding.items.len());
        for item in binding.items {
            let item = self.expression(item)?;
            if item.ty != Type::Model(binding.model) {
                return Err(type_error(
                    "model list element has a different nominal type",
                    item.span,
                ));
            }
            items.push(item);
        }
        self.slot_types.push(Type::ModelList(binding.model));
        Ok(CheckedStmtKind::ModelListBinding(Box::new(
            CheckedModelListBinding {
                model: binding.model,
                slot: binding.slot,
                items,
            },
        )))
    }

    fn check_model_fields(
        &self,
        model: crate::model_schema::ModelId,
        fields: Vec<crate::resolve::ResolvedModelField>,
    ) -> Result<Vec<CheckedModelField>, Diagnostic> {
        let schema = self
            .models
            .get(model)
            .ok_or_else(|| internal_error("invalid model schema", None))?;
        if fields.len() != schema.fields().len() {
            return Err(internal_error("incomplete model construction", None));
        }
        let mut seen = vec![false; schema.fields().len()];
        let mut checked = Vec::with_capacity(fields.len());
        for field in fields {
            let declared = schema
                .fields()
                .get(field.position)
                .ok_or_else(|| internal_error("invalid model field", Some(field.name_span)))?;
            if seen[field.position] || declared.ty() != field.ty {
                return Err(internal_error(
                    "invalid model field layout",
                    Some(field.name_span),
                ));
            }
            seen[field.position] = true;
            let value = self.expression_with_list_context(field.value, field.ty.list_element())?;
            if value.ty != field.ty {
                return Err(type_error(
                    format!(
                        "model field requires {}, got {}",
                        field.ty.as_str(),
                        value.ty.as_str()
                    ),
                    value.span,
                ));
            }
            checked.push(CheckedModelField {
                position: field.position,
                name_span: field.name_span,
                value,
            });
        }
        Ok(checked)
    }

    #[inline(never)]
    fn check_model_binding(
        &mut self,
        binding: crate::resolve::ResolvedModelBinding,
    ) -> Result<CheckedStmtKind, Diagnostic> {
        let fields = self.check_model_fields(binding.model, binding.fields)?;
        if binding.slot.index() != self.slot_types.len() {
            return Err(internal_error("invalid model slot", None));
        }
        self.slot_types.push(Type::Model(binding.model));
        Ok(CheckedStmtKind::ModelBinding(Box::new(
            CheckedModelBinding {
                model: binding.model,
                slot: binding.slot,
                fields,
            },
        )))
    }

    fn block(&mut self, statements: Vec<ResolvedStmt>) -> Result<Vec<CheckedStmt>, Diagnostic> {
        // All branches are type-checked in source order. Slot IDs are unique
        // across scopes, so the static slot table retains types of local slots.
        statements
            .into_iter()
            .map(|statement| self.statement(statement))
            .collect()
    }

    fn slot_type(&self, slot: SlotId, span: Span) -> Result<Type, Diagnostic> {
        self.slot_types
            .get(slot.index())
            .copied()
            .ok_or_else(|| internal_error("invalid variable slot", Some(span)))
    }

    fn check_index(&self, expression: ResolvedExpr) -> Result<CheckedExpr, Diagnostic> {
        let index = self.expression(expression)?;
        if index.ty != Type::Int {
            return Err(type_error(
                format!("list index must be Int, got {}", index.ty.as_str()),
                index.span,
            ));
        }
        Ok(index)
    }

    fn expression(&self, expression: ResolvedExpr) -> Result<CheckedExpr, Diagnostic> {
        self.expression_with_list_context(expression, None)
    }

    #[inline(never)]
    fn check_binding_value(
        &mut self,
        value: ResolvedExpr,
        context: Option<ScalarType>,
    ) -> Result<CheckedExpr, Diagnostic> {
        let ResolvedExpr { kind, span } = value;
        match kind {
            ResolvedExprKind::Classify(plan) => self.check_classify(*plan, span),
            kind => self.expression_with_list_context(ResolvedExpr { kind, span }, context),
        }
    }

    #[inline(never)]
    fn check_classify(
        &mut self,
        plan: ResolvedClassify,
        span: Span,
    ) -> Result<CheckedExpr, Diagnostic> {
        let input_id = self
            .slot_type(plan.table, plan.table_span)?
            .table_schema()
            .ok_or_else(|| type_error("ai.classify requires a table", plan.table_span))?;
        let input = self
            .table_schemas
            .get(input_id.index())
            .ok_or_else(|| internal_error("invalid AI input schema", Some(plan.table_span)))?;
        let (column, schema) =
            crate::ai::classified_schema(input, &plan.options, plan.column_span, plan.output_span)?;
        let index = if let Some(index) = self.table_schemas.iter().position(|item| item == &schema)
        {
            index
        } else {
            if self.table_schemas.len() >= MAX_SCHEMAS {
                return Err(type_error("distinct table schema limit exceeded", span));
            }
            let index = self.table_schemas.len();
            self.table_schemas.push(schema);
            index
        };
        let output_schema = SchemaId::from_index(index)
            .ok_or_else(|| internal_error("invalid AI result schema index", Some(span)))?;
        if self.first_ai_span.is_none() {
            self.first_ai_span = Some(span);
        }
        Ok(CheckedExpr {
            kind: CheckedExprKind::Classify(Box::new(crate::ai::CheckedClassify {
                table: plan.table,
                column,
                output_schema,
                options: plan.options,
            })),
            ty: Type::Table(output_schema),
            span,
        })
    }

    // Isolate the extra locals of table analysis from the recursive scalar
    // checker; in particular, a 128-term left-associative chain should not
    // pay for these locals on every frame.
    #[inline(never)]
    fn check_table_read(
        &self,
        schema: SchemaId,
        separator: Option<Separator>,
        sheet: Option<Box<str>>,
        path: ResolvedExpr,
        span: Span,
    ) -> Result<(CheckedExprKind, Type), Diagnostic> {
        if self.table_schemas.get(schema.index()).is_none() {
            return Err(internal_error("invalid table schema reference", Some(span)));
        }
        let path = self.expression(path)?;
        if path.ty != Type::Text {
            return Err(type_error("table read path must be Text", path.span));
        }
        Ok((
            if let Some(sheet) = sheet {
                CheckedExprKind::TableReadXlsx {
                    schema,
                    sheet,
                    path: Box::new(path),
                }
            } else {
                CheckedExprKind::TableRead {
                    schema,
                    separator,
                    path: Box::new(path),
                }
            },
            Type::Table(schema),
        ))
    }

    #[inline(never)]
    fn check_inspection(
        &self,
        path: ResolvedExpr,
        spec: crate::table::InspectionSpec,
    ) -> Result<(CheckedExprKind, Type), Diagnostic> {
        let path = self.expression(path)?;
        if path.ty != Type::Text {
            return Err(type_error("inspect path must be Text", path.span));
        }
        if let CheckedExprKind::Text(raw) = &path.kind
            && !spec.target().accepts(raw)
        {
            return Err(type_error(
                "invalid inspection extension or option",
                path.span,
            ));
        }
        Ok((
            CheckedExprKind::Inspect {
                path: Box::new(path),
                spec: Box::new(spec),
            },
            Type::Document,
        ))
    }

    #[inline(never)]
    fn check_table_filter(
        &self,
        filter: ResolvedTableFilter,
    ) -> Result<(CheckedExprKind, Type), Diagnostic> {
        let ty = self.slot_type(filter.table, filter.table_span)?;
        let id = ty
            .table_schema()
            .ok_or_else(|| type_error("filter requires a table", filter.table_span))?;
        let schema = self.table_schemas.get(id.index()).ok_or_else(|| {
            internal_error("invalid filter schema reference", Some(filter.table_span))
        })?;
        let predicate = check_resolved_table_equality(schema, filter.predicate, self)?;
        Ok((
            CheckedExprKind::Filter {
                table: filter.table,
                predicate: Box::new(predicate),
            },
            ty,
        ))
    }

    #[inline(never)]
    fn check_function_call(
        &self,
        callee: FunctionId,
        args: Vec<ResolvedExpr>,
        span: Span,
    ) -> Result<(CheckedExprKind, Type), Diagnostic> {
        let signature = self
            .signatures
            .get(callee.index())
            .ok_or_else(|| internal_error("missing checked function signature", Some(span)))?;
        if args.len() != signature.parameters.len() {
            return Err(Diagnostic::error(
                DiagnosticCode::InvalidSignature,
                format!(
                    "function expects {} arguments, got {}",
                    signature.parameters.len(),
                    args.len()
                ),
                Some(span),
            ));
        }
        let args = args
            .into_iter()
            .zip(&signature.parameters)
            .map(|(argument, expected)| {
                let argument =
                    self.expression_with_list_context(argument, expected.list_element())?;
                if argument.ty != *expected {
                    return Err(type_error(
                        format!(
                            "function expects {}, got {}",
                            expected.as_str(),
                            argument.ty.as_str()
                        ),
                        argument.span,
                    ));
                }
                Ok(argument)
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok((
            CheckedExprKind::FunctionCall { callee, args },
            signature.result,
        ))
    }

    #[inline(never)]
    fn check_builtin_call(
        &self,
        callee: Builtin,
        args: Vec<ResolvedExpr>,
        span: Span,
    ) -> Result<(CheckedExprKind, Type), Diagnostic> {
        let spec = callee.spec();
        let args = args
            .into_iter()
            .enumerate()
            .map(|(index, argument)| {
                let context = spec
                    .parameters
                    .get(index)
                    .and_then(|parameter| parameter.types.list_context());
                self.expression_with_list_context(argument, context)
            })
            .collect::<Result<Vec<_>, _>>()?;

        if args.len() != spec.parameters.len() {
            return Err(Diagnostic::error(
                DiagnosticCode::InvalidSignature,
                spec.arity_error(),
                Some(span),
            ));
        }

        for (argument, parameter) in args.iter().zip(spec.parameters) {
            if !parameter.types.accepts(argument.ty) {
                return Err(Diagnostic::error(
                    DiagnosticCode::InvalidSignature,
                    parameter.diagnostic,
                    Some(argument.span),
                ));
            }
        }

        Ok((CheckedExprKind::Call { callee, args }, spec.result))
    }

    // Pratt parsing can create a long left-associative spine without
    // recursive parser calls. Store the pending operators on the heap
    // rather than reserving a large checker frame for each AST node.
    #[inline(never)]
    fn check_operator_chain(
        &self,
        mut expression: ResolvedExpr,
    ) -> Result<CheckedExpr, Diagnostic> {
        enum Pending {
            Binary {
                op: BinaryOp,
                right: Box<ResolvedExpr>,
                span: Span,
            },
            Index {
                index: Box<ResolvedExpr>,
                span: Span,
            },
        }

        let mut pending = Vec::new();
        let mut checked = loop {
            let ResolvedExpr { kind, span } = expression;
            match kind {
                ResolvedExprKind::Binary { op, left, right } => {
                    // A literal empty list on the left of equality needs
                    // the right operand's type first, exactly as before.
                    if matches!(op, BinaryOp::Equal | BinaryOp::NotEqual)
                        && matches!(&left.kind, ResolvedExprKind::List(items) if items.is_empty())
                    {
                        let right = self.expression(*right)?;
                        let left =
                            self.expression_with_list_context(*left, right.ty.list_element())?;
                        break Self::checked_binary(op, left, right, span)?;
                    }
                    pending.push(Pending::Binary { op, right, span });
                    expression = *left;
                }
                ResolvedExprKind::Index { target, index } => {
                    pending.push(Pending::Index { index, span });
                    expression = *target;
                }
                kind => break self.expression(ResolvedExpr { kind, span })?,
            }
        };

        // Finish the innermost operation first, visiting its right
        // operand before the enclosing operation. Do not reassociate.
        while let Some(operation) = pending.pop() {
            checked = match operation {
                Pending::Binary { op, right, span } => {
                    let context = if matches!(op, BinaryOp::Equal | BinaryOp::NotEqual) {
                        checked.ty.list_element()
                    } else {
                        None
                    };
                    let right = self.expression_with_list_context(*right, context)?;
                    Self::checked_binary(op, checked, right, span)?
                }
                Pending::Index { index, span } => {
                    // Validate the target before checking the index,
                    // preserving the existing diagnostic order.
                    let ty = indexed_element_type(checked.ty, checked.span)?;
                    let index = self.check_index(*index)?;
                    CheckedExpr {
                        kind: CheckedExprKind::Index {
                            target: Box::new(checked),
                            index: Box::new(index),
                        },
                        ty,
                        span,
                    }
                }
            };
        }
        Ok(checked)
    }

    fn checked_binary(
        op: BinaryOp,
        left: CheckedExpr,
        right: CheckedExpr,
        span: Span,
    ) -> Result<CheckedExpr, Diagnostic> {
        let ty = left.ty.binary_result(op, right.ty).ok_or_else(|| {
            type_error(
                format!(
                    "operator {op:?} does not accept {} and {}",
                    left.ty.as_str(),
                    right.ty.as_str()
                ),
                span,
            )
        })?;
        Ok(CheckedExpr {
            kind: CheckedExprKind::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
            },
            ty,
            span,
        })
    }

    fn expression_with_list_context(
        &self,
        expression: ResolvedExpr,
        list_context: Option<ScalarType>,
    ) -> Result<CheckedExpr, Diagnostic> {
        let ResolvedExpr { kind, span } = expression;

        let (kind, ty) = match kind {
            ResolvedExprKind::Inspect { path, spec } => self.check_inspection(*path, *spec)?,
            ResolvedExprKind::ShowDocument {
                slot,
                name_span,
                view,
            } => {
                if self.slot_type(slot, *name_span)? != Type::Document {
                    return Err(type_error(
                        "show columns/sheets requires an inspected document",
                        *name_span,
                    ));
                }
                (CheckedExprKind::ShowDocument { slot, view }, Type::Unit)
            }
            ResolvedExprKind::TableRead {
                schema,
                separator,
                path,
            } => self.check_table_read(schema, separator, None, *path, span)?,
            ResolvedExprKind::TableReadXlsx {
                schema,
                sheet,
                path,
            } => self.check_table_read(schema, None, Some(sheet), *path, span)?,
            ResolvedExprKind::Filter(filter) => self.check_table_filter(*filter)?,
            ResolvedExprKind::Classify(_) => {
                return Err(Diagnostic::error(
                    DiagnosticCode::UnsupportedFeature,
                    "ai.classify must be the right-hand side of a binding",
                    Some(span),
                ));
            }
            ResolvedExprKind::Integer(digits) => {
                let value = digits
                    .parse::<i64>()
                    .map_err(|_| type_error("integer literal out of range", span))?;

                (CheckedExprKind::Integer(value), Type::Int)
            }

            ResolvedExprKind::Float(digits) => {
                let value = digits
                    .parse::<f64>()
                    .ok()
                    .and_then(FiniteFloat::new)
                    .ok_or_else(|| type_error("float literal must be finite and in range", span))?;
                (CheckedExprKind::Float(value), Type::Float)
            }

            ResolvedExprKind::Text(value) => (CheckedExprKind::Text(value), Type::Text),

            ResolvedExprKind::Interpolated(parts) => {
                let mut checked = Vec::with_capacity(parts.len());
                for part in parts {
                    checked.push(match part {
                        TextPart::Literal(value) => TextPart::Literal(value),
                        TextPart::Value(expression) => {
                            let expression = self.expression(expression)?;
                            if expression.ty.as_scalar().is_none() {
                                return Err(type_error(
                                    "interpolation requires Int, Float, Text or Bool",
                                    expression.span,
                                ));
                            }
                            TextPart::Value(expression)
                        }
                    });
                }
                (CheckedExprKind::Interpolated(checked), Type::Text)
            }

            ResolvedExprKind::Bool(value) => (CheckedExprKind::Bool(value), Type::Bool),

            ResolvedExprKind::List(items) => {
                let mut checked_items = Vec::with_capacity(items.len());
                let mut element_type = list_context;

                for item in items {
                    let item = self.expression(item)?;
                    let element = item.ty.as_scalar().ok_or_else(|| {
                        type_error("list elements must be Int, Float, Text or Bool", item.span)
                    })?;
                    if let Some(expected) = element_type
                        && element != expected
                    {
                        return Err(type_error(
                            format!(
                                "list requires {} elements, got {}",
                                Type::from_scalar(expected).as_str(),
                                item.ty.as_str()
                            ),
                            item.span,
                        ));
                    }
                    element_type = Some(element);
                    checked_items.push(item);
                }

                let element_type = element_type
                    .ok_or_else(|| type_error("empty list requires a known element type", span))?;

                (
                    CheckedExprKind::List(checked_items),
                    Type::List(element_type),
                )
            }

            kind @ (ResolvedExprKind::Index { .. } | ResolvedExprKind::Binary { .. }) => {
                return self.check_operator_chain(ResolvedExpr { kind, span });
            }

            ResolvedExprKind::ModelField(projection) => {
                let target = self.expression(*projection.target)?;
                if target.ty != Type::Model(projection.model) {
                    return Err(type_error(
                        "field access requires a model value",
                        target.span,
                    ));
                }
                let declared = self
                    .models
                    .get(projection.model)
                    .and_then(|schema| schema.fields().get(projection.position))
                    .ok_or_else(|| internal_error("invalid model projection field", Some(span)))?;
                if declared.ty() != projection.ty {
                    return Err(internal_error("invalid model projection type", Some(span)));
                }
                let ty = projection.ty;
                (
                    CheckedExprKind::ModelField(Box::new(CheckedModelProjection {
                        target: Box::new(target),
                        model: projection.model,
                        position: projection.position,
                        ty,
                    })),
                    ty,
                )
            }
            ResolvedExprKind::ModelConstruction(construction) => {
                let model = construction.model;
                let fields = self.check_model_fields(model, construction.fields)?;
                (
                    CheckedExprKind::ModelConstruction(Box::new(CheckedModelConstruction {
                        model,
                        fields,
                    })),
                    Type::Model(model),
                )
            }
            ResolvedExprKind::WrapperAccess(access) => {
                let crate::resolve::WrapperAccess {
                    target,
                    kind,
                    inspection,
                    ty: access_ty,
                } = *access;
                let access = crate::resolve::WrapperAccess {
                    target: Box::new(ResolvedExpr {
                        kind: ResolvedExprKind::Bool(false),
                        span,
                    }),
                    kind,
                    inspection,
                    ty: access_ty,
                };
                let target = self.expression(*target)?;
                if target.ty != access.kind.ty() {
                    return Err(type_error(
                        "inspection requires an optional/result value",
                        target.span,
                    ));
                }
                let expected = match access.inspection {
                    crate::resolve::WrapperInspection::Active => Type::Bool,
                    crate::resolve::WrapperInspection::Success => access.kind.success().ty(),
                    crate::resolve::WrapperInspection::Failure
                        if matches!(access.kind, crate::types::NominalWrapper::Result(_)) =>
                    {
                        Type::Text
                    }
                    _ => return Err(internal_error("invalid nominal wrapper branch", Some(span))),
                };
                if access.ty != expected {
                    return Err(internal_error(
                        "invalid nominal wrapper payload type",
                        Some(span),
                    ));
                }
                (
                    CheckedExprKind::WrapperAccess(Box::new(CheckedWrapperAccess {
                        target: Box::new(target),
                        kind: access.kind,
                        inspection: access.inspection,
                        ty: expected,
                    })),
                    expected,
                )
            }
            ResolvedExprKind::OptionalValue { kind, value } => {
                let value = value
                    .map(|value| self.expression(*value).map(Box::new))
                    .transpose()?;
                if let Some(value) = &value
                    && value.ty != kind.success().ty()
                {
                    return Err(type_error(
                        "optional field initializer has incompatible type",
                        value.span,
                    ));
                }
                (CheckedExprKind::OptionalValue { kind, value }, kind.ty())
            }
            ResolvedExprKind::ModelListLiteral { model, items } => {
                let mut checked = Vec::with_capacity(items.len());
                for item in items {
                    let item = self.expression(item)?;
                    if item.ty != Type::Model(model) {
                        return Err(type_error(
                            "model list element has a different nominal type",
                            item.span,
                        ));
                    }
                    checked.push(item);
                }
                (
                    CheckedExprKind::ModelListLiteral {
                        model,
                        items: checked,
                    },
                    Type::ModelList(model),
                )
            }
            ResolvedExprKind::GuardedSlot(guard) => {
                if guard.ty.as_scalar().is_none() || self.slot_type(guard.flag, span)? != Type::Bool
                {
                    return Err(internal_error("invalid wrapper inspection", Some(span)));
                }
                if let Some(slot) = guard.payload
                    && self.slot_type(slot, span)? != guard.ty
                {
                    return Err(internal_error("invalid wrapper payload", Some(span)));
                }
                let ty = guard.ty;
                (CheckedExprKind::GuardedSlot(guard), ty)
            }
            ResolvedExprKind::Variable(slot) => {
                let ty = self.slot_type(slot, span)?;

                (CheckedExprKind::Variable(slot), ty)
            }

            ResolvedExprKind::Unary { op, operand } => {
                if op == UnaryOp::Negate
                    && let ResolvedExprKind::Integer(digits) = &operand.kind
                    && digits.parse::<u64>().ok() == Some(i64::MAX as u64 + 1)
                {
                    return Ok(CheckedExpr {
                        kind: CheckedExprKind::Integer(i64::MIN),
                        ty: Type::Int,
                        span,
                    });
                }

                let operand = self.expression(*operand)?;

                let ty = operand.ty.unary_result(op).ok_or_else(|| {
                    type_error(
                        format!("operator {op:?} does not accept {}", operand.ty.as_str()),
                        span,
                    )
                })?;

                (
                    CheckedExprKind::Unary {
                        op,
                        operand: Box::new(operand),
                    },
                    ty,
                )
            }

            ResolvedExprKind::FunctionCall { callee, args } => {
                self.check_function_call(callee, args, span)?
            }
            ResolvedExprKind::Call { callee, args } => {
                self.check_builtin_call(callee, args, span)?
            }
        };

        Ok(CheckedExpr { kind, ty, span })
    }
}

pub(crate) fn check_inspection_options(
    separator: Option<&LoweredExpr>,
    sheet: Option<&LoweredExpr>,
    span: Span,
) -> Result<crate::table::InspectionSpec, Diagnostic> {
    use crate::table::InspectionSpec;
    match (separator, sheet) {
        (Some(_), Some(_)) => Err(type_error("sheet and separator cannot be combined", span)),
        (None, Some(value)) => Ok(InspectionSpec::Sheet(check_sheet_literal(value)?)),
        (Some(value), None) => {
            let LoweredExprKind::Text(text) = &value.kind else {
                return Err(type_error("separator must be a Text literal", value.span));
            };
            Ok(InspectionSpec::Csv(Separator::new(text).map_err(|_| {
                type_error("invalid CSV separator", value.span)
            })?))
        }
        (None, None) => Ok(InspectionSpec::Auto),
    }
}

/// Validate the exact static sheet selection without reading a workbook.
pub(crate) fn check_sheet_literal(value: &LoweredExpr) -> Result<Box<str>, Diagnostic> {
    let LoweredExprKind::Text(name) = &value.kind else {
        return Err(type_error("sheet must be a Text literal", value.span));
    };
    if name.is_empty()
        || name.chars().count() > 31
        || name
            .chars()
            .any(|c| c.is_control() || matches!(c, '[' | ']' | ':' | '*' | '?' | '/' | '\\'))
    {
        return Err(type_error("invalid XLSX sheet name", value.span));
    }
    Ok(name.as_str().into())
}

/// Validate declarations without observing any filesystem state.
/// A separator is intentionally a static Text literal in the first S3 slice.
pub fn check_table_columns(
    columns: &[ColumnDecl],
    separator: Option<&LoweredExpr>,
    span: Span,
) -> Result<(Schema, Separator), Diagnostic> {
    let mut names = std::collections::BTreeSet::new();
    if columns.is_empty() || columns.len() > MAX_COLUMNS {
        return Err(type_error("invalid table column count", span));
    }
    let mut specs = Vec::with_capacity(columns.len());
    for column in columns {
        if !identifier(&column.name) {
            return Err(type_error("invalid table column name", column.name_span));
        }
        if !names.insert(column.name.as_str()) {
            return Err(Diagnostic::error(
                DiagnosticCode::NameConflict,
                "duplicate table column",
                Some(column.name_span),
            ));
        }
        specs.push(ColumnSpec {
            name: column.name.clone(),
            kind: column.kind,
        });
    }
    let schema = Schema::new(specs).map_err(|_| type_error("invalid table schema", span))?;
    let separator = if let Some(value) = separator {
        let LoweredExprKind::Text(text) = &value.kind else {
            return Err(type_error("separator must be a Text literal", value.span));
        };
        Separator::new(text).map_err(|_| type_error("invalid CSV separator", value.span))?
    } else {
        Separator::default()
    };
    Ok((schema, separator))
}

/// The first typed where subset. The containing schema supplies the binding,
/// so no external name, interpreted string, or call can enter this plan.
/// The literal is checked by the same TypeChecker as all S1/S2 expressions.
#[derive(Debug, PartialEq, Eq)]
pub struct CheckedTableEquality {
    pub column: usize,
    pub constant: CheckedExpr,
}

pub fn check_table_equality(
    schema: &Schema,
    predicate: LoweredExpr,
) -> Result<CheckedTableEquality, Diagnostic> {
    let predicate = resolve_table_equality(predicate)?;
    let mut schemas = Vec::new();
    let models = crate::model_schema::ModelRegistry::default();
    let checker = TypeChecker {
        models: &models,
        table_schemas: &mut schemas,
        first_ai_span: None,
        slot_types: Vec::new(),
        signatures: &[],
        return_type: None,
    };
    check_resolved_table_equality(schema, predicate, &checker)
}

pub(crate) fn resolve_table_equality(
    predicate: LoweredExpr,
) -> Result<ResolvedTableEquality, Diagnostic> {
    let span = predicate.span;
    let LoweredExprKind::Binary {
        op: BinaryOp::Equal,
        left,
        right,
    } = predicate.kind
    else {
        return Err(Diagnostic::error(
            DiagnosticCode::UnsupportedFeature,
            "this table slice supports where COLUMN == LITERAL",
            Some(span),
        ));
    };
    let LoweredExprKind::Name(name) = left.kind else {
        return Err(type_error(
            "where requires a column name on the left",
            left.span,
        ));
    };
    Ok(ResolvedTableEquality {
        column: name,
        column_span: left.span,
        constant: resolve_table_literal(*right)?,
    })
}

fn check_resolved_table_equality(
    schema: &Schema,
    predicate: ResolvedTableEquality,
    checker: &TypeChecker<'_>,
) -> Result<CheckedTableEquality, Diagnostic> {
    let column = schema
        .columns()
        .iter()
        .position(|c| c.name == predicate.column)
        .ok_or_else(|| {
            Diagnostic::error(
                DiagnosticCode::UndefinedName,
                "undefined table column",
                Some(predicate.column_span),
            )
        })?;
    let constant = checker.expression(predicate.constant)?;
    let expected = Type::from_scalar(schema.columns()[column].kind);
    if expected.binary_result(BinaryOp::Equal, constant.ty) != Some(Type::Bool) {
        return Err(type_error(
            "where equality requires identical scalar types",
            constant.span,
        ));
    }
    Ok(CheckedTableEquality { column, constant })
}

fn resolve_table_literal(literal: LoweredExpr) -> Result<ResolvedExpr, Diagnostic> {
    let LoweredExpr { kind, span } = literal;
    let kind = match kind {
        LoweredExprKind::Integer(value) => ResolvedExprKind::Integer(value),
        LoweredExprKind::Float(value) => ResolvedExprKind::Float(value),
        LoweredExprKind::Text(value) => ResolvedExprKind::Text(value),
        LoweredExprKind::Bool(value) => ResolvedExprKind::Bool(value),
        LoweredExprKind::Unary {
            op: UnaryOp::Negate,
            operand,
        } if matches!(
            &operand.kind,
            LoweredExprKind::Integer(_) | LoweredExprKind::Float(_)
        ) =>
        {
            ResolvedExprKind::Unary {
                op: UnaryOp::Negate,
                operand: Box::new(resolve_table_literal(*operand)?),
            }
        }
        _ => {
            return Err(Diagnostic::error(
                DiagnosticCode::UnsupportedFeature,
                "this table slice requires a scalar literal in where",
                Some(span),
            ));
        }
    };
    Ok(ResolvedExpr { kind, span })
}

fn indexed_element_type(ty: Type, span: Span) -> Result<Type, Diagnostic> {
    if let Type::ModelList(model) = ty {
        return Ok(Type::Model(model));
    }
    ty.list_element().map(Type::from_scalar).ok_or_else(|| {
        type_error(
            format!("indexing requires a list, got {}", ty.as_str()),
            span,
        )
    })
}

fn type_error(message: impl Into<String>, span: Span) -> Diagnostic {
    Diagnostic::error(DiagnosticCode::TypeMismatch, message, Some(span))
}

fn internal_error(message: &str, span: Option<Span>) -> Diagnostic {
    Diagnostic::error(DiagnosticCode::InternalError, message, span)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FileId, SourceFile, lower_program, parse_program, resolve_program};

    fn check(text: &str) -> Result<CheckedProgram, Diagnostic> {
        let source = SourceFile::from_bytes(
            FileId::new(1),
            "test.abs".to_string(),
            text.as_bytes().to_vec(),
        )
        .unwrap();

        let parsed = parse_program(&source)?;
        let lowered = lower_program(parsed);
        let resolved = resolve_program(lowered)?;

        check_program(resolved)
    }

    #[test]
    fn accepts_empty_program() {
        let program = check("").unwrap();

        assert!(program.statements().is_empty());
        assert!(program.slot_types().is_empty());
    }

    #[test]
    fn infers_slot_types() {
        let program = check(
            "total = 10 + 5 * 2\n\
             nome = \"Gabriel\" + \" Almeida\"\n\
             aprovado = total >= 18\n\
             show total\n\
             show nome\n\
             show aprovado",
        )
        .unwrap();

        assert_eq!(program.slot_types(), &[Type::Int, Type::Text, Type::Bool]);

        assert_eq!(program.statements().len(), 6);
    }

    #[test]
    fn preserves_slot_type_on_update() {
        let program = check(
            "total = 10\n\
             total = total + 5\n\
             show total",
        )
        .unwrap();

        assert_eq!(program.slot_types(), &[Type::Int]);
    }

    #[test]
    fn rejects_assignment_type_change() {
        let error = check(
            "total = 10\n\
             total = \"Gabriel\"",
        )
        .unwrap_err();

        assert_eq!(error.code, DiagnosticCode::TypeMismatch);
    }

    #[test]
    fn rejects_invalid_operators() {
        for text in [
            "x = 10 + \"5\"",
            "x = true + false",
            "x = \"a\" - \"b\"",
            "x = -true",
            "x = 10 == \"10\"",
            "x = \"a\" < \"b\"",
        ] {
            let error = check(text).unwrap_err();

            assert_eq!(error.code, DiagnosticCode::TypeMismatch);
        }
    }

    #[test]
    fn checks_simulated_catalog_entry_without_special_parser_rules() {
        let program = check("result = rf06_probe(42, true)").unwrap();
        assert_eq!(program.slot_types(), &[Type::Int]);
        let CheckedStmtKind::Assignment { value, .. } = &program.statements()[0].kind else {
            panic!("expected assignment");
        };
        assert!(
            matches!(&value.kind, CheckedExprKind::Call { callee: Builtin::Rf06Probe, args } if args.len() == 2)
        );
        assert!(check("rf06_probe(42, true)").is_ok());
        for source in [
            "rf06_probe()",
            "rf06_probe 1",
            "rf06_probe(1, 2)",
            "rf06_probe(true, false)",
        ] {
            assert_eq!(
                check(source).unwrap_err().code,
                DiagnosticCode::InvalidSignature,
                "{source}"
            );
        }
    }

    #[test]
    fn infers_function_signature_from_catalog_without_call_sites() {
        let program =
            check("fn selecionar(numero, habilitado):\n    return rf06_probe(numero, habilitado)")
                .unwrap();
        let function = &program.functions()[0];
        assert_eq!(function.parameter_types(), &[Type::Int, Type::Bool]);
        assert_eq!(function.return_type(), Type::Int);
        assert!(check("fn contar(itens):\n    return len(itens)\nshow contar([1, 2])").is_ok());
    }

    #[test]
    fn rejects_invalid_catalog_calls_during_inference_even_in_uncalled_functions() {
        for source in [
            "fn f():\n    return rf06_probe(1, 2)",
            "fn f():\n    return rf06_probe(true, false)",
            "fn f():\n    return len(1)",
            "fn f():\n    show show(1)",
        ] {
            assert_eq!(
                check(source).unwrap_err().code,
                DiagnosticCode::TypeMismatch,
                "{source}"
            );
        }
        for source in [
            "fn f():\n    return rf06_probe(1)",
            "fn f():\n    return len()",
            "fn f():\n    show()",
        ] {
            assert_eq!(
                check(source).unwrap_err().code,
                DiagnosticCode::InvalidSignature,
                "{source}"
            );
        }
    }

    #[test]
    fn validates_show_signature() {
        for text in ["show()", "show(1, 2)", "show(show(1))"] {
            let error = check(text).unwrap_err();

            assert_eq!(error.code, DiagnosticCode::InvalidSignature);
        }

        assert!(check("show 10").is_ok());
        assert!(check("show \"Gabriel\"").is_ok());
        assert!(check("show true").is_ok());
        assert!(check("show 10 + 10").is_ok());
    }

    #[test]
    fn rejects_unit_binding() {
        let error = check("resultado = show(10)").unwrap_err();

        assert_eq!(error.code, DiagnosticCode::TypeMismatch);
    }

    #[test]
    fn accepts_integer_extremes() {
        let program = check(
            "maximo = 9223372036854775807\n\
             minimo = -9223372036854775808",
        )
        .unwrap();

        let CheckedStmtKind::Assignment { value, .. } = &program.statements()[1].kind else {
            panic!("expected assignment");
        };

        assert_eq!(value.kind, CheckedExprKind::Integer(i64::MIN));

        assert_eq!(program.slot_types(), &[Type::Int, Type::Int]);
    }

    #[test]
    fn rejects_out_of_range_integer_literals() {
        for text in [
            "x = 9223372036854775808",
            "x = -9223372036854775809",
            "x = 999999999999999999999999999999",
        ] {
            let error = check(text).unwrap_err();

            assert_eq!(error.code, DiagnosticCode::TypeMismatch);
        }
    }

    #[test]
    fn checks_binary_spines_at_depth_limit_without_reassociation() {
        let text = format!(
            "total = 256{}\nint empty = []\na = [] == empty\nb = empty == []",
            "-1".repeat(127)
        );
        let program = check(&text).unwrap();
        assert_eq!(
            program.slot_types(),
            &[
                Type::Int,
                Type::List(ScalarType::Int),
                Type::Bool,
                Type::Bool
            ]
        );

        let CheckedStmtKind::Assignment { value, .. } = &program.statements()[0].kind else {
            panic!("expected assignment");
        };
        let mut current = value;
        for _ in 0..127 {
            let CheckedExprKind::Binary { op, left, right } = &current.kind else {
                panic!("expected left-associative binary expression");
            };
            assert_eq!(*op, BinaryOp::Subtract);
            assert_eq!(right.kind, CheckedExprKind::Integer(1));
            current = left;
        }
        assert_eq!(current.kind, CheckedExprKind::Integer(256));
    }

    #[test]
    fn operator_chain_keeps_inner_error_before_outer_operand() {
        let text = "x = 1+true+[]";
        let error = check(text).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::TypeMismatch);
        assert!(error.message.contains("operator Add"));
        let span = error.primary_span.unwrap();
        assert_eq!(&text[span.start_byte()..span.end_byte()], "1+true");
    }

    #[test]
    fn rejects_long_index_spine_at_first_non_list_target() {
        let text = format!("items = [1]\nx = items{}", "[0]".repeat(127));
        let error = check(&text).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::TypeMismatch);
        let span = error.primary_span.unwrap();
        assert_eq!(&text[span.start_byte()..span.end_byte()], "items[0]");
    }

    #[test]
    fn defers_runtime_arithmetic_errors() {
        assert!(check("x = 10 / 0").is_ok());

        assert!(check("x = 9223372036854775807 + 1").is_ok());
    }

    #[test]
    fn checks_boolean_conditions_and_types_in_all_branches() {
        let program = check(
            "total = 10\nif (total >= 10):\n    local = 1\nelse if (false):\n    local = true\nelse:\n    local = \"texto\"\nafter = 3",
        )
        .unwrap();
        assert_eq!(
            program.slot_types(),
            &[Type::Int, Type::Int, Type::Bool, Type::Text, Type::Int]
        );

        let CheckedStmtKind::If {
            branches,
            else_body,
        } = &program.statements()[1].kind
        else {
            panic!("expected checked conditional");
        };
        assert_eq!(branches.len(), 2);
        assert!(
            branches
                .iter()
                .all(|(condition, _)| condition.ty == Type::Bool)
        );
        assert!(else_body.is_some());
    }

    #[test]
    fn rejects_non_boolean_conditions() {
        for text in [
            "if (1):\n    show 1",
            "if (\"texto\"):\n    show 1",
            "if (show(1)):\n    show 2",
            "if (true):\n    show 1\nelse if (2):\n    show 2",
        ] {
            let error = check(text).unwrap_err();
            assert_eq!(error.code, DiagnosticCode::TypeMismatch, "{text}");
            assert!(error.message.contains("condition must be Bool"));
        }
    }

    #[test]
    fn rejects_type_errors_even_in_unselected_branches() {
        for text in [
            "x = 10\nif (false):\n    x = \"texto\"",
            "if (true):\n    show 1\nelse:\n    x = true + 1",
        ] {
            let error = check(text).unwrap_err();
            assert_eq!(error.code, DiagnosticCode::TypeMismatch);
        }
    }

    #[test]
    fn checks_logical_expressions_and_infers_boolean_bindings() {
        let program =
            check("a = true\nb = false\nc = a and not b\nd = a or b\nif c and d:\n    show c")
                .unwrap();
        assert_eq!(
            program.slot_types(),
            &[Type::Bool, Type::Bool, Type::Bool, Type::Bool]
        );
    }

    #[test]
    fn rejects_non_boolean_operands_even_when_runtime_would_skip_them() {
        for text in [
            "show false and 1",
            "show true or \"texto\"",
            "show 1 and true",
            "show not 0",
            "show not show(1)",
            "show false and show(1)",
        ] {
            let error = check(text).unwrap_err();
            assert_eq!(error.code, DiagnosticCode::TypeMismatch, "{text}");
        }

        let error = check("show true or inexistente").unwrap_err();
        assert_eq!(error.code, DiagnosticCode::UndefinedName);
    }

    #[test]
    fn infers_homogeneous_list_types() {
        let program =
            check("ints = [1, 2 + 3]\ntexts = [\"a\", \"b\"]\nbools = [true, false]").unwrap();
        assert_eq!(
            program.slot_types(),
            &[
                Type::List(ScalarType::Int),
                Type::List(ScalarType::Text),
                Type::List(ScalarType::Bool),
            ]
        );
    }

    #[test]
    fn accepts_explicit_scalar_and_list_types() {
        let program = check(
            "int idade = 25\ntext nome = \"Gabriel\"\nbool ativo = true\nint numeros = []\ntext nomes = []\nbool estados = []"
        ).unwrap();
        assert_eq!(
            program.slot_types(),
            &[
                Type::Int,
                Type::Text,
                Type::Bool,
                Type::List(ScalarType::Int),
                Type::List(ScalarType::Text),
                Type::List(ScalarType::Bool),
            ]
        );
        assert!(
            check("numeros = [1]\nnumeros = []\nshow numeros == []\nshow [] == numeros").is_ok()
        );
        assert!(check("numeros = [1]\nint copia = numeros").is_ok());
    }

    #[test]
    fn rejects_incompatible_list_types() {
        for text in [
            "x = []",
            "x = [1, \"2\"]",
            "x = [[1], [2]]",
            "x = [show(1)]",
            "int x = [\"a\"]",
            "text x = 1",
            "x = [1]\nx = [false]",
            "x = [1]\nx = 1",
            "int x = []\ntext x = []",
            "show [1] + [2]",
            "show [1] < [2]",
            "show [1] == [true]",
            "show [] == []",
        ] {
            let error = check(text).unwrap_err();
            assert_eq!(
                error.code,
                DiagnosticCode::TypeMismatch,
                "{text}: {error:?}"
            );
        }
    }

    #[test]
    fn accepts_display_of_list_values() {
        for text in [
            "show [1, 2]",
            "show [true, false]",
            "show [\"a\", \"b\"]",
            "int numeros = []\nshow numeros",
            "nomes = [\"Maria\"]\nshow(nomes)",
        ] {
            assert!(check(text).is_ok(), "{text}");
        }
    }

    #[test]
    fn rejects_display_of_untyped_empty_list() {
        let error = check("show []").unwrap_err();
        assert_eq!(error.code, DiagnosticCode::TypeMismatch);
    }

    #[test]
    fn resolves_names_inside_list_elements() {
        assert!(check("x = 1\nnumeros = [x, x + 1]").is_ok());
        let error = check("numeros = [missing]").unwrap_err();
        assert_eq!(error.code, DiagnosticCode::UndefinedName);
    }

    #[test]
    fn infers_len_return_type_and_checks_signature() {
        let program = check("numeros = [1, 2]\ntotal = len(numeros)\nshow len(numeros)").unwrap();
        assert_eq!(
            program.slot_types(),
            &[Type::List(ScalarType::Int), Type::Int]
        );
        assert!(check("text nomes = []\nshow len(nomes)").is_ok());
        for text in ["len()", "len(1)", "len(\"abc\")", "len([1], [2])"] {
            let error = check(text).unwrap_err();
            assert_eq!(error.code, DiagnosticCode::InvalidSignature, "{text}");
        }
        assert_eq!(
            check("len([])").unwrap_err().code,
            DiagnosticCode::TypeMismatch
        );
    }

    #[test]
    fn checks_iterables_and_iteration_element_types() {
        let program = check("nomes = [\"a\", \"b\"]\nfor nome in nomes:\n    show nome").unwrap();
        assert_eq!(
            program.slot_types(),
            &[Type::List(ScalarType::Text), Type::Text]
        );
        assert!(check("bool valores = []\nfor valor in valores:\n    show valor").is_ok());

        for text in [
            "for n in 1:\n    show n",
            "for n in \"abc\":\n    show n",
            "for n in []:\n    show n",
            "for n in [1]:\n    n = \"a\"",
            "text nomes = []\nfor nome in nomes:\n    invalid = nome + 1",
        ] {
            let error = check(text).unwrap_err();
            assert_eq!(error.code, DiagnosticCode::TypeMismatch, "{text}");
        }
    }

    #[test]
    fn infers_interpolation_as_text_for_all_scalar_types() {
        let program = check(
            "nome = \"Gabriel\"\nidade = 14\nativo = true\nmensagem = \"{nome}: {idade}, {ativo}\"",
        )
        .unwrap();
        assert_eq!(
            program.slot_types(),
            &[Type::Text, Type::Int, Type::Bool, Type::Text]
        );
    }

    #[test]
    fn rejects_list_interpolation_and_type_change() {
        for text in ["numeros = [1, 2]\nshow \"{numeros}\"", "n = 1\nn = \"{n}\""] {
            let error = check(text).unwrap_err();
            assert_eq!(error.code, DiagnosticCode::TypeMismatch);
        }
    }

    #[test]
    fn infers_selected_element_scalar_types() {
        let program = check("numeros = [1, 2]\nn = numeros[0]\nnomes = [\"Ana\"]\nnome = nomes[0]\nflags = [true]\nflag = flags[0]\nnumeros[1] = n + 2").unwrap();
        assert_eq!(
            program.slot_types(),
            &[
                Type::List(ScalarType::Int),
                Type::Int,
                Type::List(ScalarType::Text),
                Type::Text,
                Type::List(ScalarType::Bool),
                Type::Bool,
            ]
        );
    }

    #[test]
    fn rejects_invalid_index_types_targets_and_replacements() {
        for source in [
            "numeros = [1]\nshow numeros[true]",
            "numeros = [1]\nshow numeros[\"0\"]",
            "numeros = [1]\nnumeros[false] = 2",
            "n = 1\nshow n[0]",
            "n = \"abc\"\nshow n[0]",
            "n = 1\nn[0] = 2",
            "nomes = [\"Ana\"]\nnomes[0] = 1",
            "numeros = [1]\nnumeros[0] = [2]",
            "numeros = [1]\nnumeros[0] = show(1)",
            "show [][0]",
            "numeros = [1]\nif false:\n    numeros[0] = \"x\"",
        ] {
            assert_eq!(
                check(source).unwrap_err().code,
                DiagnosticCode::TypeMismatch,
                "{source}"
            );
        }
    }

    #[test]
    fn defers_index_bounds_to_execution() {
        assert!(check("int numeros = []\nshow numeros[0]").is_ok());
        assert!(check("numeros = [1]\nnumeros[-1] = 2").is_ok());
    }
    #[test]
    fn checks_both_function_forms_before_runtime_support() {
        for source in [
            "fn dobro(n):\n    return n * 2",
            "fn dobro(int n) -> int:\n    n * 2",
            "show 1\nfn dobro(n):\n    return n * 2\nshow dobro(2)",
        ] {
            let program = check(source).unwrap();
            assert_eq!(program.functions()[0].parameter_types(), &[Type::Int]);
            assert_eq!(program.functions()[0].return_type(), Type::Int);
        }
    }

    #[test]
    fn infers_untyped_signature_from_operations_and_preserves_checked_frame() {
        let program =
            check("fn dobro(n):\n    local = n * 2\n    return local\nresultado = dobro(21)")
                .unwrap();
        let function = &program.functions()[0];
        assert_eq!(function.name(), "dobro");
        assert_eq!(function.id().index(), 0);
        assert_eq!(function.parameter_types(), &[Type::Int]);
        assert_eq!(function.return_type(), Type::Int);
        assert_eq!(function.slot_types(), &[Type::Int, Type::Int]);
        assert_eq!(program.slot_types(), &[Type::Int]);
        let CheckedStmtKind::Return(Some(value)) = &function.statements()[1].kind else {
            panic!("expected return");
        };
        assert_eq!(value.ty, Type::Int);
        let CheckedStmtKind::Assignment { value, .. } = &program.statements()[0].kind else {
            panic!("expected assignment");
        };
        let CheckedExprKind::FunctionCall { callee, args } = &value.kind else {
            panic!("expected user function call");
        };
        assert_eq!(*callee, function.id());
        assert_eq!(args[0].ty, Type::Int);
        assert_eq!(value.ty, Type::Int);
    }

    #[test]
    fn infers_overloaded_addition_from_call_sites_without_dynamic_typing() {
        let program = check(
            "fn juntar(a, b):\n    return a + b\nfn somar(a, b):\n    return a + b\nshow juntar(\"Olá \", \"Gabriel\")\nshow somar(1, 2)"
        ).unwrap();
        assert_eq!(
            program.functions()[0].parameter_types(),
            &[Type::Text, Type::Text]
        );
        assert_eq!(program.functions()[0].return_type(), Type::Text);
        assert_eq!(
            program.functions()[1].parameter_types(),
            &[Type::Int, Type::Int]
        );
        assert_eq!(program.functions()[1].return_type(), Type::Int);
    }

    #[test]
    fn infers_identity_and_boolean_result_from_context() {
        let program =
            check("fn identidade(x):\n    return x\nif identidade(true):\n    show 1").unwrap();
        assert_eq!(program.functions()[0].parameter_types(), &[Type::Bool]);
        assert_eq!(program.functions()[0].return_type(), Type::Bool);
    }

    #[test]
    fn propagates_constraints_across_forward_calls_and_uninvoked_functions() {
        let program =
            check("fn dobro(n):\n    return identidade(n) * 2\nfn identidade(x):\n    return x")
                .unwrap();
        for function in program.functions() {
            assert_eq!(function.parameter_types(), &[Type::Int]);
            assert_eq!(function.return_type(), Type::Int);
        }

        let program =
            check("fn dobro(int n) -> int:\n    identidade(n)\nfn identidade(x):\n    return x")
                .unwrap();
        assert_eq!(program.functions()[1].parameter_types(), &[Type::Int]);
        assert_eq!(program.functions()[1].return_type(), Type::Int);
    }

    #[test]
    fn rejects_monomorphic_argument_conflicts_even_in_unreachable_calls() {
        for source in [
            "fn identidade(x):\n    return x\nshow identidade(1)\nshow identidade(\"a\")",
            "fn dobro(n):\n    return n * 2\nif false:\n    show dobro(true)",
            "fn f(n):\n    return n\nfn g():\n    return f(true)\nshow f(1)",
        ] {
            assert_eq!(
                check(source).unwrap_err().code,
                DiagnosticCode::TypeMismatch,
                "{source}"
            );
        }
    }

    #[test]
    fn rejects_ambiguous_function_signatures_without_guessing_types() {
        for source in [
            "fn identidade(x):\n    return x",
            "fn juntar(a, b):\n    return a + b",
            "fn vazio():\n    return []",
            "fn tamanho(itens):\n    return len(itens)",
            "fn mostrar(nome):\n    show nome",
        ] {
            let error = check(source).unwrap_err();
            assert_eq!(error.code, DiagnosticCode::TypeMismatch, "{source}");
            assert!(error.message.contains("cannot infer"), "{error:?}");
            assert!(error.primary_span.is_some());
        }
    }

    #[test]
    fn validates_arity_and_typed_function_contracts() {
        for source in [
            "fn dobro(n):\n    return n * 2\nshow dobro()",
            "fn dobro(int n) -> int:\n    n * 2\nshow dobro(1, 2)",
            "fn f():\n    return g(1)\nfn g():\n    return 1",
        ] {
            assert_eq!(
                check(source).unwrap_err().code,
                DiagnosticCode::InvalidSignature,
                "{source}"
            );
        }
        for source in [
            "fn dobro(int n) -> int:\n    n * 2\nshow dobro(\"2\")",
            "fn f(text n) -> int:\n    n",
            "fn f(bool n) -> int:\n    n * 2",
            "fn f(int n) -> int:\n    n = true\n    n",
        ] {
            assert_eq!(
                check(source).unwrap_err().code,
                DiagnosticCode::TypeMismatch,
                "{source}"
            );
        }
    }

    #[test]
    fn checks_return_paths_and_infers_consistent_branch_types() {
        let program = check(
            "fn escolher(cond):\n    if cond:\n        return 1\n    else if not cond:\n        return 2\n    else:\n        return 3"
        ).unwrap();
        assert_eq!(program.functions()[0].parameter_types(), &[Type::Bool]);
        assert_eq!(program.functions()[0].return_type(), Type::Int);
        let program =
            check("fn escolher(cond):\n    if cond:\n        return 1\n    return 2").unwrap();
        assert_eq!(program.functions()[0].return_type(), Type::Int);

        for source in [
            "fn f(cond):\n    if cond:\n        return 1",
            "fn f():\n    for n in [1]:\n        return n",
            "fn f(cond):\n    if cond:\n        return 1\n    else:\n        return true",
            "fn f(cond):\n    if cond:\n        return\n    else:\n        return 1",
            "fn f():\n    return 1\n    return true",
        ] {
            let error = check(source).unwrap_err();
            assert_eq!(error.code, DiagnosticCode::TypeMismatch, "{source}");
            assert!(error.primary_span.is_some());
        }
    }

    #[test]
    fn infers_unit_for_action_functions_and_bare_returns() {
        let program = check(
            "fn cumprimentar(nome):\n    show \"Olá {nome}\"\nfn sair():\n    return\ncumprimentar(\"Gabriel\")\nsair()"
        ).unwrap();
        assert_eq!(program.functions()[0].parameter_types(), &[Type::Text]);
        assert_eq!(program.functions()[0].return_type(), Type::Unit);
        assert_eq!(program.functions()[1].return_type(), Type::Unit);
        assert!(matches!(
            &program.functions()[1].statements()[0].kind,
            CheckedStmtKind::Return(None)
        ));

        let program = check("fn f(cond):\n    if cond:\n        return\n    show 1").unwrap();
        assert_eq!(program.functions()[0].return_type(), Type::Unit);
        for source in [
            "fn f():\n    show 1\nx = f()",
            "fn f():\n    return show(1)",
            "fn f():\n    return\nshow f()",
        ] {
            assert_eq!(
                check(source).unwrap_err().code,
                DiagnosticCode::TypeMismatch,
                "{source}"
            );
        }
    }

    #[test]
    fn infers_list_parameters_elements_and_returns() {
        let program = check(
            "fn primeiro(itens):\n    return itens[0]\nfn copiar(itens):\n    return itens\nshow primeiro([10, 20])\nnomes = copiar([\"Gabriel\"])"
        ).unwrap();
        assert_eq!(
            program.functions()[0].parameter_types(),
            &[Type::List(ScalarType::Int)]
        );
        assert_eq!(program.functions()[0].return_type(), Type::Int);
        assert_eq!(
            program.functions()[1].parameter_types(),
            &[Type::List(ScalarType::Text)]
        );
        assert_eq!(
            program.functions()[1].return_type(),
            Type::List(ScalarType::Text)
        );
        assert_eq!(program.slot_types(), &[Type::List(ScalarType::Text)]);
    }

    #[test]
    fn supports_known_list_context_for_empty_arguments_and_returns() {
        let program = check(
            "fn tamanho(itens):\n    return len(itens)\nshow tamanho([1])\nshow tamanho([])\nfn vazio():\n    return []\ntext nomes = vazio()"
        ).unwrap();
        assert_eq!(
            program.functions()[0].parameter_types(),
            &[Type::List(ScalarType::Int)]
        );
        assert_eq!(program.functions()[0].return_type(), Type::Int);
        assert_eq!(
            program.functions()[1].return_type(),
            Type::List(ScalarType::Text)
        );
    }

    #[test]
    fn checks_for_and_index_assignments_inside_function_frames() {
        let program = check(
            "fn alterar(itens):\n    itens[0] = 9\n    for item in itens:\n        show item * 2\n    return itens"
        ).unwrap();
        let function = &program.functions()[0];
        assert_eq!(function.parameter_types(), &[Type::List(ScalarType::Int)]);
        assert_eq!(function.return_type(), Type::List(ScalarType::Int));
        assert_eq!(
            function.slot_types(),
            &[Type::List(ScalarType::Int), Type::Int]
        );
        assert_eq!(
            check("fn f(itens):\n    itens[0] = 1\n    return itens\nshow f([true])")
                .unwrap_err()
                .code,
            DiagnosticCode::TypeMismatch
        );
    }

    #[test]
    fn checks_all_function_bodies_and_preserves_existing_scalar_rules() {
        for source in [
            "fn f():\n    x = 1\n    x = true\n    return x",
            "fn f():\n    return 9223372036854775808",
            "fn f():\n    if false:\n        show true * 1\n    return 1",
            "fn f():\n    return 1\nitems = []\nitems = [1]",
            "fn f():\n    return 1\nitems = [1, true]",
            "fn f():\n    return 1\nshow 1 + \"1\"",
        ] {
            assert_eq!(
                check(source).unwrap_err().code,
                DiagnosticCode::TypeMismatch,
                "{source}"
            );
        }
        let program = check("fn minimo():\n    return -9223372036854775808").unwrap();
        let CheckedStmtKind::Return(Some(value)) = &program.functions()[0].statements()[0].kind
        else {
            panic!("expected return");
        };
        assert_eq!(value.kind, CheckedExprKind::Integer(i64::MIN));
    }

    #[test]
    fn propagates_long_signature_chains_without_recursive_graph_traversal() {
        use std::fmt::Write;
        const LENGTH: usize = 512;
        let mut source = String::from("show f0(1)\n");
        for n in 0..LENGTH - 1 {
            writeln!(&mut source, "fn f{n}(x):\n    return f{}(x)", n + 1).unwrap();
        }
        write!(&mut source, "fn f{}(x):\n    return x", LENGTH - 1).unwrap();
        let program = check(&source).unwrap();
        assert_eq!(program.functions().len(), LENGTH);
        for function in program.functions() {
            assert_eq!(function.parameter_types(), &[Type::Int]);
            assert_eq!(function.return_type(), Type::Int);
        }
    }

    #[test]
    fn checks_float_bindings_and_lists_without_type_changes() {
        let program = check("float medida = 1.25\nmedida = medida + 0.75\nfloat medidas = []\nmedidas = [1.5, 2.0]\nmedidas[0] = 3.5\nresultado = medidas[0]\nshow \"Medida: {medida}\"").unwrap();
        assert_eq!(
            program.slot_types(),
            &[Type::Float, Type::List(ScalarType::Float), Type::Float]
        );
        let CheckedStmtKind::Assignment { value, .. } = &program.statements()[0].kind else {
            panic!("expected assignment");
        };
        assert_eq!(
            value.kind,
            CheckedExprKind::Float(FiniteFloat::new(1.25).unwrap())
        );
    }

    #[test]
    fn rejects_numeric_coercions_mixed_lists_conditions_and_float_indices() {
        for source in [
            "float x = 1",
            "int x = 1.0",
            "x = 1.5\nx = 1",
            "show 1.0 + 1",
            "show 2 * 1.5",
            "show 1.0 == 1",
            "show 2.0 < 3",
            "show 2.5 and true",
            "if 0.0:\n    show 1",
            "x = [1.0, 2]",
            "float x = [1]",
            "x = [1.0]\nx[0] = 2",
            "x = [1.0]\nshow x[0.0]",
            "x = [1.0]\nx[0.0] = 2.0",
            "show [1.0] == [1]",
        ] {
            assert_eq!(
                check(source).unwrap_err().code,
                DiagnosticCode::TypeMismatch,
                "{source}"
            );
        }
    }

    #[test]
    fn validates_float_literal_range_but_defers_arithmetic_failures() {
        let too_large = format!("show {}.0", "9".repeat(309));
        assert_eq!(
            check(&too_large).unwrap_err().code,
            DiagnosticCode::TypeMismatch
        );
        let large_finite = format!("show 1{}.0", "0".repeat(308));
        assert!(check(&large_finite).is_ok());
        assert!(check("show 10.0 / 0.0").is_ok());
        assert!(check(&format!("show 1{}.0 * 10.0", "0".repeat(308))).is_ok());
    }

    #[test]
    fn infers_float_signatures_from_literals_arguments_and_return_types() {
        let program = check(
            "fn dobro(n):\n    return n * 2.0\nfn negar(n):\n    return -n\nfn media(float a, float b) -> float:\n    (a + b) / 2.0\nfn comparar(a, b):\n    return a < b\nshow negar(1.25)\nshow comparar(1.0, 2.5)"
        ).unwrap();
        for function in &program.functions()[..3] {
            assert!(
                function
                    .parameter_types()
                    .iter()
                    .all(|ty| *ty == Type::Float)
            );
            assert_eq!(function.return_type(), Type::Float);
        }
        assert_eq!(
            program.functions()[3].parameter_types(),
            &[Type::Float, Type::Float]
        );
        assert_eq!(program.functions()[3].return_type(), Type::Bool);
        let program = check(
            "fn calcular(float n) -> float:\n    identidade(n)\nfn identidade(x):\n    return x",
        )
        .unwrap();
        assert_eq!(program.functions()[1].parameter_types(), &[Type::Float]);
        assert_eq!(program.functions()[1].return_type(), Type::Float);
    }

    #[test]
    fn does_not_guess_integer_or_float_for_unconstrained_numeric_functions() {
        for source in [
            "fn negar(n):\n    return -n",
            "fn multiplicar(a, b):\n    return a * b",
            "fn comparar(a, b):\n    return a > b",
        ] {
            let error = check(source).unwrap_err();
            assert_eq!(error.code, DiagnosticCode::TypeMismatch);
            assert!(error.message.contains("cannot infer"));
        }
        for source in [
            "fn dobro(n):\n    return n * 2.0\nshow dobro(1)",
            "fn dobro(float n) -> float:\n    n * 2",
            "fn id(n):\n    return n\nshow id(1.0)\nshow id(1)",
        ] {
            assert_eq!(
                check(source).unwrap_err().code,
                DiagnosticCode::TypeMismatch
            );
        }
    }

    #[test]
    fn infers_float_list_domains_across_iteration_and_index_assignment() {
        let program = check(
            "fn alterar(itens):\n    itens[0] = 2.5\n    for item in itens:\n        show item\n    return itens\nfloat lista = alterar([1.0])\nfn vazio():\n    return []\nfloat medidas = vazio()"
        ).unwrap();
        assert_eq!(
            program.functions()[0].parameter_types(),
            &[Type::List(ScalarType::Float)]
        );
        assert_eq!(
            program.functions()[0].return_type(),
            Type::List(ScalarType::Float)
        );
        assert_eq!(
            program.functions()[0].slot_types(),
            &[Type::List(ScalarType::Float), Type::Float]
        );
        assert_eq!(
            program.functions()[1].return_type(),
            Type::List(ScalarType::Float)
        );
        assert_eq!(
            program.slot_types(),
            &[Type::List(ScalarType::Float), Type::List(ScalarType::Float)]
        );
    }

    #[test]
    fn checks_ask_default_and_explicit_scalar_types_and_slot_updates() {
        let program = check("ask nome\nask int idade\nask float altura\nask bool ativo\nask idade = \"Idade: \"\nask text nome\nask altura").unwrap();
        assert_eq!(
            program.slot_types(),
            &[Type::Text, Type::Int, Type::Float, Type::Bool]
        );
        assert!(matches!(
            &program.statements()[4].kind,
            CheckedStmtKind::Ask {
                action: AssignmentKind::Update,
                input_type: ScalarType::Int,
                ..
            }
        ));
        assert!(matches!(
            &program.statements()[6].kind,
            CheckedStmtKind::Ask {
                input_type: ScalarType::Float,
                ..
            }
        ));
    }

    #[test]
    fn rejects_non_text_prompts_and_incompatible_target_types() {
        for source in [
            "ask nome = 1",
            "ask nome = true",
            "ask nome = show(1)",
            "ask nome = [\"texto\"]",
            "x = [1]\nask x",
            "x = [1]\nask int x",
            "x = 1\nask text x",
            "ask x\nx = 1",
            "if false:\n    ask x = 1",
        ] {
            assert_eq!(
                check(source).unwrap_err().code,
                DiagnosticCode::TypeMismatch,
                "{source}"
            );
        }
    }

    #[test]
    fn infers_signatures_and_checks_prompt_calls_and_updated_parameters() {
        let program = check("fn ler():\n    ask nome = mensagem()\n    return nome\nfn mensagem():\n    return \"Nome: \"\nfn atualizar(n):\n    ask n\n    return n\nshow atualizar(1.0)\nfn ano() -> int:\n    ask int valor\n    valor").unwrap();
        assert_eq!(program.functions()[0].return_type(), Type::Text);
        assert_eq!(program.functions()[1].return_type(), Type::Text);
        assert_eq!(program.functions()[2].parameter_types(), &[Type::Float]);
        assert_eq!(program.functions()[2].return_type(), Type::Float);
        assert_eq!(program.functions()[3].return_type(), Type::Int);
        assert_eq!(
            check("fn f(n):\n    ask n\n    return n").unwrap_err().code,
            DiagnosticCode::TypeMismatch
        );
        assert_eq!(
            check("fn f() -> int:\n    ask nome\n    nome")
                .unwrap_err()
                .code,
            DiagnosticCode::TypeMismatch
        );
    }
}
