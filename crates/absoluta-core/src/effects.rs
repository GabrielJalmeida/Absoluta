//! Conservative, host-free effect analysis over the checked program.
//!
//! The result is a set of requirements, not a grant, an execution trace,
//! or a prediction of how many times an operation will be performed.

use std::collections::VecDeque;

use crate::checker::{
    CheckedExpr, CheckedExprKind, CheckedFunction, CheckedProgram, CheckedStmt, CheckedStmtKind,
};
use crate::diag::{Diagnostic, DiagnosticCode};
use crate::intent::{Builtin, Effect, ask_effects};
use crate::resolve::FunctionId;
use crate::source::Span;
use crate::syntax::{BinaryOp, TextPart};
use crate::table::TableTarget;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Condition {
    /// A syntactically unconditional route from the selected analysis root.
    /// Runtime errors, limits and other failures may still prevent execution.
    Always,
    /// The operation may be reached, e.g. in a branch, loop or short circuit.
    May,
}

impl Condition {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Always => "always",
            Self::May => "may",
        }
    }
}

/// Console targets are fixed. File paths are deliberately unresolved in
/// this static-only slice, including literals; no path is granted or logged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectTarget {
    Stdin,
    Stdout,
    FilePathUnresolved,
    AiClassify,
}

impl EffectTarget {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stdin => "stdin",
            Self::Stdout => "stdout",
            Self::FilePathUnresolved => "unresolved-file-path",
            Self::AiClassify => crate::ai::CLASSIFY.id,
        }
    }

    /// File targets need concrete validation at a later gate. Treat them
    /// conservatively as dynamic, even when the source contains a literal.
    pub fn target_kind(self) -> &'static str {
        match self {
            Self::Stdin | Self::Stdout | Self::AiClassify => "known",
            Self::FilePathUnresolved => "dynamic",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Requirement {
    pub effect: Effect,
    pub target: EffectTarget,
    pub condition: Condition,
    /// One representative effect site, not the possibly many call sites.
    pub origin: Span,
}

impl Requirement {
    pub fn kind(self) -> &'static str {
        self.effect.as_str()
    }
}

struct Analysis<F> {
    visit_call: F,
    frame: Option<FunctionId>,
    // One representative requirement per effect/target pair. Do not expand
    // the call graph into all execution paths: that can be exponential.
    requirements: [Option<Requirement>; 5],
    reachability: Vec<Option<Condition>>,
    pending: VecDeque<(FunctionId, Condition)>,
}

/// Analyze a checked program without evaluating any code or accessing a host.
///
/// Every reachable function is visited at most twice: once on a possible
/// route and once if that route is later upgraded to unconditional. Function
/// bodies are never followed recursively. Constant branches and code after
/// returns are conservatively included, as possible effects. Declarations
/// unreachable from top-level calls do not contribute requirements.
///
/// The result contains at most one representative per effect, ordered
/// console read/write then file read/write then AI; not a list of concrete paths.
pub fn analyze_effects(program: &CheckedProgram) -> Result<Vec<Requirement>, Diagnostic> {
    analyze_effects_with_calls(program, |_, _, _, _, _| Ok(()))
}

// Internal traversal hook: callers can validate every potential builtin site
// before the representative requirements are collapsed. It does not grant
// authority and never evaluates arguments.
pub(crate) fn analyze_effects_with_calls(
    program: &CheckedProgram,
    visit_call: impl FnMut(
        Option<FunctionId>,
        Builtin,
        &[CheckedExpr],
        Span,
        TableTarget,
    ) -> Result<(), Diagnostic>,
) -> Result<Vec<Requirement>, Diagnostic> {
    analyze_effects_inner(program, None, visit_call)
}

/// E2b: analyze one verified function and all its potential callees, without
/// evaluating or traversing the top level or unrelated declarations.
/// This is a requirements report, never an effect grant.
pub(crate) fn analyze_function_effects(
    program: &CheckedProgram,
    function: &CheckedFunction,
) -> Result<Vec<Requirement>, Diagnostic> {
    if !program
        .functions()
        .get(function.id().index())
        .is_some_and(|member| std::ptr::eq(member, function))
    {
        return Err(Diagnostic::error(
            DiagnosticCode::InternalError,
            "foreign effect analysis root",
            None,
        ));
    }
    analyze_effects_inner(program, Some(function), |_, _, _, _, _| Ok(()))
}

fn analyze_effects_inner(
    program: &CheckedProgram,
    root: Option<&CheckedFunction>,
    visit_call: impl FnMut(
        Option<FunctionId>,
        Builtin,
        &[CheckedExpr],
        Span,
        TableTarget,
    ) -> Result<(), Diagnostic>,
) -> Result<Vec<Requirement>, Diagnostic> {
    let mut analysis = Analysis {
        visit_call,
        frame: None,
        requirements: [None; 5],
        reachability: vec![None; program.functions().len()],
        pending: VecDeque::new(),
    };

    if let Some(function) = root {
        analysis.call(function.id(), Condition::Always, function.span())?;
    } else {
        analysis.block(program.statements(), Condition::Always)?;
    }

    while let Some((id, condition)) = analysis.pending.pop_front() {
        // Skip a queued weaker route if it was upgraded before visiting.
        if analysis.reachability[id.index()] != Some(condition) {
            continue;
        }
        let function = program.functions().get(id.index()).ok_or_else(|| {
            Diagnostic::error(
                DiagnosticCode::InternalError,
                "invalid effect function reference",
                None,
            )
        })?;
        if function.id() != id {
            return Err(Diagnostic::error(
                DiagnosticCode::InternalError,
                "inconsistent effect function reference",
                Some(function.span()),
            ));
        }
        analysis.frame = Some(id);
        analysis.block(function.statements(), condition)?;
    }

    Ok(analysis.requirements.into_iter().flatten().collect())
}

impl<F> Analysis<F>
where
    F: FnMut(
        Option<FunctionId>,
        Builtin,
        &[CheckedExpr],
        Span,
        TableTarget,
    ) -> Result<(), Diagnostic>,
{
    fn record(&mut self, effect: Effect, condition: Condition, origin: Span) {
        let (index, target) = match effect {
            Effect::ConsoleRead => (0, EffectTarget::Stdin),
            Effect::ConsoleWrite => (1, EffectTarget::Stdout),
            Effect::FileRead => (2, EffectTarget::FilePathUnresolved),
            Effect::FileWriteNew => (3, EffectTarget::FilePathUnresolved),
            Effect::AiInvoke => (4, EffectTarget::AiClassify),
        };
        let entry = &mut self.requirements[index];
        if entry.as_ref().is_none_or(|previous| {
            previous.condition == Condition::May && condition == Condition::Always
        }) {
            *entry = Some(Requirement {
                effect,
                target,
                condition,
                origin,
            });
        }
    }

    fn call(&mut self, id: FunctionId, condition: Condition, span: Span) -> Result<(), Diagnostic> {
        let previous = self.reachability.get_mut(id.index()).ok_or_else(|| {
            Diagnostic::error(
                DiagnosticCode::InternalError,
                "invalid effect callee",
                Some(span),
            )
        })?;
        if previous.is_none()
            || (*previous == Some(Condition::May) && condition == Condition::Always)
        {
            *previous = Some(condition);
            self.pending.push_back((id, condition));
        }
        Ok(())
    }

    // Return true if a return statement may occur anywhere in this block.
    // That makes following statements possible, rather than unconditional.
    fn block(
        &mut self,
        statements: &[CheckedStmt],
        condition: Condition,
    ) -> Result<bool, Diagnostic> {
        let mut may_return = false;
        for statement in statements {
            let route = if may_return {
                Condition::May
            } else {
                condition
            };
            may_return |= self.statement(statement, route)?;
        }
        Ok(may_return)
    }

    fn statement(
        &mut self,
        statement: &CheckedStmt,
        condition: Condition,
    ) -> Result<bool, Diagnostic> {
        match &statement.kind {
            CheckedStmtKind::Ask { prompt, .. } => {
                if let Some(prompt) = prompt {
                    self.expression(prompt, condition)?;
                }
                for &effect in ask_effects(prompt.is_some()) {
                    self.record(effect, condition, statement.span);
                }
            }
            CheckedStmtKind::Return(value) => {
                if let Some(value) = value {
                    self.expression(value, condition)?;
                }
                return Ok(true);
            }
            CheckedStmtKind::NominalWrapperBinding(binding) => {
                use crate::syntax::NominalWrapperInit;
                match &binding.init {
                    NominalWrapperInit::None => {}
                    NominalWrapperInit::PresentOrReturned(value)
                    | NominalWrapperInit::Success(value)
                    | NominalWrapperInit::Failure(value)
                    | NominalWrapperInit::Returned(value) => self.expression(value, condition)?,
                }
            }
            CheckedStmtKind::WrapperBinding(binding) => {
                if let Some((_, value)) = &binding.payload {
                    self.expression(value, condition)?;
                }
            }
            CheckedStmtKind::ModelBinding(binding) => {
                for field in &binding.fields {
                    self.expression(&field.value, condition)?;
                }
            }
            CheckedStmtKind::ModelValueBinding(binding) => {
                self.expression(&binding.value, condition)?;
            }
            CheckedStmtKind::ModelListBinding(binding) => {
                for item in &binding.items {
                    self.expression(item, condition)?;
                }
            }
            CheckedStmtKind::Assignment { value, .. } | CheckedStmtKind::Call(value) => {
                self.expression(value, condition)?;
            }
            CheckedStmtKind::IndexAssignment { index, value, .. } => {
                self.expression(index, condition)?;
                self.expression(value, condition)?;
            }
            CheckedStmtKind::ListAction { argument, .. } => {
                self.expression(argument, condition)?;
            }
            CheckedStmtKind::For { iterable, body, .. } => {
                self.expression(iterable, condition)?;
                return self.block(body, Condition::May);
            }
            CheckedStmtKind::If {
                branches,
                else_body,
            } => {
                let mut may_return = false;
                for (index, (test, body)) in branches.iter().enumerate() {
                    let route = if index == 0 {
                        condition
                    } else {
                        Condition::May
                    };
                    self.expression(test, route)?;
                    may_return |= self.block(body, Condition::May)?;
                }
                if let Some(body) = else_body {
                    may_return |= self.block(body, Condition::May)?;
                }
                return Ok(may_return);
            }
        }
        Ok(false)
    }

    // Preserve the left-to-right visiting order and the conservative
    // route of each right operand, without one native frame per item
    // in a long left-associative chain.
    #[inline(never)]
    fn operator_chain(
        &mut self,
        mut expression: &CheckedExpr,
        condition: Condition,
    ) -> Result<(), Diagnostic> {
        let mut pending = Vec::new();
        loop {
            match &expression.kind {
                CheckedExprKind::Binary { op, left, right } => {
                    let route = if matches!(*op, BinaryOp::And | BinaryOp::Or) {
                        Condition::May
                    } else {
                        condition
                    };
                    pending.push((right.as_ref(), route));
                    expression = left;
                }
                CheckedExprKind::Index { target, index } => {
                    pending.push((index.as_ref(), condition));
                    expression = target;
                }
                _ => {
                    self.expression(expression, condition)?;
                    break;
                }
            }
        }
        while let Some((child, route)) = pending.pop() {
            self.expression(child, route)?;
        }
        Ok(())
    }

    fn expression(
        &mut self,
        expression: &CheckedExpr,
        condition: Condition,
    ) -> Result<(), Diagnostic> {
        // No wildcard: new expression kinds must explicitly define how
        // their children and effects participate in analysis.
        match &expression.kind {
            CheckedExprKind::Inspect { path, spec } => {
                self.expression(path, condition)?;
                (self.visit_call)(
                    self.frame,
                    Builtin::Read,
                    std::slice::from_ref(path.as_ref()),
                    expression.span,
                    spec.target(),
                )?;
                for &effect in Builtin::Read.spec().effects {
                    self.record(effect, condition, expression.span);
                }
            }
            CheckedExprKind::ShowDocument { .. } => {
                self.record(Effect::ConsoleWrite, condition, expression.span);
            }
            CheckedExprKind::TableRead {
                path, separator, ..
            } => {
                self.expression(path, condition)?;
                (self.visit_call)(
                    self.frame,
                    Builtin::Read,
                    std::slice::from_ref(path.as_ref()),
                    expression.span,
                    if separator.is_some() {
                        TableTarget::ReadWithSeparator
                    } else {
                        TableTarget::ReadDefault
                    },
                )?;
                for &effect in Builtin::Read.spec().effects {
                    self.record(effect, condition, expression.span);
                }
            }
            CheckedExprKind::TableReadXlsx { path, .. } => {
                self.expression(path, condition)?;
                (self.visit_call)(
                    self.frame,
                    Builtin::Read,
                    std::slice::from_ref(path.as_ref()),
                    expression.span,
                    TableTarget::ReadXlsx,
                )?;
                for &effect in Builtin::Read.spec().effects {
                    self.record(effect, condition, expression.span);
                }
            }
            CheckedExprKind::Classify(_) => {
                self.record(Effect::AiInvoke, condition, expression.span)
            }
            CheckedExprKind::Filter { predicate, .. } => {
                self.expression(&predicate.constant, condition)?;
            }
            CheckedExprKind::Integer(_)
            | CheckedExprKind::Float(_)
            | CheckedExprKind::Text(_)
            | CheckedExprKind::Bool(_)
            | CheckedExprKind::Variable(_)
            | CheckedExprKind::GuardedSlot(_) => {}
            CheckedExprKind::WrapperAccess(access) => {
                self.expression(&access.target, condition)?;
            }
            CheckedExprKind::ModelField(projection) => {
                self.expression(&projection.target, condition)?;
            }
            CheckedExprKind::OptionalValue { value, .. } => {
                if let Some(value) = value {
                    self.expression(value, condition)?;
                }
            }
            CheckedExprKind::ModelListLiteral { items, .. } => {
                for item in items {
                    self.expression(item, condition)?;
                }
            }
            CheckedExprKind::ModelConstruction(construction) => {
                for field in &construction.fields {
                    self.expression(&field.value, condition)?;
                }
            }
            CheckedExprKind::Interpolated(parts) => {
                for part in parts {
                    if let TextPart::Value(value) = part {
                        self.expression(value, condition)?;
                    }
                }
            }
            CheckedExprKind::List(items) => {
                for item in items {
                    self.expression(item, condition)?;
                }
            }
            CheckedExprKind::Index { .. } | CheckedExprKind::Binary { .. } => {
                self.operator_chain(expression, condition)?;
            }
            CheckedExprKind::Unary { operand, .. } => {
                self.expression(operand, condition)?;
            }
            CheckedExprKind::Call { callee, args } => {
                for argument in args {
                    self.expression(argument, condition)?;
                }
                let target = if *callee == Builtin::Save
                    && args
                        .first()
                        .is_some_and(|arg| matches!(arg.ty, crate::Type::Table(_)))
                {
                    TableTarget::Write
                } else {
                    TableTarget::Untyped
                };
                (self.visit_call)(self.frame, *callee, args, expression.span, target)?;
                for &effect in callee.spec().effects {
                    self.record(effect, condition, expression.span);
                }
            }
            CheckedExprKind::FunctionCall { callee, args } => {
                for argument in args {
                    self.expression(argument, condition)?;
                }
                self.call(*callee, condition, expression.span)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FileId, SourceFile, check_program, lower_program, parse_program, resolve_program};

    fn analyze(text: &str) -> Vec<Requirement> {
        let source =
            SourceFile::from_bytes(FileId::new(1), "test.abs".into(), text.as_bytes().to_vec())
                .unwrap();
        let checked =
            check_program(resolve_program(lower_program(parse_program(&source).unwrap())).unwrap())
                .unwrap();
        let requirements = analyze_effects(&checked).unwrap();
        for requirement in &requirements {
            assert!(source.slice(requirement.origin).is_some());
        }
        requirements
    }

    fn conditions(text: &str) -> Vec<(Effect, Condition)> {
        analyze(text)
            .iter()
            .map(|requirement| (requirement.effect, requirement.condition))
            .collect()
    }

    #[test]
    fn function_root_distinguishes_direct_and_conditional_requirements() {
        let text = "fn hidden():\n    ask int n\n    return n\nfn conditional(flag):\n    if flag:\n        return hidden()\n    return 0\nfn both() -> int:\n    conditional(false) + hidden()\nfn pure() -> int:\n    7\nshow 9";
        let source =
            SourceFile::from_bytes(FileId::new(1), "test.abs".into(), text.as_bytes().to_vec())
                .unwrap();
        let program =
            check_program(resolve_program(lower_program(parse_program(&source).unwrap())).unwrap())
                .unwrap();
        for (index, condition) in [
            (0, Condition::Always),
            (1, Condition::May),
            (2, Condition::Always),
        ] {
            let requirements =
                analyze_function_effects(&program, &program.functions()[index]).unwrap();
            assert_eq!(requirements.len(), 1);
            assert_eq!(requirements[0].effect, Effect::ConsoleRead);
            assert_eq!(requirements[0].condition, condition);
        }
        assert!(
            analyze_function_effects(&program, &program.functions()[3])
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            analyze_effects(&program).unwrap()[0].effect,
            Effect::ConsoleWrite
        );
    }

    #[test]
    fn function_root_rejects_a_foreign_checked_declaration() {
        let compile = || {
            let source = SourceFile::from_bytes(
                FileId::new(1),
                "test.abs".into(),
                b"fn f() -> int:\n    7".to_vec(),
            )
            .unwrap();
            check_program(resolve_program(lower_program(parse_program(&source).unwrap())).unwrap())
                .unwrap()
        };
        let program = compile();
        let foreign = compile();
        assert_eq!(
            analyze_function_effects(&program, &foreign.functions()[0])
                .unwrap_err()
                .code,
            DiagnosticCode::InternalError
        );
    }

    #[test]
    fn pure_and_empty_programs_require_no_host_effects() {
        for text in [
            "",
            "a = 10 + 20",
            "total = len([1, 2])\nx = total + 1",
            "fn f():\n    return 1\nx = f()",
        ] {
            assert!(analyze(text).is_empty(), "{text}");
        }
    }

    #[test]
    fn summarizes_console_effects_with_known_targets_and_spans() {
        let requirements = analyze("show 1\nshow 2\nask nome");
        assert_eq!(requirements.len(), 2);
        assert_eq!(requirements[0].effect, Effect::ConsoleRead);
        assert_eq!(requirements[0].target, EffectTarget::Stdin);
        assert_eq!(requirements[0].origin.start_byte(), 14);
        assert_eq!(requirements[1].effect, Effect::ConsoleWrite);
        assert_eq!(requirements[1].target, EffectTarget::Stdout);
        assert_eq!(requirements[1].origin.start_byte(), 0);
        assert!(
            requirements
                .iter()
                .all(|requirement| requirement.condition == Condition::Always)
        );
    }

    #[test]
    fn distinguishes_ask_with_and_without_prompt() {
        assert_eq!(
            conditions("ask nome"),
            vec![(Effect::ConsoleRead, Condition::Always)]
        );
        assert_eq!(
            conditions("ask int idade = \"Idade? \""),
            vec![
                (Effect::ConsoleRead, Condition::Always),
                (Effect::ConsoleWrite, Condition::Always),
            ]
        );
    }

    #[test]
    fn includes_effects_of_unselected_branches_and_empty_loops() {
        assert_eq!(
            conditions("if false:\n    ask nome\nelse if false:\n    show 1"),
            vec![
                (Effect::ConsoleRead, Condition::May),
                (Effect::ConsoleWrite, Condition::May),
            ]
        );
        assert_eq!(
            conditions("int itens = []\nfor item in itens:\n    ask int numero"),
            vec![(Effect::ConsoleRead, Condition::May)]
        );
    }

    #[test]
    fn includes_branch_conditions_and_short_circuit_operands() {
        let source =
            "fn teste():\n    ask bool resposta\n    return resposta\nif teste():\n    show 1";
        assert_eq!(
            conditions(source),
            vec![
                (Effect::ConsoleRead, Condition::Always),
                (Effect::ConsoleWrite, Condition::May)
            ]
        );
        let source = "fn teste():\n    ask bool resposta\n    return resposta\nx = false and teste()\ny = true or teste()";
        assert_eq!(
            conditions(source),
            vec![(Effect::ConsoleRead, Condition::May)]
        );
        let source = "fn teste():\n    ask bool resposta\n    return resposta\nif true:\n    x = 1\nelse if teste():\n    y = 2";
        assert_eq!(
            conditions(source),
            vec![(Effect::ConsoleRead, Condition::May)]
        );
    }

    #[test]
    fn long_logical_spine_retains_conditional_effects() {
        let text = format!(
            "fn teste():\n    ask bool resposta\n    return resposta\nx = false{} and teste()",
            " and true".repeat(125)
        );
        assert_eq!(
            conditions(&text),
            vec![(Effect::ConsoleRead, Condition::May)]
        );
    }

    #[test]
    fn follows_calls_transitively_but_excludes_unused_declarations() {
        let source = "fn nao_usada():\n    ask nome\nfn a():\n    b()\nfn b():\n    c()\nfn c():\n    show 42\na()";
        assert_eq!(
            conditions(source),
            vec![(Effect::ConsoleWrite, Condition::Always)]
        );
        assert!(analyze("fn nao_usada():\n    ask nome").is_empty());
    }

    #[test]
    fn upgrades_conditional_routes_when_a_later_transitive_call_is_unconditional() {
        let source = "fn a():\n    ask nome\nfn b():\n    a()\nif false:\n    a()\nb()";
        assert_eq!(
            conditions(source),
            vec![(Effect::ConsoleRead, Condition::Always)]
        );
        let source =
            "fn leitura():\n    ask nome\nfn chamada():\n    leitura()\nif true:\n    chamada()";
        assert_eq!(
            conditions(source),
            vec![(Effect::ConsoleRead, Condition::May)]
        );
    }

    #[test]
    fn visits_calls_in_arguments_and_all_expression_and_statement_positions() {
        let head = "fn numero():\n    ask int n\n    return n\n";
        for body in [
            "x = numero()",
            "x = -numero()",
            "x = 1 + numero()",
            "x = [numero()]",
            "x = [1][numero()]",
            "x = [1]\nx[numero()] = 2",
            "x = [1]\nx[0] = numero()",
            "x = len([numero()])",
            "for item in [numero()]:\n    x = item",
            "fn outra():\n    return numero()\nx = outra()",
        ] {
            assert_eq!(
                conditions(&format!("{head}{body}")),
                vec![(Effect::ConsoleRead, Condition::Always)],
                "{body}"
            );
        }
        let source =
            "fn prompt():\n    show \"mensagem\"\n    return \"Nome? \"\nask nome = prompt()";
        assert_eq!(
            conditions(source),
            vec![
                (Effect::ConsoleRead, Condition::Always),
                (Effect::ConsoleWrite, Condition::Always)
            ]
        );
    }

    #[test]
    fn discovers_prompt_function_even_when_ask_already_requires_both_effects() {
        let text = "fn prompt():\n    show 1\n    return \"Nome? \"\nask nome = prompt()";
        let source =
            SourceFile::from_bytes(FileId::new(1), "test.abs".into(), text.as_bytes().to_vec())
                .unwrap();
        let checked =
            check_program(resolve_program(lower_program(parse_program(&source).unwrap())).unwrap())
                .unwrap();
        let mut analysis = Analysis {
            visit_call: |_: Option<FunctionId>,
                         _: Builtin,
                         _: &[CheckedExpr],
                         _: Span,
                         _: TableTarget| Ok(()),
            frame: None,
            requirements: [None; 5],
            reachability: vec![None; checked.functions().len()],
            pending: VecDeque::new(),
        };
        analysis
            .block(checked.statements(), Condition::Always)
            .unwrap();
        assert_eq!(analysis.reachability, vec![Some(Condition::Always)]);
        assert_eq!(analysis.pending.len(), 1);
    }

    #[test]
    fn marks_statements_after_possible_returns_as_conditional() {
        let source = "fn f(parar):\n    if parar:\n        return 0\n    ask int n\n    return n\nx = f(true)";
        assert_eq!(
            conditions(source),
            vec![(Effect::ConsoleRead, Condition::May)]
        );
    }

    #[test]
    fn analysis_does_not_depend_on_runtime_success_or_an_input_host() {
        let source = "x = 1 / 0\nask int idade";
        assert_eq!(
            conditions(source),
            vec![(Effect::ConsoleRead, Condition::Always)]
        );
    }

    #[test]
    fn handles_long_shared_call_graph_without_expanding_runtime_paths() {
        use std::fmt::Write as _;
        const LENGTH: usize = 256;
        let mut text = String::new();
        for index in 0..LENGTH {
            writeln!(text, "fn f{index}():").unwrap();
            if index + 1 < LENGTH {
                writeln!(text, "    f{}()\n    f{}()", index + 1, index + 1).unwrap();
            } else {
                writeln!(text, "    show 1").unwrap();
            }
        }
        text.push_str("f0()");
        assert_eq!(
            conditions(&text),
            vec![(Effect::ConsoleWrite, Condition::Always)]
        );
    }
}
