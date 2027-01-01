use crate::model_schema::{ModelId, ModelRegistry};
use std::collections::{HashMap, VecDeque};

use crate::diag::{Diagnostic, DiagnosticCode};
use crate::intent::Builtin;
use crate::lower::{
    LoweredExpr, LoweredExprKind, LoweredFunction, LoweredProgram, LoweredStmt, LoweredStmtKind,
};
use crate::source::Span;
use crate::syntax::{
    BinaryOp, ColumnDecl, FieldAnnotation, ListActionKind, ModelBinding, ModelFieldAccess,
    ModelListBinding, ModelValueBinding, NamedArgument, NominalWrapperAnnotation,
    NominalWrapperBinding, NominalWrapperInit, ScalarType, SignatureAnnotation, TextPart,
    TypeAnnotation, UnaryOp, WrapperBinding, WrapperType,
};
use crate::table::{MAX_SCHEMAS, Schema, SchemaId, Separator};
use crate::types::{NominalPayload, NominalWrapper, Type};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotId(usize);

impl SlotId {
    pub fn index(self) -> usize {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FunctionId(usize);

impl FunctionId {
    pub fn index(self) -> usize {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssignmentKind {
    Create,
    Update,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ResolvedProgram {
    // Executable top-level statements; declarations live separately.
    pub statements: Vec<ResolvedStmt>,
    pub slot_count: usize,
    pub functions: Vec<ResolvedFunction>,
    // Dependency order: all callees before their callers.
    pub function_order: Vec<FunctionId>,
    pub(crate) models: ModelRegistry,
    pub(crate) table_schemas: Vec<Schema>,
    pub(crate) first_table_span: Option<Span>,
    pub(crate) first_inspection_span: Option<Span>,
}

impl ResolvedProgram {
    pub fn models(&self) -> &ModelRegistry {
        &self.models
    }

    pub fn table_schemas(&self) -> &[Schema] {
        &self.table_schemas
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct ResolvedParameter {
    pub name: String,
    pub name_span: Span,
    pub slot: SlotId,
    pub annotation: Option<Type>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ResolvedFunction {
    pub id: FunctionId,
    pub name: String,
    pub name_span: Span,
    pub parameters: Vec<ResolvedParameter>,
    pub return_type: Option<Type>,
    pub body: Vec<ResolvedStmt>,
    // Independent frame slot space: parameters occupy the first slots.
    pub slot_count: usize,
    pub span: Span,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ResolvedStmt {
    pub kind: ResolvedStmtKind,
    pub span: Span,
}

/// Local models occupy a single nominal slot, with checked declaration-order fields.
/// Whole-model argument and return require an explicit nominal signature.
#[derive(Debug, PartialEq, Eq)]
pub struct ResolvedModelBinding {
    pub model: ModelId,
    pub slot: SlotId,
    pub fields: Vec<ResolvedModelField>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ResolvedModelConstruction {
    pub model: ModelId,
    pub fields: Vec<ResolvedModelField>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ResolvedModelValueBinding {
    pub list: bool,
    pub model: ModelId,
    pub slot: SlotId,
    pub value: ResolvedExpr,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ResolvedModelListBinding {
    pub model: ModelId,
    pub slot: SlotId,
    pub items: Vec<ResolvedExpr>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ResolvedModelField {
    pub position: usize,
    pub name_span: Span,
    pub ty: Type,
    pub value: ResolvedExpr,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ResolvedNominalWrapperBinding {
    pub kind: NominalWrapper,
    pub slot: SlotId,
    pub init: NominalWrapperInit<ResolvedExpr>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WrapperInspection {
    Active,
    Success,
    Failure,
}

#[derive(Debug, PartialEq, Eq)]
pub struct WrapperAccess {
    pub target: Box<ResolvedExpr>,
    pub kind: NominalWrapper,
    pub inspection: WrapperInspection,
    pub ty: Type,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ResolvedWrapperBinding {
    pub flag: SlotId,
    pub active: bool,
    pub payload: Option<ResolvedWrapperPayload>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ResolvedWrapperPayload {
    pub slot: SlotId,
    pub ty: Type,
    pub value: ResolvedExpr,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ModelProjection {
    pub target: Box<ResolvedExpr>,
    pub model: ModelId,
    pub position: usize,
    pub ty: Type,
}

#[derive(Debug, PartialEq, Eq)]
pub struct GuardedSlot {
    pub flag: SlotId,
    pub expected: bool,
    pub payload: Option<SlotId>,
    pub ty: Type,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ResolvedStmtKind {
    WrapperBinding(Box<ResolvedWrapperBinding>),
    NominalWrapperBinding(Box<ResolvedNominalWrapperBinding>),
    ModelBinding(Box<ResolvedModelBinding>),
    ModelValueBinding(Box<ResolvedModelValueBinding>),
    ModelListBinding(Box<ResolvedModelListBinding>),
    Ask {
        annotation: Option<ScalarType>,
        slot: SlotId,
        action: AssignmentKind,
        name_span: Span,
        prompt: Option<Box<ResolvedExpr>>,
    },
    Return(Option<Box<ResolvedExpr>>),

    Assignment {
        annotation: Option<TypeAnnotation>,
        slot: SlotId,
        action: AssignmentKind,
        name_span: Span,
        value: ResolvedExpr,
    },

    IndexAssignment {
        slot: SlotId,
        name_span: Span,
        index: Box<ResolvedExpr>,
        value: ResolvedExpr,
    },

    ListAction {
        slot: SlotId,
        name_span: Span,
        action: ListActionKind,
        action_span: Span,
        argument: ResolvedExpr,
    },

    Call(ResolvedExpr),

    For {
        slot: SlotId,
        name_span: Span,
        iterable: ResolvedExpr,
        body: Vec<ResolvedStmt>,
    },

    If {
        branches: Vec<(ResolvedExpr, Vec<ResolvedStmt>)>,
        else_body: Option<Vec<ResolvedStmt>>,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub struct ResolvedExpr {
    pub kind: ResolvedExprKind,
    pub span: Span,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ResolvedExprKind {
    Inspect {
        path: Box<ResolvedExpr>,
        spec: Box<crate::table::InspectionSpec>,
    },
    ShowDocument {
        slot: SlotId,
        // Keep the extra diagnostic span off all scalar expression frames.
        name_span: Box<Span>,
        view: crate::syntax::DocumentView,
    },
    TableRead {
        schema: SchemaId,
        separator: Option<Separator>,
        path: Box<ResolvedExpr>,
    },
    TableReadXlsx {
        schema: SchemaId,
        sheet: Box<str>,
        path: Box<ResolvedExpr>,
    },
    // Keep the table-specific span and predicate off the scalar expression
    // enum's stack payload. The box replaces the previous predicate box.
    Filter(Box<ResolvedTableFilter>),
    Classify(Box<ResolvedClassify>),
    Integer(String),
    Float(String),
    Text(String),
    Interpolated(Vec<TextPart<ResolvedExpr>>),
    Bool(bool),
    List(Vec<ResolvedExpr>),
    Index {
        target: Box<ResolvedExpr>,
        index: Box<ResolvedExpr>,
    },

    Variable(SlotId),
    GuardedSlot(Box<GuardedSlot>),
    WrapperAccess(Box<WrapperAccess>),
    ModelField(Box<ModelProjection>),
    OptionalValue {
        kind: NominalWrapper,
        value: Option<Box<ResolvedExpr>>,
    },
    ModelListLiteral {
        model: ModelId,
        items: Vec<ResolvedExpr>,
    },
    ModelConstruction(Box<ResolvedModelConstruction>),

    Unary {
        op: UnaryOp,
        operand: Box<ResolvedExpr>,
    },

    Binary {
        op: BinaryOp,
        left: Box<ResolvedExpr>,
        right: Box<ResolvedExpr>,
    },

    Call {
        callee: Builtin,
        args: Vec<ResolvedExpr>,
    },

    FunctionCall {
        callee: FunctionId,
        args: Vec<ResolvedExpr>,
    },
}

/// The schema resolves the column name, not the lexical variable scope.
#[derive(Debug, PartialEq, Eq)]
pub struct ResolvedTableEquality {
    pub(crate) column: String,
    pub(crate) column_span: Span,
    pub(crate) constant: ResolvedExpr,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ResolvedTableFilter {
    pub table: SlotId,
    pub table_span: Span,
    pub predicate: ResolvedTableEquality,
}

/// Source-bound AI plan, with no resolved provider or authority.
#[derive(Debug, PartialEq, Eq)]
pub struct ResolvedClassify {
    pub table: SlotId,
    pub table_span: Span,
    pub options: crate::ai::ClassifyOptions,
    pub column_span: Span,
    pub output_span: Span,
}

enum LocalBinding {
    Value(SlotId),
    Model {
        schema: ModelId,
        slot: SlotId,
    },
    ModelList {
        schema: ModelId,
        slot: SlotId,
    },
    IterationModel {
        schema: ModelId,
        slot: SlotId,
    },
    NominalWrapper {
        kind: NominalWrapper,
        slot: SlotId,
    },
    Wrapper {
        kind: WrapperType,
        flag: SlotId,
        payload: Option<SlotId>,
        active: bool,
    },
}

struct Resolver<'a> {
    table_schemas: Vec<Schema>,
    first_table_span: Option<Span>,
    first_inspection_span: Option<Span>,
    // Names are visible only within their lexical scope and its children.
    scopes: Vec<HashMap<String, LocalBinding>>,
    // IDs remain unique across all branches in this frame.
    slot_count: usize,
    functions: &'a HashMap<String, FunctionId>,
    function_returns: HashMap<usize, Option<Type>>,
    slot_types: HashMap<usize, Type>,
    models: &'a ModelRegistry,
    model_names: Option<&'a HashMap<String, ModelId>>,
    in_function: bool,
    calls: Vec<(FunctionId, Span)>,
}

fn field_type(
    annotation: &FieldAnnotation,
    lookup: impl Fn(&str, Span) -> Result<ModelId, Diagnostic>,
) -> Result<Type, Diagnostic> {
    Ok(match annotation {
        FieldAnnotation::Data(annotation) => Type::from_annotation(*annotation),
        FieldAnnotation::Model { name, span } => Type::Model(lookup(name, *span)?),
        FieldAnnotation::ModelList { name, span } => Type::ModelList(lookup(name, *span)?),
        FieldAnnotation::OptionalScalar(scalar) => Type::OptionalScalar(*scalar),
        FieldAnnotation::OptionalModel { name, span } => Type::OptionalModel(lookup(name, *span)?),
        FieldAnnotation::OptionalModelList { name, span } => {
            Type::OptionalModelList(lookup(name, *span)?)
        }
    })
}

fn unknown_field_model(name: &str, span: Span) -> Diagnostic {
    Diagnostic::error(
        DiagnosticCode::UndefinedName,
        format!("unknown model type '{name}' in field"),
        Some(span),
    )
}

pub fn resolve_program(program: LoweredProgram) -> Result<ResolvedProgram, Diagnostic> {
    // Register every top-level function name before resolving any bodies.
    // This permits forward calls without depending on execution order.
    let mut names = HashMap::new();
    for statement in &program.statements {
        if let LoweredStmtKind::Function(function) = &statement.kind {
            if Builtin::lookup(&function.name).is_some() || names.contains_key(&function.name) {
                return Err(Diagnostic::error(
                    DiagnosticCode::NameConflict,
                    format!(
                        "function '{}' conflicts with an existing callable",
                        function.name
                    ),
                    Some(function.name_span),
                ));
            }
            let id = FunctionId(names.len());
            names.insert(function.name.clone(), id);
        }
    }

    let mut models = ModelRegistry::default();
    let mut model_ids = HashMap::new();
    for statement in &program.statements {
        if let LoweredStmtKind::Model(model) = &statement.kind {
            if Builtin::lookup(&model.name).is_some() || names.contains_key(&model.name) {
                return Err(Diagnostic::error(
                    DiagnosticCode::NameConflict,
                    format!("model '{}' conflicts with an existing callable", model.name),
                    Some(model.name_span),
                ));
            }
            let id = models.reserve_named(model, &model.name)?;
            model_ids.insert(model.name.clone(), id);
        }
    }
    for statement in &program.statements {
        if let LoweredStmtKind::Model(model) = &statement.kind {
            let id = model_ids[&model.name];
            models.set_fields(id, model, |annotation| {
                field_type(annotation, |name, span| {
                    model_ids
                        .get(name)
                        .copied()
                        .ok_or_else(|| unknown_field_model(name, span))
                })
            })?;
        }
    }
    models.validate_composition()?;
    let mut function_returns = HashMap::new();
    {
        let signature_resolver = Resolver::new(&names, &models, false);
        for statement in &program.statements {
            if let LoweredStmtKind::Function(function) = &statement.kind {
                let id = names[&function.name];
                let ty = function
                    .return_type
                    .clone()
                    .map(|annotation| signature_resolver.signature_type(annotation))
                    .transpose()?;
                function_returns.insert(id.index(), ty);
            }
        }
    }
    let mut resolver = Resolver::new(&names, &models, false);
    resolver.function_returns = function_returns.clone();
    let mut functions = Vec::with_capacity(names.len());
    let mut graph = Vec::with_capacity(names.len());
    let mut statements = Vec::new();

    for statement in program.statements {
        match statement.kind {
            LoweredStmtKind::Model(_) => {}
            LoweredStmtKind::Function(function) => {
                let id = names.get(&function.name).copied().ok_or_else(|| {
                    Diagnostic::error(
                        DiagnosticCode::InternalError,
                        "missing registered function",
                        Some(function.name_span),
                    )
                })?;
                let (function, calls) = resolve_function(
                    *function,
                    id,
                    statement.span,
                    &names,
                    &models,
                    None,
                    &function_returns,
                )?;
                functions.push(function);
                graph.push(calls);
            }
            kind => statements.push(resolver.statement(LoweredStmt {
                kind,
                span: statement.span,
            })?),
        }
    }

    let function_order = dependency_order(&functions, &graph)?;

    Ok(ResolvedProgram {
        statements,
        slot_count: resolver.slot_count,
        functions,
        function_order,
        table_schemas: resolver.table_schemas,
        first_table_span: resolver.first_table_span,
        first_inspection_span: resolver.first_inspection_span,
        models,
    })
}

/// A module whose import indices have already been checked by the project loader.
pub(crate) struct LinkModule {
    pub(crate) name: String,
    pub(crate) imports: Vec<usize>,
    pub(crate) program: LoweredProgram,
}

/// Register globally unique FunctionIds and nominal ModelIds, but resolve each
/// function using its own lexical module map and direct, public dependencies.
/// A qualified string is never a grant or a late runtime lookup.
pub(crate) fn resolve_linked_modules(
    modules: Vec<LinkModule>,
) -> Result<ResolvedProgram, Diagnostic> {
    let mut names = vec![HashMap::new(); modules.len()];
    let mut public = vec![HashMap::new(); modules.len()];
    let mut model_names = vec![HashMap::new(); modules.len()];
    let mut models = ModelRegistry::default();
    let mut function_count = 0;
    for (module, entry) in modules.iter().enumerate() {
        for statement in &entry.program.statements {
            match &statement.kind {
                LoweredStmtKind::Function(function) | LoweredStmtKind::PublicFunction(function) => {
                    if Builtin::lookup(&function.name).is_some()
                        || names[module].contains_key(&function.name)
                    {
                        return Err(Diagnostic::error(
                            DiagnosticCode::NameConflict,
                            format!(
                                "function '{}' conflicts with an existing callable",
                                function.name
                            ),
                            Some(function.name_span),
                        ));
                    }
                    let id = FunctionId(function_count);
                    function_count += 1;
                    names[module].insert(function.name.clone(), id);
                    if matches!(&statement.kind, LoweredStmtKind::PublicFunction(_)) {
                        public[module].insert(function.name.clone(), id);
                    }
                }
                LoweredStmtKind::Model(_) => {}
                _ if module == 0 => {}
                _ => {
                    return Err(Diagnostic::error(
                        DiagnosticCode::UnexpectedSyntax,
                        "imported module may contain only declarations",
                        Some(statement.span),
                    ));
                }
            }
        }
    }
    for (module, entry) in modules.iter().enumerate() {
        for statement in &entry.program.statements {
            if let LoweredStmtKind::Model(model) = &statement.kind {
                if Builtin::lookup(&model.name).is_some()
                    || names[module].contains_key(&model.name)
                    || model_names[module].contains_key(&model.name)
                {
                    return Err(Diagnostic::error(
                        DiagnosticCode::NameConflict,
                        "model conflicts with a module declaration",
                        Some(model.name_span),
                    ));
                }
                let qualified = format!("{}.{}", entry.name, model.name);
                let id = models.reserve_named(model, &qualified)?;
                model_names[module].insert(model.name.clone(), id);
            }
        }
    }
    for (module, entry) in modules.iter().enumerate() {
        for statement in &entry.program.statements {
            if let LoweredStmtKind::Model(model) = &statement.kind {
                let id = model_names[module][&model.name];
                models.set_fields(id, model, |annotation| {
                    field_type(annotation, |name, span| {
                        model_names[module]
                            .get(name)
                            .copied()
                            .ok_or_else(|| unknown_field_model(name, span))
                    })
                })?;
            }
        }
    }
    models.validate_composition()?;
    let mut function_returns = HashMap::new();
    for (module, entry) in modules.iter().enumerate() {
        let mut signature_resolver = Resolver::new(&names[module], &models, false);
        signature_resolver.model_names = Some(&model_names[module]);
        for statement in &entry.program.statements {
            if let LoweredStmtKind::Function(function) | LoweredStmtKind::PublicFunction(function) =
                &statement.kind
            {
                let id = names[module][&function.name];
                let ty = function
                    .return_type
                    .clone()
                    .map(|annotation| signature_resolver.signature_type(annotation))
                    .transpose()?;
                function_returns.insert(id.index(), ty);
            }
        }
    }
    for (module, entry) in modules.iter().enumerate() {
        for &dependency in &entry.imports {
            let imported = modules.get(dependency).ok_or_else(|| {
                Diagnostic::error(
                    DiagnosticCode::InternalError,
                    "invalid module dependency",
                    None,
                )
            })?;
            for (name, id) in &public[dependency] {
                names[module].insert(format!("{}.{}", imported.name, name), *id);
            }
        }
    }
    let mut functions = Vec::with_capacity(function_count);
    let mut graph = Vec::with_capacity(function_count);
    let mut root_statements = Vec::new();
    let mut root_slot_count = 0;
    for (module, entry) in modules.into_iter().enumerate() {
        let mut root_resolver = (module == 0).then(|| {
            let mut resolver = Resolver::new(&names[module], &models, false);
            resolver.model_names = Some(&model_names[module]);
            resolver.function_returns = function_returns.clone();
            resolver
        });
        for statement in entry.program.statements {
            match statement.kind {
                LoweredStmtKind::Function(function) | LoweredStmtKind::PublicFunction(function) => {
                    let id = names[module][&function.name];
                    let (mut function, calls) = resolve_function(
                        *function,
                        id,
                        statement.span,
                        &names[module],
                        &models,
                        Some(&model_names[module]),
                        &function_returns,
                    )?;
                    function.name = format!("{}.{}", entry.name, function.name);
                    functions.push(function);
                    graph.push(calls);
                }
                LoweredStmtKind::Model(_) => {}
                kind => {
                    let resolver = root_resolver.as_mut().ok_or_else(|| {
                        Diagnostic::error(
                            DiagnosticCode::UnexpectedSyntax,
                            "imported module may contain only declarations",
                            Some(statement.span),
                        )
                    })?;
                    root_statements.push(resolver.statement(LoweredStmt {
                        kind,
                        span: statement.span,
                    })?);
                }
            }
        }
        if let Some(resolver) = root_resolver {
            root_slot_count = resolver.slot_count;
        }
    }
    let function_order = dependency_order(&functions, &graph)?;
    Ok(ResolvedProgram {
        statements: root_statements,
        slot_count: root_slot_count,
        functions,
        function_order,
        models,
        table_schemas: Vec::new(),
        first_table_span: None,
        first_inspection_span: None,
    })
}

fn resolve_function(
    function: LoweredFunction,
    id: FunctionId,
    span: Span,
    names: &HashMap<String, FunctionId>,
    models: &ModelRegistry,
    model_names: Option<&HashMap<String, ModelId>>,
    function_returns: &HashMap<usize, Option<Type>>,
) -> Result<(ResolvedFunction, Vec<(FunctionId, Span)>), Diagnostic> {
    // A fresh resolver creates a separate slot space. No top-level
    // variables or variables from other function frames are captured.
    let mut resolver = Resolver::new(names, models, true);
    resolver.model_names = model_names;
    resolver.function_returns = function_returns.clone();
    let mut parameters = Vec::with_capacity(function.parameters.len());
    let result = function
        .return_type
        .map(|annotation| resolver.signature_type(annotation))
        .transpose()?;

    for parameter in function.parameters {
        if resolver.lookup_binding(&parameter.name).is_some()
            || resolver.is_callable_name(&parameter.name)
        {
            return Err(Diagnostic::error(
                DiagnosticCode::NameConflict,
                format!(
                    "parameter '{}' conflicts with an existing name",
                    parameter.name
                ),
                Some(parameter.name_span),
            ));
        }
        let annotation = parameter
            .annotation
            .map(|annotation| resolver.signature_type(annotation))
            .transpose()?;
        let slot = SlotId(resolver.slot_count);
        resolver.slot_count += 1;
        let binding = match annotation {
            Some(Type::Model(schema)) => {
                if parameter.name == "ai" {
                    return Err(Diagnostic::error(
                        DiagnosticCode::NameConflict,
                        "model parameter cannot use the AI command namespace",
                        Some(parameter.name_span),
                    ));
                }
                LocalBinding::Model { schema, slot }
            }
            Some(Type::ModelList(schema)) => {
                if parameter.name == "ai" {
                    return Err(Diagnostic::error(
                        DiagnosticCode::NameConflict,
                        "model list parameter cannot use the AI command namespace",
                        Some(parameter.name_span),
                    ));
                }
                LocalBinding::ModelList { schema, slot }
            }
            Some(ty) if ty.nominal_wrapper().is_some() => {
                let kind = ty.nominal_wrapper().ok_or_else(|| {
                    Diagnostic::error(
                        DiagnosticCode::InternalError,
                        "invalid nominal wrapper parameter",
                        Some(parameter.name_span),
                    )
                })?;
                LocalBinding::NominalWrapper { kind, slot }
            }
            _ => LocalBinding::Value(slot),
        };
        if let Some(ty) = annotation {
            resolver.slot_types.insert(slot.index(), ty);
        }
        resolver.scopes[0].insert(parameter.name.clone(), binding);
        parameters.push(ResolvedParameter {
            name: parameter.name,
            name_span: parameter.name_span,
            slot,
            annotation,
        });
    }

    let body = function
        .body
        .into_iter()
        .map(|statement| resolver.statement(statement))
        .collect::<Result<Vec<_>, _>>()?;

    Ok((
        ResolvedFunction {
            id,
            name: function.name,
            name_span: function.name_span,
            parameters,
            return_type: result,
            body,
            slot_count: resolver.slot_count,
            span,
        },
        resolver.calls,
    ))
}

fn dependency_order(
    functions: &[ResolvedFunction],
    graph: &[Vec<(FunctionId, Span)>],
) -> Result<Vec<FunctionId>, Diagnostic> {
    // Kahn's algorithm with callee -> caller dependency edges. No Rust
    // recursion is needed, even for long chains of function declarations.
    let mut pending: Vec<usize> = graph.iter().map(Vec::len).collect();
    let mut dependents = vec![Vec::new(); graph.len()];

    for (caller, calls) in graph.iter().enumerate() {
        for (callee, _) in calls {
            dependents[callee.index()].push(FunctionId(caller));
        }
    }

    let mut ready: VecDeque<_> = pending
        .iter()
        .enumerate()
        .filter_map(|(index, count)| (*count == 0).then_some(FunctionId(index)))
        .collect();

    let mut order = Vec::with_capacity(graph.len());
    while let Some(callee) = ready.pop_front() {
        order.push(callee);
        for caller in &dependents[callee.index()] {
            pending[caller.index()] -= 1;
            if pending[caller.index()] == 0 {
                ready.push_back(*caller);
            }
        }
    }

    if order.len() != graph.len() {
        // Walk remaining dependencies until a cycle edge is reached.
        // This reports a call on a cycle, rather than a nonrecursive
        // function which only happens to depend on the cycle.
        let mut current = pending.iter().position(|count| *count > 0).ok_or_else(|| {
            Diagnostic::error(
                DiagnosticCode::InternalError,
                "invalid function dependency graph",
                None,
            )
        })?;
        let mut visited = vec![false; graph.len()];
        loop {
            visited[current] = true;
            let (callee, span) = graph[current]
                .iter()
                .copied()
                .find(|(callee, _)| pending[callee.index()] > 0)
                .ok_or_else(|| {
                    Diagnostic::error(
                        DiagnosticCode::InternalError,
                        "invalid function dependency edge",
                        None,
                    )
                })?;
            if visited[callee.index()] {
                return Err(Diagnostic::error(
                    DiagnosticCode::UnsupportedFeature,
                    format!(
                        "recursive call to '{}' is not supported",
                        functions[callee.index()].name
                    ),
                    Some(span),
                ));
            }
            current = callee.index();
        }
    }

    Ok(order)
}

impl<'a> Resolver<'a> {
    fn new(
        functions: &'a HashMap<String, FunctionId>,
        models: &'a ModelRegistry,
        in_function: bool,
    ) -> Self {
        Self {
            table_schemas: Vec::new(),
            first_table_span: None,
            first_inspection_span: None,
            scopes: vec![HashMap::new()],
            slot_count: 0,
            functions,
            function_returns: HashMap::new(),
            slot_types: HashMap::new(),
            models,
            model_names: None,
            in_function,
            calls: Vec::new(),
        }
    }

    fn find_model(&self, name: &str) -> Option<&crate::model_schema::ModelSchema> {
        match self.model_names {
            Some(names) => self.models.get(*names.get(name)?),
            None => self.models.find(name),
        }
    }

    fn lowered_nominal_type(&self, expression: &LoweredExpr) -> Option<Type> {
        match &expression.kind {
            LoweredExprKind::Name(name) => match self.lookup_binding(name) {
                Some(LocalBinding::Model { schema, .. })
                | Some(LocalBinding::IterationModel { schema, .. }) => Some(Type::Model(*schema)),
                Some(LocalBinding::ModelList { schema, .. }) => Some(Type::ModelList(*schema)),
                Some(LocalBinding::NominalWrapper { kind, .. }) => Some(kind.ty()),
                _ => None,
            },
            LoweredExprKind::ModelField(access) => {
                let Some(Type::Model(model)) = self.lowered_nominal_type(&access.target) else {
                    return None;
                };
                self.models
                    .get(model)?
                    .field(&access.field)
                    .map(|field| field.ty())
            }
            LoweredExprKind::Index { target, .. } => match self.lowered_nominal_type(target) {
                Some(Type::ModelList(model)) => Some(Type::Model(model)),
                _ => None,
            },
            LoweredExprKind::ModelConstruction(construction) => self
                .find_model(&construction.model)
                .map(|schema| Type::Model(schema.id())),
            LoweredExprKind::Call { callee, .. } => {
                if matches!(callee.as_str(), "has" | "is_ok") {
                    return Some(Type::Bool);
                }
                // value/error on a field or nominal binding.
                let LoweredExprKind::Call { args, .. } = &expression.kind else {
                    return None;
                };
                if matches!(callee.as_str(), "value" | "error")
                    && args.len() == 1
                    && let Some(ty) = self.lowered_nominal_type(&args[0])
                    && let Some(kind) = ty.nominal_wrapper()
                {
                    return Some(if callee == "error" {
                        kind.failure()?.ty()
                    } else {
                        kind.success().ty()
                    });
                }
                let id = self.functions.get(callee)?;
                self.function_returns.get(&id.index()).copied().flatten()
            }
            _ => None,
        }
    }

    fn resolved_nominal_type(&self, expression: &ResolvedExpr) -> Option<Type> {
        match &expression.kind {
            ResolvedExprKind::Variable(slot) => self.slot_types.get(&slot.index()).copied(),
            ResolvedExprKind::ModelField(projection) => Some(projection.ty),
            ResolvedExprKind::WrapperAccess(access) => Some(access.ty),
            ResolvedExprKind::GuardedSlot(guard) => Some(guard.ty),
            ResolvedExprKind::ModelConstruction(construction) => {
                Some(Type::Model(construction.model))
            }
            ResolvedExprKind::ModelListLiteral { model, .. } => Some(Type::ModelList(*model)),
            ResolvedExprKind::OptionalValue { kind, .. } => Some(kind.ty()),
            ResolvedExprKind::Index { target, .. } => match self.resolved_nominal_type(target) {
                Some(Type::ModelList(model)) => Some(Type::Model(model)),
                _ => None,
            },
            ResolvedExprKind::FunctionCall { callee, .. } => self
                .function_returns
                .get(&callee.index())
                .copied()
                .flatten(),
            _ => None,
        }
    }

    fn signature_type(&self, annotation: SignatureAnnotation) -> Result<Type, Diagnostic> {
        match annotation {
            SignatureAnnotation::Data(annotation) => Ok(Type::from_annotation(annotation)),
            SignatureAnnotation::Wrapper(annotation) => {
                self.wrapper_kind(annotation).map(NominalWrapper::ty)
            }
            SignatureAnnotation::ModelList { name, span } => self
                .find_model(&name)
                .map(|schema| Type::ModelList(schema.id()))
                .ok_or_else(|| {
                    Diagnostic::error(
                        DiagnosticCode::UndefinedName,
                        format!("unknown model type '{name}'"),
                        Some(span),
                    )
                }),
            SignatureAnnotation::Model { name, span } => self
                .find_model(&name)
                .map(|schema| Type::Model(schema.id()))
                .ok_or_else(|| {
                    Diagnostic::error(
                        DiagnosticCode::UndefinedName,
                        format!("unknown model type '{name}'"),
                        Some(span),
                    )
                }),
        }
    }

    fn wrapper_kind(
        &self,
        annotation: NominalWrapperAnnotation,
    ) -> Result<NominalWrapper, Diagnostic> {
        let schema = self.find_model(&annotation.model).ok_or_else(|| {
            Diagnostic::error(
                DiagnosticCode::UndefinedName,
                "unknown model in wrapper",
                Some(annotation.span),
            )
        })?;
        let payload = if annotation.list {
            NominalPayload::List(schema.id())
        } else {
            NominalPayload::Model(schema.id())
        };
        if annotation.optional {
            return Ok(NominalWrapper::Optional(payload));
        }
        let (error_name, error_span) = annotation.error.ok_or_else(|| {
            Diagnostic::error(
                DiagnosticCode::InternalError,
                "result annotation without error type",
                Some(annotation.span),
            )
        })?;
        let failure = if error_name == "text" {
            NominalPayload::Scalar(crate::ScalarType::Text)
        } else {
            let error_schema = self.find_model(&error_name).ok_or_else(|| {
                Diagnostic::error(
                    DiagnosticCode::UndefinedName,
                    "unknown error model in result",
                    Some(error_span),
                )
            })?;
            NominalPayload::Model(error_schema.id())
        };
        Ok(NominalWrapper::Result {
            success: payload,
            failure,
        })
    }

    fn is_callable_name(&self, name: &str) -> bool {
        Builtin::lookup(name).is_some()
            || self.functions.contains_key(name)
            || self.find_model(name).is_some()
    }

    fn protect_callable_name(&self, name: &str, span: Span) -> Result<(), Diagnostic> {
        self.protect_assignment_name(name, span, false)
    }

    fn protect_assignment_name(
        &self,
        name: &str,
        span: Span,
        allow_nominal_value: bool,
    ) -> Result<(), Diagnostic> {
        let kind = if Builtin::lookup(name).is_some() {
            "builtin"
        } else if self.functions.contains_key(name) {
            "function"
        } else if self.find_model(name).is_some() {
            "model"
        } else if matches!(
            self.lookup_binding(name),
            Some(LocalBinding::IterationModel { .. })
        ) || (!allow_nominal_value
            && matches!(self.lookup_binding(name), Some(LocalBinding::Model { .. })))
        {
            "immutable model instance"
        } else if !allow_nominal_value
            && matches!(
                self.lookup_binding(name),
                Some(LocalBinding::ModelList { .. })
            )
        {
            "immutable model list"
        } else if matches!(
            self.lookup_binding(name),
            Some(LocalBinding::Wrapper { .. } | LocalBinding::NominalWrapper { .. })
        ) {
            "immutable optional/result"
        } else {
            return Ok(());
        };

        Err(Diagnostic::error(
            DiagnosticCode::NameConflict,
            format!("cannot assign to {kind} '{name}'"),
            Some(span),
        ))
    }

    fn lookup_binding(&self, name: &str) -> Option<&LocalBinding> {
        self.scopes.iter().rev().find_map(|scope| scope.get(name))
    }

    fn lookup(&self, name: &str) -> Option<SlotId> {
        match self.lookup_binding(name) {
            Some(
                LocalBinding::Value(slot)
                | LocalBinding::Model { slot, .. }
                | LocalBinding::ModelList { slot, .. },
            ) => Some(*slot),
            _ => None,
        }
    }

    fn block(&mut self, statements: Vec<LoweredStmt>) -> Result<Vec<ResolvedStmt>, Diagnostic> {
        self.scopes.push(HashMap::new());

        let result = statements
            .into_iter()
            .map(|statement| self.statement(statement))
            .collect();

        let _ = self.scopes.pop();

        result
    }

    fn iteration_block(
        &mut self,
        name: String,
        name_span: Span,
        statements: Vec<LoweredStmt>,
        model: Option<ModelId>,
    ) -> Result<(SlotId, Vec<ResolvedStmt>), Diagnostic> {
        // Iteration introduces a new local, without implicit shadowing.
        if self.is_callable_name(&name)
            || self.lookup_binding(&name).is_some()
            || (model.is_some() && name == "ai")
        {
            return Err(Diagnostic::error(
                DiagnosticCode::NameConflict,
                format!("iteration variable '{name}' conflicts with an existing name"),
                Some(name_span),
            ));
        }

        let slot = SlotId(self.slot_count);
        self.slot_count += 1;
        if let Some(schema) = model {
            self.slot_types.insert(slot.index(), Type::Model(schema));
        }
        let binding = model.map_or(LocalBinding::Value(slot), |schema| {
            LocalBinding::IterationModel { schema, slot }
        });
        self.scopes.push(HashMap::from([(name, binding)]));
        let result = statements
            .into_iter()
            .map(|statement| self.statement(statement))
            .collect::<Result<Vec<_>, _>>();
        let _ = self.scopes.pop();
        Ok((slot, result?))
    }

    fn assignment_target(
        &mut self,
        name: String,
        span: Span,
    ) -> Result<(SlotId, AssignmentKind), Diagnostic> {
        if let Some(slot) = self.lookup(&name) {
            return Ok((slot, AssignmentKind::Update));
        }
        let slot = SlotId(self.slot_count);
        let scope = self.scopes.last_mut().ok_or_else(|| {
            Diagnostic::error(
                DiagnosticCode::InternalError,
                "missing variable scope",
                Some(span),
            )
        })?;
        scope.insert(name, LocalBinding::Value(slot));
        self.slot_count += 1;
        Ok((slot, AssignmentKind::Create))
    }

    fn statement(&mut self, statement: LoweredStmt) -> Result<ResolvedStmt, Diagnostic> {
        let kind = match statement.kind {
            LoweredStmtKind::Ask {
                annotation,
                name,
                name_span,
                prompt,
            } => {
                self.protect_callable_name(&name, name_span)?;
                // Resolve the prompt before introducing a new variable.
                let prompt = prompt
                    .map(|value| self.expression(*value).map(Box::new))
                    .transpose()?;
                let (slot, action) = self.assignment_target(name, name_span)?;
                ResolvedStmtKind::Ask {
                    annotation,
                    slot,
                    action,
                    name_span,
                    prompt,
                }
            }
            LoweredStmtKind::Use(_) | LoweredStmtKind::PublicFunction(_) => {
                return Err(Diagnostic::error(
                    DiagnosticCode::UnsupportedFeature,
                    "use and pub fn require the explicit local project loader",
                    Some(statement.span),
                ));
            }
            LoweredStmtKind::WrapperBinding(binding) => self.resolve_wrapper_binding(*binding)?,
            LoweredStmtKind::NominalWrapperBinding(binding) => {
                self.resolve_nominal_wrapper(*binding)?
            }
            LoweredStmtKind::ModelBinding(binding) => self.resolve_model_binding(*binding)?,
            LoweredStmtKind::ModelValueBinding(binding) => {
                self.resolve_model_value_binding(*binding)?
            }
            LoweredStmtKind::ModelListBinding(binding) => {
                self.resolve_model_list_binding(*binding)?
            }
            LoweredStmtKind::Model(_) => {
                return Err(Diagnostic::error(
                    DiagnosticCode::UnexpectedSyntax,
                    "models must be declared at the top level",
                    Some(statement.span),
                ));
            }
            LoweredStmtKind::Function(_) => {
                return Err(Diagnostic::error(
                    DiagnosticCode::UnexpectedSyntax,
                    "functions must be declared at the top level",
                    Some(statement.span),
                ));
            }
            LoweredStmtKind::Return(value) => {
                if !self.in_function {
                    return Err(Diagnostic::error(
                        DiagnosticCode::UnexpectedSyntax,
                        "'return' is only allowed inside a function",
                        Some(statement.span),
                    ));
                }
                ResolvedStmtKind::Return(
                    value
                        .map(|value| self.expression(*value).map(Box::new))
                        .transpose()?,
                )
            }
            LoweredStmtKind::Binding {
                annotation,
                name,
                name_span,
                value,
            } => {
                self.protect_assignment_name(&name, name_span, true)?;

                let value = self.expression(value)?;

                let (slot, action) = self.assignment_target(name, name_span)?;

                ResolvedStmtKind::Assignment {
                    annotation,
                    slot,
                    action,
                    name_span,
                    value,
                }
            }

            LoweredStmtKind::IndexAssignment {
                name,
                name_span,
                index,
                value,
            } => {
                self.protect_assignment_name(&name, name_span, true)?;
                let slot = self.lookup(&name).ok_or_else(|| {
                    Diagnostic::error(
                        DiagnosticCode::UndefinedName,
                        format!("undefined variable '{name}'"),
                        Some(name_span),
                    )
                })?;

                ResolvedStmtKind::IndexAssignment {
                    slot,
                    name_span,
                    index: Box::new(self.expression(*index)?),
                    value: self.expression(value)?,
                }
            }

            LoweredStmtKind::ListAction {
                name,
                name_span,
                action,
                action_span,
                argument,
            } => {
                self.protect_assignment_name(&name, name_span, true)?;
                let slot = self.lookup(&name).ok_or_else(|| {
                    Diagnostic::error(
                        DiagnosticCode::UndefinedName,
                        format!("undefined variable '{name}'"),
                        Some(name_span),
                    )
                })?;
                ResolvedStmtKind::ListAction {
                    slot,
                    name_span,
                    action,
                    action_span,
                    argument: self.expression(argument)?,
                }
            }

            LoweredStmtKind::Call(expression) => {
                ResolvedStmtKind::Call(self.expression(expression)?)
            }

            LoweredStmtKind::For {
                name,
                name_span,
                iterable,
                body,
            } => {
                let model = match self.lowered_nominal_type(&iterable) {
                    Some(Type::ModelList(schema)) => Some(schema),
                    _ => None,
                };
                let iterable = self.expression(iterable)?;
                let (slot, body) = self.iteration_block(name, name_span, body, model)?;
                ResolvedStmtKind::For {
                    slot,
                    name_span,
                    iterable,
                    body,
                }
            }

            LoweredStmtKind::If {
                branches,
                else_body,
            } => {
                let mut resolved_branches = Vec::with_capacity(branches.len());

                for (condition, body) in branches {
                    // The condition is evaluated in the enclosing scope.
                    let condition = self.expression(condition)?;
                    let body = self.block(body)?;
                    resolved_branches.push((condition, body));
                }

                ResolvedStmtKind::If {
                    branches: resolved_branches,
                    else_body: else_body.map(|body| self.block(body)).transpose()?,
                }
            }
        };

        Ok(ResolvedStmt {
            kind,
            span: statement.span,
        })
    }

    #[inline(never)]
    fn resolve_nominal_wrapper(
        &mut self,
        binding: NominalWrapperBinding<LoweredExpr>,
    ) -> Result<ResolvedStmtKind, Diagnostic> {
        self.protect_callable_name(&binding.name, binding.name_span)?;
        if binding.name == "ai" || self.lookup_binding(&binding.name).is_some() {
            return Err(Diagnostic::error(
                DiagnosticCode::NameConflict,
                "wrapper name already bound or reserved",
                Some(binding.name_span),
            ));
        }
        let kind = self.wrapper_kind(binding.kind)?;
        let init = match binding.init {
            NominalWrapperInit::None => NominalWrapperInit::None,
            NominalWrapperInit::PresentOrReturned(value) => {
                NominalWrapperInit::PresentOrReturned(self.expression(value)?)
            }
            NominalWrapperInit::Success(value) => {
                NominalWrapperInit::Success(self.expression(value)?)
            }
            NominalWrapperInit::Failure(value) => {
                NominalWrapperInit::Failure(self.expression(value)?)
            }
            NominalWrapperInit::Returned(value) => {
                NominalWrapperInit::Returned(self.expression(value)?)
            }
        };
        let slot = SlotId(self.slot_count);
        self.slot_count += 1;
        self.slot_types.insert(slot.index(), kind.ty());
        self.scopes
            .last_mut()
            .ok_or_else(|| {
                Diagnostic::error(
                    DiagnosticCode::InternalError,
                    "missing wrapper scope",
                    Some(binding.name_span),
                )
            })?
            .insert(binding.name, LocalBinding::NominalWrapper { kind, slot });
        Ok(ResolvedStmtKind::NominalWrapperBinding(Box::new(
            ResolvedNominalWrapperBinding { kind, slot, init },
        )))
    }

    #[inline(never)]
    fn resolve_wrapper_binding(
        &mut self,
        binding: WrapperBinding<LoweredExpr>,
    ) -> Result<ResolvedStmtKind, Diagnostic> {
        self.protect_callable_name(&binding.name, binding.name_span)?;
        if self.lookup_binding(&binding.name).is_some() {
            return Err(Diagnostic::error(
                DiagnosticCode::NameConflict,
                "wrapper name is already bound",
                Some(binding.name_span),
            ));
        }
        let ty = match binding.kind {
            WrapperType::Optional(ty) if binding.active == binding.payload.is_some() => ty,
            WrapperType::Result { success, failure } if binding.payload.is_some() => {
                if binding.active { success } else { failure }
            }
            _ => {
                return Err(Diagnostic::error(
                    DiagnosticCode::UnexpectedSyntax,
                    "invalid optional/result binding",
                    Some(binding.name_span),
                ));
            }
        };
        let value = binding
            .payload
            .map(|value| self.expression(value))
            .transpose()?;
        let flag = SlotId(self.slot_count);
        self.slot_count += 1;
        let payload = value.map(|value| {
            let slot = SlotId(self.slot_count);
            self.slot_count += 1;
            ResolvedWrapperPayload {
                slot,
                ty: Type::from_scalar(ty),
                value,
            }
        });
        let scope = self.scopes.last_mut().ok_or_else(|| {
            Diagnostic::error(
                DiagnosticCode::InternalError,
                "missing wrapper scope",
                Some(binding.name_span),
            )
        })?;
        scope.insert(
            binding.name,
            LocalBinding::Wrapper {
                kind: binding.kind,
                flag,
                payload: payload.as_ref().map(|value| value.slot),
                active: binding.active,
            },
        );
        Ok(ResolvedStmtKind::WrapperBinding(Box::new(
            ResolvedWrapperBinding {
                flag,
                active: binding.active,
                payload,
            },
        )))
    }

    fn resolve_model_fields(
        &mut self,
        model: &str,
        model_span: Span,
        missing_span: Span,
        fields: Vec<NamedArgument<LoweredExpr>>,
    ) -> Result<(ModelId, Vec<ResolvedModelField>), Diagnostic> {
        let schema = self.find_model(model).ok_or_else(|| {
            Diagnostic::error(
                DiagnosticCode::UndefinedName,
                format!("undefined model '{model}'"),
                Some(model_span),
            )
        })?;
        let id = schema.id();
        let mut positions = Vec::with_capacity(fields.len());
        let mut seen = vec![false; schema.fields().len()];
        // Check shape before resolving any initializer. Order of evaluation is source order.
        for field in &fields {
            let position = schema
                .fields()
                .iter()
                .position(|declared| declared.name() == field.name)
                .ok_or_else(|| {
                    Diagnostic::error(
                        DiagnosticCode::UndefinedName,
                        format!(
                            "unknown field '{}' in model '{}'",
                            field.name,
                            schema.name()
                        ),
                        Some(field.name_span),
                    )
                })?;
            if seen[position] {
                return Err(Diagnostic::error(
                    DiagnosticCode::NameConflict,
                    format!("duplicate model initializer '{}'", field.name),
                    Some(field.name_span),
                ));
            }
            seen[position] = true;
            positions.push((position, schema.fields()[position].ty()));
        }
        if let Some(missing) = seen.iter().position(|present| !present) {
            return Err(Diagnostic::error(
                DiagnosticCode::TypeMismatch,
                format!(
                    "missing initializer for field '{}'",
                    schema.fields()[missing].name()
                ),
                Some(missing_span),
            ));
        }
        let mut resolved = Vec::with_capacity(fields.len());
        for (field, (position, ty)) in fields.into_iter().zip(positions) {
            // The instance is not visible to any of its own initializers.
            let value = self.field_initializer(field.value, ty)?;
            resolved.push(ResolvedModelField {
                position,
                name_span: field.name_span,
                ty,
                value,
            });
        }
        Ok((id, resolved))
    }

    fn field_initializer(
        &mut self,
        value: LoweredExpr,
        expected: Type,
    ) -> Result<ResolvedExpr, Diagnostic> {
        let span = value.span;
        if let Some(kind @ NominalWrapper::Optional(_)) = expected.nominal_wrapper() {
            if matches!(&value.kind, LoweredExprKind::Name(name) if name == "none") {
                return Ok(ResolvedExpr {
                    kind: ResolvedExprKind::OptionalValue { kind, value: None },
                    span,
                });
            }
            if self.lowered_nominal_type(&value) == Some(expected) {
                return self.expression(value);
            }
            let payload = self.field_initializer(value, kind.success().ty())?;
            return Ok(ResolvedExpr {
                kind: ResolvedExprKind::OptionalValue {
                    kind,
                    value: Some(Box::new(payload)),
                },
                span,
            });
        }
        if let Type::ModelList(model) = expected
            && let LoweredExprKind::List(items) = value.kind
        {
            let items = items
                .into_iter()
                .map(|item| self.expression(item))
                .collect::<Result<Vec<_>, _>>()?;
            return Ok(ResolvedExpr {
                kind: ResolvedExprKind::ModelListLiteral { model, items },
                span,
            });
        }
        self.expression(value)
    }

    #[inline(never)]
    fn resolve_model_binding(
        &mut self,
        binding: ModelBinding<LoweredExpr>,
    ) -> Result<ResolvedStmtKind, Diagnostic> {
        self.protect_callable_name(&binding.name, binding.name_span)?;
        if self.lookup_binding(&binding.name).is_some() {
            return Err(Diagnostic::error(
                DiagnosticCode::NameConflict,
                "model instance name is already bound",
                Some(binding.name_span),
            ));
        }
        // 'ai' is already the contextual namespace of qualified AI commands.
        if binding.name == "ai" {
            return Err(Diagnostic::error(
                DiagnosticCode::NameConflict,
                "model instance cannot use the AI command namespace",
                Some(binding.name_span),
            ));
        }
        let (id, fields) = self.resolve_model_fields(
            &binding.model,
            binding.model_span,
            binding.name_span,
            binding.fields,
        )?;
        let slot = SlotId(self.slot_count);
        self.slot_count += 1;
        let scope = self.scopes.last_mut().ok_or_else(|| {
            Diagnostic::error(
                DiagnosticCode::InternalError,
                "missing model scope",
                Some(binding.name_span),
            )
        })?;
        self.slot_types.insert(slot.index(), Type::Model(id));
        scope.insert(binding.name, LocalBinding::Model { schema: id, slot });
        Ok(ResolvedStmtKind::ModelBinding(Box::new(
            ResolvedModelBinding {
                model: id,
                slot,
                fields,
            },
        )))
    }

    #[inline(never)]
    fn resolve_model_value_binding(
        &mut self,
        binding: ModelValueBinding<LoweredExpr>,
    ) -> Result<ResolvedStmtKind, Diagnostic> {
        self.protect_callable_name(&binding.name, binding.name_span)?;
        if binding.name == "ai" || self.lookup_binding(&binding.name).is_some() {
            return Err(Diagnostic::error(
                DiagnosticCode::NameConflict,
                "model binding name is already bound or reserved",
                Some(binding.name_span),
            ));
        }
        let model = self
            .find_model(&binding.model)
            .ok_or_else(|| {
                Diagnostic::error(
                    DiagnosticCode::UndefinedName,
                    format!("undefined model '{}'", binding.model),
                    Some(binding.model_span),
                )
            })?
            .id();
        let value = self.expression(binding.value)?;
        let supported = matches!(
            &value.kind,
            ResolvedExprKind::FunctionCall { .. }
                | ResolvedExprKind::WrapperAccess(_)
                | ResolvedExprKind::Variable(_)
                | ResolvedExprKind::ModelField(_)
                | ResolvedExprKind::Index { .. }
        );
        if !supported {
            return Err(Diagnostic::error(
                DiagnosticCode::UnsupportedFeature,
                "model binding with '=' requires a function or an existing value of the exact type",
                Some(value.span),
            ));
        }
        let slot = SlotId(self.slot_count);
        self.slot_count += 1;
        let scope = self.scopes.last_mut().ok_or_else(|| {
            Diagnostic::error(
                DiagnosticCode::InternalError,
                "missing model scope",
                Some(binding.name_span),
            )
        })?;
        let local = if binding.list {
            LocalBinding::ModelList {
                schema: model,
                slot,
            }
        } else {
            LocalBinding::Model {
                schema: model,
                slot,
            }
        };
        self.slot_types.insert(
            slot.index(),
            if binding.list {
                Type::ModelList(model)
            } else {
                Type::Model(model)
            },
        );
        scope.insert(binding.name, local);
        Ok(ResolvedStmtKind::ModelValueBinding(Box::new(
            ResolvedModelValueBinding {
                list: binding.list,
                model,
                slot,
                value,
            },
        )))
    }

    #[inline(never)]
    fn resolve_model_list_binding(
        &mut self,
        binding: ModelListBinding<LoweredExpr>,
    ) -> Result<ResolvedStmtKind, Diagnostic> {
        self.protect_callable_name(&binding.name, binding.name_span)?;
        if binding.name == "ai" || self.lookup_binding(&binding.name).is_some() {
            return Err(Diagnostic::error(
                DiagnosticCode::NameConflict,
                "model list name is already bound or reserved",
                Some(binding.name_span),
            ));
        }
        let model = self
            .find_model(&binding.model)
            .ok_or_else(|| {
                Diagnostic::error(
                    DiagnosticCode::UndefinedName,
                    format!("undefined model '{}'", binding.model),
                    Some(binding.model_span),
                )
            })?
            .id();
        // Resolve all elements before introducing the new binding.
        let items = binding
            .items
            .into_iter()
            .map(|item| self.expression(item))
            .collect::<Result<Vec<_>, _>>()?;
        let slot = SlotId(self.slot_count);
        self.slot_count += 1;
        let scope = self.scopes.last_mut().ok_or_else(|| {
            Diagnostic::error(
                DiagnosticCode::InternalError,
                "missing model list scope",
                Some(binding.name_span),
            )
        })?;
        self.slot_types.insert(slot.index(), Type::ModelList(model));
        scope.insert(
            binding.name,
            LocalBinding::ModelList {
                schema: model,
                slot,
            },
        );
        Ok(ResolvedStmtKind::ModelListBinding(Box::new(
            ResolvedModelListBinding { model, slot, items },
        )))
    }

    #[inline(never)]
    fn resolve_model_field(
        &mut self,
        access: ModelFieldAccess<LoweredExpr>,
    ) -> Result<ResolvedExprKind, Diagnostic> {
        let target_span = access.target.span;
        let target = self.expression(*access.target)?;
        let Some(Type::Model(model)) = self.resolved_nominal_type(&target) else {
            return Err(Diagnostic::error(
                DiagnosticCode::UndefinedName,
                "field access requires a visible model value",
                Some(target_span),
            ));
        };
        let schema = self.models.get(model).ok_or_else(|| {
            Diagnostic::error(
                DiagnosticCode::InternalError,
                "missing model schema",
                Some(target_span),
            )
        })?;
        let position = schema
            .fields()
            .iter()
            .position(|field| field.name() == access.field)
            .ok_or_else(|| {
                Diagnostic::error(
                    DiagnosticCode::UndefinedName,
                    format!(
                        "unknown field '{}' in model '{}'",
                        access.field,
                        schema.name()
                    ),
                    Some(access.field_span),
                )
            })?;
        Ok(ResolvedExprKind::ModelField(Box::new(ModelProjection {
            target: Box::new(target),
            model: schema.id(),
            position,
            ty: schema.fields()[position].ty(),
        })))
    }

    #[inline(never)]
    fn resolve_inspection(
        &mut self,
        path: LoweredExpr,
        separator: Option<&LoweredExpr>,
        sheet: Option<&LoweredExpr>,
        span: Span,
    ) -> Result<ResolvedExprKind, Diagnostic> {
        if self.in_function {
            return Err(Diagnostic::error(
                DiagnosticCode::UnsupportedFeature,
                "document inspection inside functions is not supported yet",
                Some(span),
            ));
        }
        let spec = crate::checker::check_inspection_options(separator, sheet, span)?;
        let path = Box::new(self.expression(path)?);
        if self.first_inspection_span.is_none() {
            self.first_inspection_span = Some(span);
        }
        Ok(ResolvedExprKind::Inspect {
            path,
            spec: Box::new(spec),
        })
    }

    // Non-scalar work must not reserve locals in every recursive arithmetic
    // expression frame in debug builds.
    #[inline(never)]
    fn resolve_table_read(
        &mut self,
        path: LoweredExpr,
        separator: Option<&LoweredExpr>,
        sheet: Option<&LoweredExpr>,
        columns: &[ColumnDecl],
        span: Span,
    ) -> Result<ResolvedExprKind, Diagnostic> {
        if self.in_function {
            return Err(Diagnostic::error(
                DiagnosticCode::UnsupportedFeature,
                "table declarations inside functions are not supported yet",
                Some(span),
            ));
        }
        let sheet = sheet.map(crate::checker::check_sheet_literal).transpose()?;
        let explicit_separator = separator.is_some();
        let (schema, separator) = crate::checker::check_table_columns(columns, separator, span)?;
        let separator = explicit_separator.then_some(separator);
        let path = Box::new(self.expression(path)?);
        let index = if let Some(index) = self.table_schemas.iter().position(|item| item == &schema)
        {
            index
        } else {
            if self.table_schemas.len() >= MAX_SCHEMAS {
                return Err(Diagnostic::error(
                    DiagnosticCode::TypeMismatch,
                    "distinct table schema limit exceeded",
                    Some(span),
                ));
            }
            let index = self.table_schemas.len();
            self.table_schemas.push(schema);
            index
        };
        let id = SchemaId::from_index(index).ok_or_else(|| {
            Diagnostic::error(
                DiagnosticCode::InternalError,
                "table schema index overflow",
                Some(span),
            )
        })?;
        if self.first_table_span.is_none() {
            self.first_table_span = Some(span);
        }
        Ok(if let Some(sheet) = sheet {
            ResolvedExprKind::TableReadXlsx {
                schema: id,
                sheet,
                path,
            }
        } else {
            ResolvedExprKind::TableRead {
                schema: id,
                separator,
                path,
            }
        })
    }

    #[inline(never)]
    fn resolve_table_filter(
        &self,
        table: &str,
        table_span: Span,
        predicate: LoweredExpr,
        span: Span,
    ) -> Result<ResolvedExprKind, Diagnostic> {
        if self.in_function {
            return Err(Diagnostic::error(
                DiagnosticCode::UnsupportedFeature,
                "table filtering inside functions is not supported yet",
                Some(span),
            ));
        }
        let table = self.lookup(table).ok_or_else(|| {
            Diagnostic::error(
                DiagnosticCode::UndefinedName,
                "undefined table binding",
                Some(table_span),
            )
        })?;
        let predicate = crate::checker::resolve_table_equality(predicate)?;
        Ok(ResolvedExprKind::Filter(Box::new(ResolvedTableFilter {
            table,
            table_span,
            predicate,
        })))
    }

    #[inline(never)]
    fn resolve_classify(
        &self,
        first: LoweredExpr,
        options: Vec<NamedArgument<LoweredExpr>>,
        span: Span,
    ) -> Result<ResolvedExprKind, Diagnostic> {
        if self.in_function {
            return Err(Diagnostic::error(
                DiagnosticCode::UnsupportedFeature,
                "ai.classify inside functions is not supported yet",
                Some(span),
            ));
        }
        let LoweredExprKind::Name(name) = first.kind else {
            return Err(Diagnostic::error(
                DiagnosticCode::TypeMismatch,
                "ai.classify requires a table binding",
                Some(first.span),
            ));
        };
        let table = self.lookup(&name).ok_or_else(|| {
            Diagnostic::error(
                DiagnosticCode::UndefinedName,
                "undefined AI input table binding",
                Some(first.span),
            )
        })?;
        let static_options = crate::ai::parse_options(options, span)?;
        Ok(ResolvedExprKind::Classify(Box::new(ResolvedClassify {
            table,
            table_span: first.span,
            options: static_options.options,
            column_span: static_options.column_span,
            output_span: static_options.output_span,
        })))
    }

    #[inline(never)]
    fn resolve_named_call(
        &mut self,
        callee: String,
        first: LoweredExpr,
        options: Vec<NamedArgument<LoweredExpr>>,
        span: Span,
    ) -> Result<ResolvedExprKind, Diagnostic> {
        if callee == crate::ai::CLASSIFY.name {
            return self.resolve_classify(first, options, span);
        }
        let builtin = Builtin::lookup(&callee).ok_or_else(|| {
            let (code, message) =
                if self.functions.contains_key(&callee) || self.lookup(&callee).is_some() {
                    (
                        DiagnosticCode::InvalidSignature,
                        "named command options require a supported builtin",
                    )
                } else {
                    (
                        DiagnosticCode::UndefinedName,
                        "undefined callable in named command",
                    )
                };
            Diagnostic::error(code, message, Some(span))
        })?;
        let spec = builtin.spec();
        if spec.command_options.is_empty() || options.len() != spec.command_options.len() {
            return Err(Diagnostic::error(
                DiagnosticCode::InvalidSignature,
                format!("invalid named options for '{}'", spec.name),
                Some(span),
            ));
        }
        for (option, expected) in options.iter().zip(spec.command_options) {
            if option.name != *expected {
                return Err(Diagnostic::error(
                    DiagnosticCode::InvalidSignature,
                    format!("expected command option '{expected}:'"),
                    Some(option.name_span),
                ));
            }
        }
        let mut args = Vec::with_capacity(1 + options.len());
        args.push(self.expression(first)?);
        for option in options {
            args.push(self.expression(option.value)?);
        }
        Ok(ResolvedExprKind::Call {
            callee: builtin,
            args,
        })
    }

    #[inline(never)]
    fn resolve_call(
        &mut self,
        callee: String,
        args: Vec<LoweredExpr>,
        span: Span,
    ) -> Result<ResolvedExprKind, Diagnostic> {
        // Inspection names are contextual, not global reserved builtins.
        if matches!(callee.as_str(), "has" | "is_ok" | "value" | "error")
            && args.len() == 1
            && let Some(kind) = self
                .lowered_nominal_type(&args[0])
                .and_then(Type::nominal_wrapper)
        {
            let (inspection, ty) = match (callee.as_str(), kind) {
                ("has", NominalWrapper::Optional(_)) | ("is_ok", NominalWrapper::Result { .. }) => {
                    (WrapperInspection::Active, Type::Bool)
                }
                ("value", _) => (WrapperInspection::Success, kind.success().ty()),
                ("error", NominalWrapper::Result { failure, .. }) => {
                    (WrapperInspection::Failure, failure.ty())
                }
                _ => {
                    return Err(Diagnostic::error(
                        DiagnosticCode::TypeMismatch,
                        "inspection does not match optional/result kind",
                        Some(span),
                    ));
                }
            };
            let target = self.expression(args.into_iter().next().ok_or_else(|| {
                Diagnostic::error(
                    DiagnosticCode::InternalError,
                    "missing wrapper inspection argument",
                    Some(span),
                )
            })?)?;
            return Ok(ResolvedExprKind::WrapperAccess(Box::new(WrapperAccess {
                target: Box::new(target),
                kind,
                inspection,
                ty,
            })));
        }
        if matches!(callee.as_str(), "has" | "is_ok" | "value" | "error")
            && let [argument] = args.as_slice()
            && let LoweredExprKind::Name(name) = &argument.kind
            && let Some(LocalBinding::Wrapper {
                kind,
                flag,
                payload,
                active,
            }) = self.lookup_binding(name)
        {
            let ty = match (callee.as_str(), kind) {
                ("has", WrapperType::Optional(_)) | ("is_ok", WrapperType::Result { .. }) => {
                    return Ok(ResolvedExprKind::Variable(*flag));
                }
                ("value", WrapperType::Optional(ty)) => *ty,
                ("value", WrapperType::Result { success, .. }) => *success,
                ("error", WrapperType::Result { failure, .. }) => *failure,
                _ => {
                    return Err(Diagnostic::error(
                        DiagnosticCode::TypeMismatch,
                        "inspection does not match optional/result kind",
                        Some(span),
                    ));
                }
            };
            let expected = callee != "error";
            return Ok(ResolvedExprKind::GuardedSlot(Box::new(GuardedSlot {
                flag: *flag,
                expected,
                payload: if expected == *active { *payload } else { None },
                ty: Type::from_scalar(ty),
            })));
        }
        if let Some((_, action)) = callee.rsplit_once('.')
            && matches!(action, "add" | "remove")
        {
            return Err(Diagnostic::error(
                DiagnosticCode::UnsupportedFeature,
                format!("list action '{action}' is only allowed as a complete statement"),
                Some(span),
            ));
        }
        let builtin = Builtin::lookup(&callee);
        let function = self.functions.get(&callee).copied();
        if builtin.is_none() && function.is_none() {
            let diagnostic =
                if self.lookup_binding(&callee).is_some() || self.find_model(&callee).is_some() {
                    Diagnostic::error(
                        DiagnosticCode::InvalidSignature,
                        format!("'{callee}' is not callable"),
                        Some(span),
                    )
                } else {
                    Diagnostic::error(
                        DiagnosticCode::UndefinedName,
                        format!("undefined function '{callee}'"),
                        Some(span),
                    )
                };
            return Err(diagnostic);
        }

        let args = args
            .into_iter()
            .map(|argument| self.expression(argument))
            .collect::<Result<Vec<_>, _>>()?;

        Ok(if let Some(callee) = builtin {
            ResolvedExprKind::Call { callee, args }
        } else if let Some(callee) = function {
            if self.in_function {
                self.calls.push((callee, span));
            }
            ResolvedExprKind::FunctionCall { callee, args }
        } else {
            return Err(Diagnostic::error(
                DiagnosticCode::InternalError,
                "missing resolved callable",
                Some(span),
            ));
        })
    }

    // The resolver must not use a native stack frame for every node in
    // the left/target spine. Resolve children in the original order so
    // name diagnostics, call edges and spans are unchanged.
    fn expression(&mut self, mut expression: LoweredExpr) -> Result<ResolvedExpr, Diagnostic> {
        enum Pending {
            Binary(BinaryOp, Box<LoweredExpr>, Span),
            Index(Box<LoweredExpr>, Span),
            Unary(UnaryOp, Span),
        }

        let mut pending = Vec::new();
        let mut resolved = loop {
            let LoweredExpr { kind, span } = expression;
            let kind = match kind {
                LoweredExprKind::Binary { op, left, right } => {
                    pending.push(Pending::Binary(op, right, span));
                    expression = *left;
                    continue;
                }
                LoweredExprKind::Index { target, index } => {
                    pending.push(Pending::Index(index, span));
                    expression = *target;
                    continue;
                }
                LoweredExprKind::Unary { op, operand } => {
                    pending.push(Pending::Unary(op, span));
                    expression = *operand;
                    continue;
                }
                LoweredExprKind::Inspect {
                    path,
                    separator,
                    sheet,
                } => {
                    self.resolve_inspection(*path, separator.as_deref(), sheet.as_deref(), span)?
                }
                LoweredExprKind::ShowDocument {
                    name,
                    name_span,
                    view,
                } => {
                    let slot = self.lookup(&name).ok_or_else(|| {
                        Diagnostic::error(
                            DiagnosticCode::UndefinedName,
                            "undefined document binding",
                            Some(name_span),
                        )
                    })?;
                    ResolvedExprKind::ShowDocument {
                        slot,
                        name_span: Box::new(name_span),
                        view,
                    }
                }
                LoweredExprKind::TableRead {
                    path,
                    separator,
                    columns,
                } => self.resolve_table_read(*path, separator.as_deref(), None, &columns, span)?,
                LoweredExprKind::TableReadXlsx {
                    path,
                    sheet,
                    columns,
                } => self.resolve_table_read(*path, None, Some(&sheet), &columns, span)?,
                LoweredExprKind::Filter {
                    table,
                    table_span,
                    predicate,
                } => self.resolve_table_filter(&table, table_span, *predicate, span)?,
                LoweredExprKind::Integer(value) => ResolvedExprKind::Integer(value),
                LoweredExprKind::Float(value) => ResolvedExprKind::Float(value),

                LoweredExprKind::Text(value) => ResolvedExprKind::Text(value),

                LoweredExprKind::Interpolated(parts) => {
                    let mut resolved = Vec::with_capacity(parts.len());
                    for part in parts {
                        resolved.push(match part {
                            TextPart::Literal(value) => TextPart::Literal(value),
                            TextPart::Value(expression) => {
                                TextPart::Value(self.expression(expression)?)
                            }
                        });
                    }
                    ResolvedExprKind::Interpolated(resolved)
                }

                LoweredExprKind::Bool(value) => ResolvedExprKind::Bool(value),

                LoweredExprKind::List(items) => ResolvedExprKind::List(
                    items
                        .into_iter()
                        .map(|item| self.expression(item))
                        .collect::<Result<Vec<_>, _>>()?,
                ),

                LoweredExprKind::ModelField(access) => self.resolve_model_field(*access)?,
                LoweredExprKind::ModelConstruction(construction) => {
                    let (model, fields) = self.resolve_model_fields(
                        &construction.model,
                        construction.model_span,
                        construction.model_span,
                        construction.fields,
                    )?;
                    ResolvedExprKind::ModelConstruction(Box::new(ResolvedModelConstruction {
                        model,
                        fields,
                    }))
                }
                LoweredExprKind::Name(name) => {
                    if matches!(
                        self.lookup_binding(&name),
                        Some(LocalBinding::Wrapper { .. })
                    ) {
                        return Err(Diagnostic::error(
                            DiagnosticCode::UnsupportedFeature,
                            "use an optional/result inspection; whole wrapper values are not yet supported",
                            Some(span),
                        ));
                    }
                    // Do not return early: the pending operator spine must still
                    // be built for model values and model lists.
                    if self.functions.contains_key(&name) {
                        return Err(Diagnostic::error(
                            DiagnosticCode::InvalidSignature,
                            format!("function '{name}' must be called; functions are not values"),
                            Some(span),
                        ));
                    }
                    let slot = match self.lookup_binding(&name) {
                        Some(
                            LocalBinding::Value(slot)
                            | LocalBinding::Model { slot, .. }
                            | LocalBinding::IterationModel { slot, .. }
                            | LocalBinding::ModelList { slot, .. }
                            | LocalBinding::NominalWrapper { slot, .. },
                        ) => *slot,
                        _ => {
                            return Err(Diagnostic::error(
                                DiagnosticCode::UndefinedName,
                                format!("undefined variable '{name}'"),
                                Some(span),
                            ));
                        }
                    };

                    ResolvedExprKind::Variable(slot)
                }

                LoweredExprKind::NamedCommand {
                    callee,
                    first,
                    options,
                } => self.resolve_named_call(callee, *first, options, span)?,
                LoweredExprKind::Call { callee, args } => self.resolve_call(callee, args, span)?,
            };
            break ResolvedExpr { kind, span };
        };

        while let Some(operation) = pending.pop() {
            let (kind, span) = match operation {
                Pending::Binary(op, right, span) => (
                    ResolvedExprKind::Binary {
                        op,
                        left: Box::new(resolved),
                        right: Box::new(self.expression(*right)?),
                    },
                    span,
                ),
                Pending::Index(index, span) => (
                    ResolvedExprKind::Index {
                        target: Box::new(resolved),
                        index: Box::new(self.expression(*index)?),
                    },
                    span,
                ),
                Pending::Unary(op, span) => (
                    ResolvedExprKind::Unary {
                        op,
                        operand: Box::new(resolved),
                    },
                    span,
                ),
            };
            resolved = ResolvedExpr { kind, span };
        }

        Ok(resolved)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::lower::lower_program;
    use crate::parser::parse_program;
    use crate::source::{FileId, SourceFile};

    fn resolve(text: &str) -> Result<ResolvedProgram, Diagnostic> {
        let source = SourceFile::from_bytes(
            FileId::new(1),
            "test.abs".to_string(),
            text.as_bytes().to_vec(),
        )
        .unwrap();

        let program = parse_program(&source)?;

        resolve_program(lower_program(program))
    }

    #[test]
    fn resolves_deep_left_chains_in_original_diagnostic_order() {
        let text = format!("x = missing_left{} + missing_right", " + 1".repeat(126));
        let error = resolve(&text).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::UndefinedName);
        assert_eq!(error.message, "undefined variable 'missing_left'");
        let span = error.primary_span.unwrap();
        assert_eq!(&text[span.start_byte()..span.end_byte()], "missing_left");

        let error = resolve("x = missing_target[missing_index]").unwrap_err();
        assert_eq!(error.code, DiagnosticCode::UndefinedName);
        assert_eq!(error.message, "undefined variable 'missing_target'");
    }

    #[test]
    fn assigns_slots_in_program_order() {
        let program = resolve("x = 10\ny = x + 5\nshow y").unwrap();

        assert_eq!(program.slot_count, 2);

        let ResolvedStmtKind::Assignment { slot, action, .. } = &program.statements[0].kind else {
            panic!("expected assignment");
        };

        assert_eq!(*slot, SlotId(0));
        assert_eq!(*action, AssignmentKind::Create);

        let ResolvedStmtKind::Assignment {
            slot,
            action,
            value,
            ..
        } = &program.statements[1].kind
        else {
            panic!("expected assignment");
        };

        assert_eq!(*slot, SlotId(1));
        assert_eq!(*action, AssignmentKind::Create);

        let ResolvedExprKind::Binary { left, .. } = &value.kind else {
            panic!("expected binary expression");
        };

        assert_eq!(left.kind, ResolvedExprKind::Variable(SlotId(0)));

        let ResolvedStmtKind::Call(call) = &program.statements[2].kind else {
            panic!("expected call");
        };

        let ResolvedExprKind::Call { callee, args } = &call.kind else {
            panic!("expected builtin call");
        };

        assert_eq!(*callee, Builtin::Show);

        assert_eq!(args[0].kind, ResolvedExprKind::Variable(SlotId(1)));
    }

    #[test]
    fn reuses_slot_when_updating_variable() {
        let program = resolve("total = 10\ntotal = total + 5\nshow total").unwrap();

        assert_eq!(program.slot_count, 1);

        let ResolvedStmtKind::Assignment {
            slot,
            action,
            value,
            ..
        } = &program.statements[1].kind
        else {
            panic!("expected assignment");
        };

        assert_eq!(*slot, SlotId(0));
        assert_eq!(*action, AssignmentKind::Update);

        let ResolvedExprKind::Binary { left, .. } = &value.kind else {
            panic!("expected binary expression");
        };

        assert_eq!(left.kind, ResolvedExprKind::Variable(SlotId(0)));
    }

    #[test]
    fn rejects_initial_self_reference() {
        let error = resolve("x = x + 1").unwrap_err();

        assert_eq!(error.code, DiagnosticCode::UndefinedName);
    }

    #[test]
    fn rejects_forward_variable_reference() {
        let error = resolve("show x\nx = 10").unwrap_err();

        assert_eq!(error.code, DiagnosticCode::UndefinedName);
    }

    #[test]
    fn protects_builtin_names() {
        let error = resolve("show = 10").unwrap_err();

        assert_eq!(error.code, DiagnosticCode::NameConflict);
    }

    #[test]
    fn rejects_unknown_function() {
        let error = resolve("custom(1)").unwrap_err();

        assert_eq!(error.code, DiagnosticCode::UndefinedName);
    }

    #[test]
    fn rejects_variable_as_callable() {
        let error = resolve("x = 10\nx(1)").unwrap_err();

        assert_eq!(error.code, DiagnosticCode::InvalidSignature);
    }

    #[test]
    fn defers_types_and_arity_to_checker() {
        assert!(resolve("show()\nshow(1, 2)\nx = \"10\" + 5").is_ok());
    }

    #[test]
    fn resolves_outer_updates_and_unique_branch_slots() {
        let program = resolve(
            "total = 10\nif (true):\n    total = total + 5\n    local = 1\nelse:\n    local = \"outro\"\nafter = 3",
        )
        .unwrap();

        assert_eq!(program.slot_count, 4);

        let ResolvedStmtKind::If {
            branches,
            else_body,
        } = &program.statements[1].kind
        else {
            panic!("expected conditional");
        };

        assert!(matches!(
            &branches[0].1[0].kind,
            ResolvedStmtKind::Assignment {
                slot: SlotId(0),
                action: AssignmentKind::Update,
                ..
            }
        ));

        assert!(matches!(
            &branches[0].1[1].kind,
            ResolvedStmtKind::Assignment {
                slot: SlotId(1),
                action: AssignmentKind::Create,
                ..
            }
        ));

        assert!(matches!(
            &else_body.as_ref().unwrap()[0].kind,
            ResolvedStmtKind::Assignment {
                slot: SlotId(2),
                action: AssignmentKind::Create,
                ..
            }
        ));

        assert!(matches!(
            &program.statements[2].kind,
            ResolvedStmtKind::Assignment {
                slot: SlotId(3),
                action: AssignmentKind::Create,
                ..
            }
        ));
    }

    #[test]
    fn rejects_names_outside_their_branch() {
        for text in [
            "if (true):\n    x = 1\nshow x",
            "if (true):\n    x = 1\nelse:\n    show x",
            "if (true):\n    x = true\nelse if (x):\n    show 1",
            "if (true):\n    x = 1\nelse:\n    x = 2\nshow x",
            "if (true):\n    if (true):\n        x = 1\n    show x",
        ] {
            let error = resolve(text).unwrap_err();
            assert_eq!(error.code, DiagnosticCode::UndefinedName, "{text}");
        }
    }

    #[test]
    fn allows_nested_access_and_rejects_undefined_names_in_unselected_branches() {
        assert!(
            resolve("if (true):\n    x = 1\n    if (true):\n        x = x + 1\n    show x").is_ok()
        );
        let error = resolve("if (false):\n    show unknown\nelse:\n    show 1").unwrap_err();
        assert_eq!(error.code, DiagnosticCode::UndefinedName);
    }

    #[test]
    fn protects_builtin_names_in_blocks() {
        let error = resolve("if (false):\n    show = 10").unwrap_err();
        assert_eq!(error.code, DiagnosticCode::NameConflict);
    }

    #[test]
    fn resolves_iteration_bindings_and_protects_names() {
        assert!(resolve("soma = 0\nfor n in [1, 2]:\n    soma = soma + n\nshow soma").is_ok());
        assert!(resolve("for n in [1]:\n    show n\nfor n in [2]:\n    show n").is_ok());
        for text in [
            "n = 1\nfor n in [2]:\n    show n",
            "for len in [1]:\n    show len",
            "for n in [1]:\n    for n in [2]:\n        show n",
            "len = 10",
        ] {
            let error = resolve(text).unwrap_err();
            assert_eq!(error.code, DiagnosticCode::NameConflict, "{text}");
        }
    }

    #[test]
    fn iteration_names_and_body_locals_do_not_escape() {
        for text in [
            "for n in [n]:\n    show n",
            "for n in [1]:\n    show n\nshow n",
            "for n in [1]:\n    x = n\nshow x",
        ] {
            let error = resolve(text).unwrap_err();
            assert_eq!(error.code, DiagnosticCode::UndefinedName, "{text}");
        }
        assert!(resolve("for n in [1]:\n    show n\nn = 2\nshow n").is_ok());
    }

    #[test]
    fn resolves_interpolated_variable_to_existing_slot() {
        let program = resolve("nome = \"Gabriel\"\nshow \"Olá {nome}\"").unwrap();
        let ResolvedStmtKind::Call(call) = &program.statements[1].kind else {
            panic!("expected call");
        };
        let ResolvedExprKind::Call { args, .. } = &call.kind else {
            panic!("expected call expression");
        };
        let ResolvedExprKind::Interpolated(parts) = &args[0].kind else {
            panic!("expected interpolated text");
        };
        let TextPart::Value(name) = &parts[1] else {
            panic!("expected variable");
        };
        assert_eq!(name.kind, ResolvedExprKind::Variable(SlotId(0)));
    }

    #[test]
    fn rejects_undefined_interpolation_names_even_in_unreachable_code() {
        for text in [
            "show \"{ausente}\"",
            "if false:\n    show \"{ausente}\"",
            "if true:\n    ausente = 10\nshow \"{ausente}\"",
        ] {
            let error = resolve(text).unwrap_err();
            assert_eq!(error.code, DiagnosticCode::UndefinedName);
            let span = error.primary_span.unwrap();
            assert_eq!(&text[span.start_byte()..span.end_byte()], "ausente");
        }
    }

    #[test]
    fn resolves_indexed_assignment_without_creating_slots() {
        let program =
            resolve("numeros = [1, 2]\ni = 0\nif true:\n    numeros[i] = numeros[1]").unwrap();
        assert_eq!(program.slot_count, 2);
        let ResolvedStmtKind::If { branches, .. } = &program.statements[2].kind else {
            panic!("expected conditional");
        };
        let ResolvedStmtKind::IndexAssignment {
            slot, index, value, ..
        } = &branches[0].1[0].kind
        else {
            panic!("expected indexed assignment");
        };
        assert_eq!(*slot, SlotId(0));
        assert_eq!(index.kind, ResolvedExprKind::Variable(SlotId(1)));
        let ResolvedExprKind::Index { target, .. } = &value.kind else {
            panic!("expected indexed expression");
        };
        assert_eq!(target.kind, ResolvedExprKind::Variable(SlotId(0)));
    }

    #[test]
    fn rejects_undefined_index_targets_and_expressions() {
        for text in [
            "numeros[0] = 1",
            "show numeros[0]",
            "numeros = [1]\nshow numeros[i]",
            "numeros = [1]\nnumeros[i] = 2",
            "numeros = [1]\nnumeros[0] = ausente",
            "if true:\n    numeros = [1]\nnumeros[0] = 2",
        ] {
            assert_eq!(
                resolve(text).unwrap_err().code,
                DiagnosticCode::UndefinedName,
                "{text}"
            );
        }
        assert_eq!(
            resolve("show[0] = 1").unwrap_err().code,
            DiagnosticCode::NameConflict
        );
    }

    #[test]
    fn resolves_independent_function_frames_and_parameter_slots() {
        let program = resolve(
            "a = 10\nfn simples(a, b):\n    local = a * b\n    return local\nfn avancada(int a, int b) -> int:\n    local = a + b\n    local\nresultado = simples(a, 2)\nshow avancada(resultado, 3)",
        ).unwrap();
        assert_eq!(program.slot_count, 2);
        assert_eq!(program.statements.len(), 3);
        assert_eq!(program.functions.len(), 2);
        assert_eq!(program.function_order, vec![FunctionId(0), FunctionId(1)]);

        for (id, function) in program.functions.iter().enumerate() {
            assert_eq!(function.id, FunctionId(id));
            assert_eq!(function.parameters.len(), 2);
            assert_eq!(function.parameters[0].slot, SlotId(0));
            assert_eq!(function.parameters[1].slot, SlotId(1));
            assert_eq!(function.slot_count, 3);
            let ResolvedStmtKind::Assignment {
                slot,
                action,
                value,
                ..
            } = &function.body[0].kind
            else {
                panic!("expected assignment");
            };
            assert_eq!(*slot, SlotId(2));
            assert_eq!(*action, AssignmentKind::Create);
            let ResolvedExprKind::Binary { left, right, .. } = &value.kind else {
                panic!("expected binary expression");
            };
            assert_eq!(left.kind, ResolvedExprKind::Variable(SlotId(0)));
            assert_eq!(right.kind, ResolvedExprKind::Variable(SlotId(1)));
            let ResolvedStmtKind::Return(Some(value)) = &function.body[1].kind else {
                panic!("expected return");
            };
            assert_eq!(value.kind, ResolvedExprKind::Variable(SlotId(2)));
        }

        assert_eq!(program.functions[0].parameters[0].annotation, None);
        assert_eq!(
            program.functions[1].parameters[0].annotation,
            Some(Type::Int)
        );
        assert_eq!(program.functions[1].return_type, Some(Type::Int));

        let ResolvedStmtKind::Assignment { value, .. } = &program.statements[1].kind else {
            panic!("expected assignment");
        };
        let ResolvedExprKind::FunctionCall { callee, args } = &value.kind else {
            panic!("expected function call");
        };
        assert_eq!(*callee, FunctionId(0));
        assert_eq!(args[0].kind, ResolvedExprKind::Variable(SlotId(0)));

        let ResolvedStmtKind::Call(call) = &program.statements[2].kind else {
            panic!("expected call");
        };
        let ResolvedExprKind::Call { callee, args } = &call.kind else {
            panic!("expected builtin show");
        };
        assert_eq!(*callee, Builtin::Show);
        let ResolvedExprKind::FunctionCall { callee, args } = &args[0].kind else {
            panic!("expected nested function call");
        };
        assert_eq!(*callee, FunctionId(1));
        assert_eq!(args[0].kind, ResolvedExprKind::Variable(SlotId(1)));
    }

    #[test]
    fn resolves_forward_calls_and_orders_callees_before_callers() {
        let program = resolve(
            "show primeiro(2)\nfn primeiro(n):\n    return ultimo(n) + ultimo(n)\nfn ultimo(n):\n    return n * 2",
        ).unwrap();
        assert_eq!(program.functions.len(), 2);
        assert_eq!(program.function_order, vec![FunctionId(1), FunctionId(0)]);
        let ResolvedStmtKind::Return(Some(value)) = &program.functions[0].body[0].kind else {
            panic!("expected return");
        };
        let ResolvedExprKind::Binary { left, right, .. } = &value.kind else {
            panic!("expected addition");
        };
        for expression in [left, right] {
            let ResolvedExprKind::FunctionCall { callee, .. } = &expression.kind else {
                panic!("expected call");
            };
            assert_eq!(*callee, FunctionId(1));
        }
    }

    #[test]
    fn resolves_nested_block_returns_and_parameter_updates() {
        let program = resolve("fn alterar(n):\n    if true:\n        n = n + 1\n        local = n\n        return local\n    return n").unwrap();
        let function = &program.functions[0];
        assert_eq!(function.slot_count, 2);
        let ResolvedStmtKind::If { branches, .. } = &function.body[0].kind else {
            panic!("expected if");
        };
        assert!(matches!(
            &branches[0].1[0].kind,
            ResolvedStmtKind::Assignment {
                slot: SlotId(0),
                action: AssignmentKind::Update,
                ..
            }
        ));
        assert!(matches!(
            &branches[0].1[1].kind,
            ResolvedStmtKind::Assignment {
                slot: SlotId(1),
                action: AssignmentKind::Create,
                ..
            }
        ));
        let ResolvedStmtKind::Return(Some(value)) = &branches[0].1[2].kind else {
            panic!("expected return");
        };
        assert_eq!(value.kind, ResolvedExprKind::Variable(SlotId(1)));
    }

    #[test]
    fn resolves_unit_return_and_parameters_inside_interpolation() {
        let program =
            resolve("fn cumprimentar(nome):\n    show \"Oi {nome}\"\n    return").unwrap();
        let function = &program.functions[0];
        assert_eq!(function.slot_count, 1);
        let ResolvedStmtKind::Call(call) = &function.body[0].kind else {
            panic!("expected call");
        };
        let ResolvedExprKind::Call { args, .. } = &call.kind else {
            panic!("expected builtin call");
        };
        let ResolvedExprKind::Interpolated(parts) = &args[0].kind else {
            panic!("expected interpolation");
        };
        let TextPart::Value(value) = &parts[1] else {
            panic!("expected variable");
        };
        assert_eq!(value.kind, ResolvedExprKind::Variable(SlotId(0)));
        assert!(matches!(
            &function.body[1].kind,
            ResolvedStmtKind::Return(None)
        ));
    }

    #[test]
    fn rejects_function_name_conflicts_in_declarations_bindings_and_iterations() {
        for source in [
            "fn show():\n    return 1",
            "fn f():\n    return 1\nfn f():\n    return 2",
            "f = 1\nfn f():\n    return 2",
            "fn f():\n    return 1\nf = 2",
            "fn f():\n    return 1\nif true:\n    f = 2",
            "fn f():\n    return 1\nfor f in [1]:\n    show f",
            "fn f():\n    return 1\nf[0] = 2",
            "fn f():\n    return 1\nfn g():\n    f = 1\n    return f",
        ] {
            let error = resolve(source).unwrap_err();
            assert_eq!(error.code, DiagnosticCode::NameConflict, "{source}");
            assert!(error.primary_span.is_some());
        }
    }

    #[test]
    fn rejects_duplicate_parameters_and_callable_parameter_names() {
        for source in [
            "fn f(a, a):\n    return a",
            "fn f(int a, text a) -> int:\n    1",
            "fn f(show):\n    return show",
            "fn f(f):\n    return f",
            "fn f(g):\n    return g\nfn g():\n    return 1",
        ] {
            assert_eq!(
                resolve(source).unwrap_err().code,
                DiagnosticCode::NameConflict,
                "{source}"
            );
        }
    }

    #[test]
    fn rejects_global_captures_and_locals_escaping_function_frames() {
        for source in [
            "global = 7\nfn f():\n    return global",
            "fn f():\n    return global\nglobal = 7",
            "fn f(n):\n    return n\nshow n",
            "fn f():\n    local = 1\n    return local\nfn g():\n    return local",
            "fn f():\n    if true:\n        tmp = 1\n    return tmp",
        ] {
            assert_eq!(
                resolve(source).unwrap_err().code,
                DiagnosticCode::UndefinedName,
                "{source}"
            );
        }
    }

    #[test]
    fn rejects_unknown_calls_and_first_class_functions_even_when_unused() {
        assert_eq!(
            resolve("fn f():\n    if false:\n        return desconhecido()\n    return 1")
                .unwrap_err()
                .code,
            DiagnosticCode::UndefinedName,
        );
        for source in [
            "fn f(n):\n    return n(1)",
            "fn f():\n    return 1\nshow f",
            "fn f():\n    return 1\nfn g():\n    return f",
        ] {
            assert_eq!(
                resolve(source).unwrap_err().code,
                DiagnosticCode::InvalidSignature,
                "{source}"
            );
        }
    }

    #[test]
    fn rejects_direct_and_indirect_recursion_in_all_branches() {
        for source in [
            "fn f(n):\n    return f(n)",
            "fn f(n):\n    return g(n)\nfn g(n):\n    return f(n)",
            "fn f(n):\n    if false:\n        return f(n)\n    return n",
            "fn depender(n):\n    return b(n)\nfn a(n):\n    return b(n)\nfn b(n):\n    return a(n)",
        ] {
            let error = resolve(source).unwrap_err();
            assert_eq!(error.code, DiagnosticCode::UnsupportedFeature, "{source}");
            assert!(error.message.contains("recursive call"));
            let span = error.primary_span.unwrap();
            let call = &source[span.start_byte()..span.end_byte()];
            assert!(matches!(call, "f(n)" | "g(n)" | "a(n)" | "b(n)"), "{call}");
        }
    }

    #[test]
    fn handles_long_acyclic_function_dependency_chains_iteratively() {
        const LENGTH: usize = 512;
        let mut source = String::new();
        for n in 0..LENGTH - 1 {
            source.push_str(&format!("fn f{n}(x):\n    return f{}(x)\n", n + 1));
        }
        source.push_str(&format!("fn f{}(x):\n    return x", LENGTH - 1));
        let program = resolve(&source).unwrap();
        assert_eq!(program.functions.len(), LENGTH);
        assert_eq!(program.function_order.len(), LENGTH);
        assert_eq!(
            program.function_order.first(),
            Some(&FunctionId(LENGTH - 1))
        );
        assert_eq!(program.function_order.last(), Some(&FunctionId(0)));
    }

    #[test]
    fn user_call_arity_and_types_remain_checker_responsibility() {
        assert!(resolve("fn f(int n) -> int:\n    n\nshow f()\nshow f(true, 2)").is_ok());
    }

    #[test]
    fn resolves_float_literals_without_early_numeric_conversion() {
        let program = resolve("float peso = 12.50\nshow peso").unwrap();
        let ResolvedStmtKind::Assignment {
            annotation, value, ..
        } = &program.statements[0].kind
        else {
            panic!("expected assignment");
        };
        assert_eq!(*annotation, Some(TypeAnnotation::Scalar(ScalarType::Float)));
        assert_eq!(value.kind, ResolvedExprKind::Float("12.50".into()));
    }

    #[test]
    fn resolves_ask_create_and_updates_using_the_same_slot() {
        let program =
            resolve("ask int idade\nask idade = \"Anterior: {idade}\"\nshow idade").unwrap();
        assert_eq!(program.slot_count, 1);
        assert!(matches!(
            &program.statements[0].kind,
            ResolvedStmtKind::Ask {
                slot: SlotId(0),
                action: AssignmentKind::Create,
                ..
            }
        ));
        assert!(matches!(
            &program.statements[1].kind,
            ResolvedStmtKind::Ask {
                slot: SlotId(0),
                action: AssignmentKind::Update,
                ..
            }
        ));
    }

    #[test]
    fn protects_ask_names_and_resolves_prompts_before_new_slots() {
        for source in ["ask nome = \"{nome}\"", "if true:\n    ask nome\nshow nome"] {
            assert_eq!(
                resolve(source).unwrap_err().code,
                DiagnosticCode::UndefinedName
            );
        }
        for source in ["ask show", "fn ler():\n    return 1\nask ler", "ask len"] {
            assert_eq!(
                resolve(source).unwrap_err().code,
                DiagnosticCode::NameConflict
            );
        }
    }

    #[test]
    fn includes_calls_inside_ask_prompts_in_function_dependencies() {
        let program = resolve("fn ler():\n    ask nome = mensagem()\n    return nome\nfn mensagem():\n    return \"Nome: \"").unwrap();
        assert_eq!(program.function_order, vec![FunctionId(1), FunctionId(0)]);
        let error = resolve("fn ler():\n    ask nome = ler()\n    return nome").unwrap_err();
        assert_eq!(error.code, DiagnosticCode::UnsupportedFeature);
    }
}
