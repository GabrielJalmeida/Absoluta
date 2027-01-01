// Finite-domain constraint inference for monomorphic function signatures.
// The domains are the nine types supported by S2, not runtime values.
// Every successful narrowing removes at least one possibility.
use std::collections::VecDeque;

use crate::diag::{Diagnostic, DiagnosticCode};
use crate::intent::ArgumentTypes;
use crate::resolve::{
    AssignmentKind, ResolvedExpr, ResolvedExprKind, ResolvedProgram, ResolvedStmt,
    ResolvedStmtKind, SlotId,
};
use crate::source::Span;
use crate::syntax::{BinaryOp, ScalarType, TextPart, TypeAnnotation, UnaryOp};
use crate::types::Type;

type Var = usize;
type Domain = u16;
const INT: Domain = 1;
const TEXT: Domain = 2;
const BOOL: Domain = 4;
const FLOAT: Domain = 8;
const UNIT: Domain = 16;
const SCALAR: Domain = INT | TEXT | BOOL | FLOAT;
const NUMERIC: Domain = INT | FLOAT;
const LIST_SHIFT: u32 = 5;
const LIST: Domain = SCALAR << LIST_SHIFT;
const LIST_INT: Domain = INT << LIST_SHIFT;
const LIST_TEXT: Domain = TEXT << LIST_SHIFT;
const LIST_BOOL: Domain = BOOL << LIST_SHIFT;
const LIST_FLOAT: Domain = FLOAT << LIST_SHIFT;
const VALUE: Domain = SCALAR | LIST;
const ALL: Domain = VALUE | UNIT;
// One kind bit for root-frame table values, not a candidate for inferred
// function signatures. Exact schema identity is checked sequentially.
const TABLE: Domain = 1 << 9;
const DOCUMENT: Domain = 1 << 10;
// Local and explicitly declared nominal signatures. Exact ModelId is
// checked sequentially, and the bit is never a candidate for inference.
const MODEL: Domain = 1 << 11;
const MODEL_LIST: Domain = 1 << 12;
const WRAPPER: Domain = 1 << 13;

fn domain(ty: Type) -> Domain {
    match ty {
        Type::Int => INT,
        Type::Float => FLOAT,
        Type::Text => TEXT,
        Type::Bool => BOOL,
        Type::Unit => UNIT,
        Type::List(element) => domain(Type::from_scalar(element)) << LIST_SHIFT,
        Type::Table(_) => TABLE,
        Type::Document => DOCUMENT,
        Type::Model(_) => MODEL,
        Type::ModelList(_) => MODEL_LIST,
        Type::OptionalScalar(_)
        | Type::OptionalModel(_)
        | Type::OptionalModelList(_)
        | Type::ResultModel(_)
        | Type::ResultModelList(_)
        | Type::ResultModelError(_)
        | Type::ResultModelListError(_) => WRAPPER,
    }
}

fn argument_domain(types: ArgumentTypes) -> Domain {
    Type::ALL.into_iter().filter(|ty| types.accepts(*ty)).fold(
        (if types.accepts_table() { TABLE } else { 0 })
            | (if types.accepts_model_list() {
                MODEL_LIST
            } else {
                0
            })
            | (if types.accepts(Type::Document) {
                DOCUMENT
            } else {
                0
            }),
        |mask, ty| mask | domain(ty),
    )
}

fn unique_type(mask: Domain) -> Option<Type> {
    match mask {
        INT => Some(Type::Int),
        FLOAT => Some(Type::Float),
        TEXT => Some(Type::Text),
        BOOL => Some(Type::Bool),
        UNIT => Some(Type::Unit),
        LIST_INT => Some(Type::List(ScalarType::Int)),
        LIST_TEXT => Some(Type::List(ScalarType::Text)),
        LIST_BOOL => Some(Type::List(ScalarType::Bool)),
        LIST_FLOAT => Some(Type::List(ScalarType::Float)),
        _ => None,
    }
}

// The finite solver establishes whether a nominal value is possible; the
// explicit annotation provides its exact ID. All actual IDs are verified
// by the checker before execution. Untyped nominal signatures stay rejected.
fn signature_type(annotation: Option<Type>, mask: Domain) -> Option<Type> {
    match annotation {
        Some(ty @ Type::Model(_)) if mask == MODEL => Some(ty),
        Some(ty @ Type::ModelList(_)) if mask == MODEL_LIST => Some(ty),
        Some(ty) if ty.nominal_wrapper().is_some() && mask == WRAPPER => Some(ty),
        _ => unique_type(mask),
    }
}

#[derive(Debug)]
pub(super) struct Signature {
    pub(super) parameters: Vec<Type>,
    pub(super) result: Type,
}

struct Frame {
    slots: Vec<Var>,
    result: Option<Var>,
}

impl Frame {
    fn slot(&self, slot: SlotId, span: Span) -> Result<Var, Diagnostic> {
        self.slots.get(slot.index()).copied().ok_or_else(|| {
            Diagnostic::error(
                DiagnosticCode::InternalError,
                "invalid inference slot",
                Some(span),
            )
        })
    }
}

struct FunctionVars {
    frame: Frame,
    parameters: Vec<Var>,
    result: Var,
}

#[derive(Clone, Copy)]
enum Relation {
    Equal,
    // left is the list, right is its scalar or nominal element.
    Element,
}

#[derive(Clone, Copy)]
struct Edge {
    left: Var,
    right: Var,
    relation: Relation,
    span: Span,
    message: &'static str,
}

#[derive(Default)]
struct ReturnFlow {
    guaranteed: bool,
    has_value: bool,
}

#[derive(Default)]
struct Graph {
    domains: Vec<Domain>,
    edges: Vec<Edge>,
}

fn type_error(message: impl Into<String>, span: Span) -> Diagnostic {
    Diagnostic::error(DiagnosticCode::TypeMismatch, message, Some(span))
}

fn signature_error(message: impl Into<String>, span: Span) -> Diagnostic {
    Diagnostic::error(DiagnosticCode::InvalidSignature, message, Some(span))
}

impl Graph {
    fn variable(&mut self, mask: Domain) -> Var {
        let id = self.domains.len();
        self.domains.push(mask);
        id
    }

    fn frame(&mut self, slot_count: usize, result: Option<Var>) -> Frame {
        let mask = if result.is_none() {
            VALUE | TABLE | DOCUMENT | MODEL | MODEL_LIST | WRAPPER
        } else {
            VALUE | MODEL | MODEL_LIST | WRAPPER
        };
        Frame {
            slots: (0..slot_count).map(|_| self.variable(mask)).collect(),
            result,
        }
    }

    fn narrow(
        &mut self,
        id: Var,
        allowed: Domain,
        span: Span,
        message: &str,
    ) -> Result<bool, Diagnostic> {
        let previous = self.domains[id];
        let next = previous & allowed;
        if next == 0 {
            return Err(type_error(message, span));
        }
        self.domains[id] = next;
        Ok(previous != next)
    }

    fn require(
        &mut self,
        id: Var,
        allowed: Domain,
        span: Span,
        message: &str,
    ) -> Result<(), Diagnostic> {
        self.narrow(id, allowed, span, message).map(|_| ())
    }

    fn relate(
        &mut self,
        left: Var,
        right: Var,
        relation: Relation,
        span: Span,
        message: &'static str,
    ) {
        self.edges.push(Edge {
            left,
            right,
            relation,
            span,
            message,
        });
    }

    fn equal(&mut self, left: Var, right: Var, span: Span, message: &'static str) {
        self.relate(left, right, Relation::Equal, span, message);
    }

    fn element(&mut self, list: Var, scalar: Var, span: Span) {
        self.relate(
            list,
            scalar,
            Relation::Element,
            span,
            "list and element types are incompatible",
        );
    }

    fn solve(&mut self) -> Result<(), Diagnostic> {
        let mut adjacent = vec![Vec::new(); self.domains.len()];
        for (index, edge) in self.edges.iter().enumerate() {
            adjacent[edge.left].push(index);
            if edge.left != edge.right {
                adjacent[edge.right].push(index);
            }
        }
        let mut pending: VecDeque<_> = (0..self.edges.len()).collect();
        let mut queued = vec![true; self.edges.len()];

        while let Some(index) = pending.pop_front() {
            queued[index] = false;
            let edge = self.edges[index];
            let left = self.domains[edge.left];
            let right = self.domains[edge.right];
            let (allowed_left, allowed_right) = match edge.relation {
                Relation::Equal => (right, left),
                Relation::Element => (
                    ((right & SCALAR) << LIST_SHIFT)
                        | if right & MODEL != 0 { MODEL_LIST } else { 0 },
                    ((left & LIST) >> LIST_SHIFT) | if left & MODEL_LIST != 0 { MODEL } else { 0 },
                ),
            };
            for (var, allowed) in [(edge.left, allowed_left), (edge.right, allowed_right)] {
                if self.narrow(var, allowed, edge.span, edge.message)? {
                    for &neighbor in &adjacent[var] {
                        if !queued[neighbor] {
                            queued[neighbor] = true;
                            pending.push_back(neighbor);
                        }
                    }
                }
            }
        }
        Ok(())
    }

    // Visit a potentially long left spine iteratively. Constraint creation
    // still follows the original left, right, operator order.
    #[inline(never)]
    fn operator_chain(
        &mut self,
        mut expr: &ResolvedExpr,
        frame: &Frame,
        functions: &[FunctionVars],
    ) -> Result<Var, Diagnostic> {
        enum Pending<'a> {
            Binary {
                op: BinaryOp,
                left_span: Span,
                right: &'a ResolvedExpr,
                span: Span,
            },
            Index {
                index: &'a ResolvedExpr,
                span: Span,
            },
        }
        let mut pending = Vec::new();
        let mut value = loop {
            match &expr.kind {
                ResolvedExprKind::Binary { op, left, right } => {
                    pending.push(Pending::Binary {
                        op: *op,
                        left_span: left.span,
                        right,
                        span: expr.span,
                    });
                    expr = left;
                }
                ResolvedExprKind::Index { target, index } => {
                    pending.push(Pending::Index {
                        index,
                        span: expr.span,
                    });
                    expr = target;
                }
                _ => break self.expression(expr, frame, functions)?,
            }
        };

        while let Some(operation) = pending.pop() {
            value = match operation {
                Pending::Binary {
                    op,
                    left_span,
                    right,
                    span,
                } => {
                    let a = value;
                    let b = self.expression(right, frame, functions)?;
                    self.equal(a, b, span, "binary operands require compatible types");
                    let (operand_mask, result_mask) = match op {
                        BinaryOp::Add => (NUMERIC | TEXT, NUMERIC | TEXT),
                        BinaryOp::Subtract
                        | BinaryOp::Multiply
                        | BinaryOp::Divide
                        | BinaryOp::Remainder => (NUMERIC, NUMERIC),
                        BinaryOp::Less
                        | BinaryOp::LessEqual
                        | BinaryOp::Greater
                        | BinaryOp::GreaterEqual => (NUMERIC, BOOL),
                        BinaryOp::Equal | BinaryOp::NotEqual => (VALUE, BOOL),
                        BinaryOp::And | BinaryOp::Or => (BOOL, BOOL),
                    };
                    self.require(a, operand_mask, left_span, "invalid left operand type")?;
                    self.require(b, operand_mask, right.span, "invalid right operand type")?;
                    let result = self.variable(result_mask);
                    if matches!(
                        op,
                        BinaryOp::Add
                            | BinaryOp::Subtract
                            | BinaryOp::Multiply
                            | BinaryOp::Divide
                            | BinaryOp::Remainder
                    ) {
                        self.equal(result, a, span, "arithmetic result must match its operands");
                    }
                    result
                }
                Pending::Index { index, span } => {
                    let subscript = self.expression(index, frame, functions)?;
                    self.require(subscript, INT, index.span, "list index must be Int")?;
                    let result = self.variable(SCALAR | MODEL);
                    self.element(value, result, span);
                    result
                }
            };
        }
        Ok(value)
    }

    fn expression(
        &mut self,
        expr: &ResolvedExpr,
        frame: &Frame,
        functions: &[FunctionVars],
    ) -> Result<Var, Diagnostic> {
        let span = expr.span;
        let id = match &expr.kind {
            ResolvedExprKind::Inspect { path, .. } => {
                let path_id = self.expression(path, frame, functions)?;
                self.require(path_id, TEXT, path.span, "inspect path must be Text")?;
                self.variable(DOCUMENT)
            }
            ResolvedExprKind::ShowDocument {
                slot, name_span, ..
            } => {
                let value = frame.slot(*slot, **name_span)?;
                self.require(
                    value,
                    DOCUMENT,
                    **name_span,
                    "show columns/sheets requires an inspected document",
                )?;
                self.variable(UNIT)
            }
            ResolvedExprKind::TableRead { path, .. }
            | ResolvedExprKind::TableReadXlsx { path, .. } => {
                let path_id = self.expression(path, frame, functions)?;
                self.require(path_id, TEXT, path.span, "table read path must be Text")?;
                self.variable(TABLE)
            }
            ResolvedExprKind::Filter(filter) => {
                let target = frame.slot(filter.table, filter.table_span)?;
                self.require(target, TABLE, filter.table_span, "filter requires a table")?;
                self.variable(TABLE)
            }
            ResolvedExprKind::Classify(plan) => {
                let target = frame.slot(plan.table, plan.table_span)?;
                self.require(
                    target,
                    TABLE,
                    plan.table_span,
                    "ai.classify requires a table",
                )?;
                self.variable(TABLE)
            }
            ResolvedExprKind::Integer(_) => self.variable(INT),
            ResolvedExprKind::Float(_) => self.variable(FLOAT),
            ResolvedExprKind::Text(_) => self.variable(TEXT),
            ResolvedExprKind::Bool(_) => self.variable(BOOL),
            ResolvedExprKind::Variable(slot) => frame.slot(*slot, span)?,
            ResolvedExprKind::ModelField(projection) => {
                let model = self.expression(&projection.target, frame, functions)?;
                self.require(model, MODEL, span, "invalid model projection")?;
                self.variable(domain(projection.ty))
            }
            ResolvedExprKind::OptionalValue { kind, value } => {
                if let Some(value) = value {
                    let payload = self.expression(value, frame, functions)?;
                    self.require(
                        payload,
                        domain(kind.success().ty()),
                        value.span,
                        "optional initializer type mismatch",
                    )?;
                }
                self.variable(domain(kind.ty()))
            }
            ResolvedExprKind::ModelListLiteral { items, .. } => {
                for item in items {
                    let item_var = self.expression(item, frame, functions)?;
                    self.require(item_var, MODEL, item.span, "model list element mismatch")?;
                }
                self.variable(MODEL_LIST)
            }
            ResolvedExprKind::ModelConstruction(construction) => {
                for field in &construction.fields {
                    let value = self.expression(&field.value, frame, functions)?;
                    self.require(
                        value,
                        domain(field.ty),
                        field.value.span,
                        "model initializer type mismatch",
                    )?;
                }
                self.variable(MODEL)
            }
            ResolvedExprKind::WrapperAccess(access) => {
                let target = self.expression(&access.target, frame, functions)?;
                self.require(target, WRAPPER, span, "invalid nominal wrapper inspection")?;
                self.variable(domain(access.ty))
            }
            ResolvedExprKind::GuardedSlot(guard) => {
                let flag = frame.slot(guard.flag, span)?;
                self.require(flag, BOOL, span, "invalid wrapper flag")?;
                if let Some(payload) = guard.payload {
                    let payload = frame.slot(payload, span)?;
                    self.require(payload, domain(guard.ty), span, "invalid wrapper payload")?;
                }
                self.variable(domain(guard.ty))
            }
            ResolvedExprKind::Interpolated(parts) => {
                for part in parts {
                    if let TextPart::Value(value) = part {
                        let variable = self.expression(value, frame, functions)?;
                        self.require(
                            variable,
                            SCALAR,
                            value.span,
                            "interpolation requires Int, Float, Text or Bool",
                        )?;
                    }
                }
                self.variable(TEXT)
            }
            ResolvedExprKind::List(items) => {
                let list = self.variable(LIST);
                for item in items {
                    let scalar = self.expression(item, frame, functions)?;
                    self.element(list, scalar, item.span);
                }
                list
            }
            ResolvedExprKind::Index { .. } | ResolvedExprKind::Binary { .. } => {
                self.operator_chain(expr, frame, functions)?
            }
            ResolvedExprKind::Unary { op, operand } => {
                let arg = self.expression(operand, frame, functions)?;
                let mask = match op {
                    UnaryOp::Negate => NUMERIC,
                    UnaryOp::Not => BOOL,
                };
                self.require(arg, mask, operand.span, "invalid unary operand type")?;
                // Both unary operators preserve the concrete operand type.
                arg
            }
            ResolvedExprKind::Call { callee, args } => {
                let spec = callee.spec();
                if args.len() != spec.parameters.len() {
                    return Err(signature_error(spec.arity_error(), span));
                }
                for (argument, parameter) in args.iter().zip(spec.parameters) {
                    let arg = self.expression(argument, frame, functions)?;
                    self.require(
                        arg,
                        argument_domain(parameter.types),
                        argument.span,
                        parameter.diagnostic,
                    )?;
                }
                self.variable(domain(spec.result))
            }
            ResolvedExprKind::FunctionCall { callee, args } => {
                let function = functions.get(callee.index()).ok_or_else(|| {
                    Diagnostic::error(
                        DiagnosticCode::InternalError,
                        "invalid function reference",
                        Some(span),
                    )
                })?;
                if function.parameters.len() != args.len() {
                    return Err(signature_error(
                        format!(
                            "function expects {} arguments, got {}",
                            function.parameters.len(),
                            args.len()
                        ),
                        span,
                    ));
                }
                for (argument, parameter) in args.iter().zip(&function.parameters) {
                    let arg = self.expression(argument, frame, functions)?;
                    self.equal(
                        *parameter,
                        arg,
                        argument.span,
                        "function argument has an incompatible type",
                    );
                }
                function.result
            }
        };
        Ok(id)
    }

    // Conservative definite-return analysis; a for loop may execute zero times.
    // Type-check even unreachable statements and every branch.
    fn block(
        &mut self,
        body: &[ResolvedStmt],
        frame: &Frame,
        functions: &[FunctionVars],
    ) -> Result<ReturnFlow, Diagnostic> {
        let mut flow = ReturnFlow::default();
        for stmt in body {
            let returns = match &stmt.kind {
                ResolvedStmtKind::Ask {
                    annotation,
                    slot,
                    action,
                    name_span,
                    prompt,
                } => {
                    if let Some(prompt) = prompt {
                        let id = self.expression(prompt, frame, functions)?;
                        self.require(id, TEXT, prompt.span, "ask prompt must be Text")?;
                    }
                    let target = frame.slot(*slot, *name_span)?;
                    let allowed = match (annotation, action) {
                        (Some(ty), _) => domain(Type::from_scalar(*ty)),
                        (None, AssignmentKind::Create) => TEXT,
                        (None, AssignmentKind::Update) => SCALAR,
                    };
                    self.require(
                        target,
                        allowed,
                        *name_span,
                        "ask requires a compatible scalar variable",
                    )?;
                    false
                }
                ResolvedStmtKind::NominalWrapperBinding(binding) => {
                    use crate::syntax::NominalWrapperInit;
                    let target = frame.slot(binding.slot, stmt.span)?;
                    self.require(target, WRAPPER, stmt.span, "invalid nominal wrapper slot")?;
                    let success = domain(binding.kind.success().ty());
                    let initializer = match &binding.init {
                        NominalWrapperInit::None => None,
                        NominalWrapperInit::PresentOrReturned(value) => {
                            Some((value, success | WRAPPER))
                        }
                        NominalWrapperInit::Success(value) => Some((value, success)),
                        NominalWrapperInit::Failure(value) => Some((
                            value,
                            binding
                                .kind
                                .failure()
                                .map(|failure| domain(failure.ty()))
                                .unwrap_or(TEXT),
                        )),
                        NominalWrapperInit::Returned(value) => Some((value, WRAPPER)),
                    };
                    if let Some((value, allowed)) = initializer {
                        let actual = self.expression(value, frame, functions)?;
                        self.require(
                            actual,
                            allowed,
                            value.span,
                            "nominal wrapper initializer mismatch",
                        )?;
                    }
                    false
                }
                ResolvedStmtKind::WrapperBinding(binding) => {
                    let flag = frame.slot(binding.flag, stmt.span)?;
                    self.require(flag, BOOL, stmt.span, "invalid wrapper flag")?;
                    if let Some(payload) = &binding.payload {
                        let target = frame.slot(payload.slot, stmt.span)?;
                        let value = self.expression(&payload.value, frame, functions)?;
                        self.require(
                            target,
                            domain(payload.ty),
                            stmt.span,
                            "wrapper payload type mismatch",
                        )?;
                        self.equal(
                            target,
                            value,
                            payload.value.span,
                            "wrapper initializer type mismatch",
                        );
                    }
                    false
                }
                ResolvedStmtKind::ModelBinding(binding) => {
                    let model = frame.slot(binding.slot, stmt.span)?;
                    self.require(model, MODEL, stmt.span, "invalid model slot")?;
                    for field in &binding.fields {
                        let value = self.expression(&field.value, frame, functions)?;
                        self.require(
                            value,
                            domain(field.ty),
                            field.value.span,
                            "model initializer type mismatch",
                        )?;
                    }
                    false
                }
                ResolvedStmtKind::ModelValueBinding(binding) => {
                    let target = frame.slot(binding.slot, stmt.span)?;
                    let value = self.expression(&binding.value, frame, functions)?;
                    let allowed = if binding.list { MODEL_LIST } else { MODEL };
                    self.require(target, allowed, stmt.span, "invalid nominal value slot")?;
                    self.require(
                        value,
                        allowed,
                        binding.value.span,
                        "model binding requires a matching nominal return",
                    )?;
                    false
                }
                ResolvedStmtKind::ModelListBinding(binding) => {
                    let target = frame.slot(binding.slot, stmt.span)?;
                    self.require(target, MODEL_LIST, stmt.span, "invalid model list slot")?;
                    for item in &binding.items {
                        let value = self.expression(item, frame, functions)?;
                        self.require(
                            value,
                            MODEL,
                            item.span,
                            "model list requires model elements",
                        )?;
                    }
                    false
                }
                ResolvedStmtKind::Assignment {
                    annotation,
                    slot,
                    name_span,
                    value,
                    ..
                } => {
                    let target = frame.slot(*slot, *name_span)?;
                    let value_id = self.expression(value, frame, functions)?;
                    if let Some(annotation) = annotation {
                        let allowed = match annotation {
                            TypeAnnotation::Scalar(element) => {
                                let scalar = domain(Type::from_scalar(*element));
                                scalar | (scalar << LIST_SHIFT)
                            }
                            TypeAnnotation::List(element) => domain(Type::List(*element)),
                        };
                        self.require(target, allowed, *name_span, "incompatible type annotation")?;
                    }
                    self.equal(
                        target,
                        value_id,
                        value.span,
                        "assignment has an incompatible type",
                    );
                    false
                }
                ResolvedStmtKind::IndexAssignment {
                    slot,
                    name_span,
                    index,
                    value,
                } => {
                    let target = frame.slot(*slot, *name_span)?;
                    let subscript = self.expression(index, frame, functions)?;
                    self.require(subscript, INT, index.span, "list index must be Int")?;
                    let item = self.expression(value, frame, functions)?;
                    self.element(target, item, value.span);
                    false
                }
                ResolvedStmtKind::ListAction {
                    slot,
                    name_span,
                    action,
                    argument,
                    ..
                } => {
                    let target = frame.slot(*slot, *name_span)?;
                    self.require(
                        target,
                        LIST | MODEL_LIST,
                        *name_span,
                        "list action requires a list variable",
                    )?;
                    let argument_id = self.expression(argument, frame, functions)?;
                    match action {
                        crate::syntax::ListActionKind::Add => {
                            self.element(target, argument_id, argument.span);
                        }
                        crate::syntax::ListActionKind::Remove => {
                            self.require(
                                argument_id,
                                INT,
                                argument.span,
                                "list remove expects an Int index",
                            )?;
                        }
                    }
                    false
                }
                ResolvedStmtKind::Call(expr) => {
                    self.expression(expr, frame, functions)?;
                    false
                }
                ResolvedStmtKind::If {
                    branches,
                    else_body,
                } => {
                    let mut all = true;
                    for (condition, body) in branches {
                        let cond = self.expression(condition, frame, functions)?;
                        self.require(cond, BOOL, condition.span, "condition must be Bool")?;
                        let branch = self.block(body, frame, functions)?;
                        all &= branch.guaranteed;
                        flow.has_value |= branch.has_value;
                    }
                    if let Some(body) = else_body {
                        let branch = self.block(body, frame, functions)?;
                        all &= branch.guaranteed;
                        flow.has_value |= branch.has_value;
                    } else {
                        all = false;
                    }
                    all
                }
                ResolvedStmtKind::For {
                    slot,
                    name_span,
                    iterable,
                    body,
                } => {
                    let list = self.expression(iterable, frame, functions)?;
                    let item = frame.slot(*slot, *name_span)?;
                    self.element(list, item, iterable.span);
                    let loop_body = self.block(body, frame, functions)?;
                    flow.has_value |= loop_body.has_value;
                    false
                }
                ResolvedStmtKind::Return(value) => {
                    let result = frame.result.ok_or_else(|| {
                        Diagnostic::error(
                            DiagnosticCode::InternalError,
                            "return outside function frame",
                            Some(stmt.span),
                        )
                    })?;
                    if let Some(value) = value {
                        flow.has_value = true;
                        let id = self.expression(value, frame, functions)?;
                        self.require(
                            id,
                            VALUE | MODEL | MODEL_LIST | WRAPPER,
                            value.span,
                            "return expression must produce a value",
                        )?;
                        self.equal(result, id, value.span, "inconsistent function return type");
                    } else {
                        self.require(
                            result,
                            UNIT,
                            stmt.span,
                            "bare return requires a Unit function",
                        )?;
                    }
                    true
                }
            };
            flow.guaranteed |= returns;
        }
        Ok(flow)
    }
}

pub(super) fn infer_signatures(program: &ResolvedProgram) -> Result<Vec<Signature>, Diagnostic> {
    // Retain the existing, sequential S1/S2 checking path if no functions exist.
    if program.functions.is_empty() {
        return Ok(Vec::new());
    }
    let mut graph = Graph::default();
    let mut functions = Vec::with_capacity(program.functions.len());

    // Allocate shared signature variables before inspecting any bodies.
    for (index, function) in program.functions.iter().enumerate() {
        if function.id.index() != index {
            return Err(Diagnostic::error(
                DiagnosticCode::InternalError,
                "invalid function order",
                Some(function.name_span),
            ));
        }
        let result = graph.variable(function.return_type.map_or(ALL, domain));
        let frame = graph.frame(function.slot_count, Some(result));
        let mut parameters = Vec::with_capacity(function.parameters.len());
        for parameter in &function.parameters {
            let var = frame.slot(parameter.slot, parameter.name_span)?;
            if let Some(ty) = parameter.annotation {
                graph.require(
                    var,
                    domain(ty),
                    parameter.name_span,
                    "invalid parameter annotation",
                )?;
            }
            parameters.push(var);
        }
        functions.push(FunctionVars {
            frame,
            parameters,
            result,
        });
    }

    for (function, vars) in program.functions.iter().zip(&functions) {
        let flow = graph.block(&function.body, &vars.frame, &functions)?;
        if !flow.guaranteed {
            if flow.has_value {
                return Err(type_error(
                    "not all function paths return a value",
                    function.name_span,
                ));
            }
            graph.require(
                vars.result,
                UNIT,
                function.name_span,
                "not all function paths return a value",
            )?;
        }
    }
    let root = graph.frame(program.slot_count, None);
    graph.block(&program.statements, &root, &functions)?;
    graph.solve()?;

    program.functions.iter().zip(&functions).map(|(function, vars)| {
        let parameters = function.parameters.iter().zip(&vars.parameters).map(|(parameter, var)| {
            signature_type(parameter.annotation, graph.domains[*var]).ok_or_else(|| type_error(
                format!("cannot infer type of parameter '{}' in '{}'; use a typed signature or a compatible call", parameter.name, function.name),
                parameter.name_span,
            ))
        }).collect::<Result<Vec<_>, _>>()?;
        let result = signature_type(function.return_type, graph.domains[vars.result]).ok_or_else(|| type_error(
            format!("cannot infer return type of '{}'; use a typed signature or a compatible call", function.name),
            function.name_span,
        ))?;
        Ok(Signature { parameters, result })
    }).collect()
}
