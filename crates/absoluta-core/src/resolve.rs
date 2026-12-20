use std::collections::HashMap;

use crate::diag::{Diagnostic, DiagnosticCode};
use crate::intent::Builtin;
use crate::lower::{LoweredExpr, LoweredExprKind, LoweredProgram, LoweredStmt, LoweredStmtKind};
use crate::source::Span;
use crate::syntax::{BinaryOp, UnaryOp};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotId(usize);

impl SlotId {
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
    pub statements: Vec<ResolvedStmt>,
    pub slot_count: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ResolvedStmt {
    pub kind: ResolvedStmtKind,
    pub span: Span,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ResolvedStmtKind {
    Assignment {
        slot: SlotId,
        action: AssignmentKind,
        name_span: Span,
        value: ResolvedExpr,
    },

    Call(ResolvedExpr),
}

#[derive(Debug, PartialEq, Eq)]
pub struct ResolvedExpr {
    pub kind: ResolvedExprKind,
    pub span: Span,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ResolvedExprKind {
    Integer(String),
    Text(String),
    Bool(bool),

    Variable(SlotId),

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
}

struct Resolver {
    slots: HashMap<String, SlotId>,
}

pub fn resolve_program(program: LoweredProgram) -> Result<ResolvedProgram, Diagnostic> {
    let mut resolver = Resolver {
        slots: HashMap::new(),
    };

    let statements = program
        .statements
        .into_iter()
        .map(|statement| resolver.statement(statement))
        .collect::<Result<Vec<_>, _>>()?;

    Ok(ResolvedProgram {
        statements,
        slot_count: resolver.slots.len(),
    })
}

impl Resolver {
    fn statement(&mut self, statement: LoweredStmt) -> Result<ResolvedStmt, Diagnostic> {
        let kind = match statement.kind {
            LoweredStmtKind::Binding {
                name,
                name_span,
                value,
            } => {
                if Builtin::lookup(&name).is_some() {
                    return Err(Diagnostic::error(
                        DiagnosticCode::NameConflict,
                        format!("cannot assign to builtin '{name}'"),
                        Some(name_span),
                    ));
                }

                let value = self.expression(value)?;

                let (slot, action) = match self.slots.get(&name).copied() {
                    Some(slot) => (slot, AssignmentKind::Update),

                    None => {
                        let slot = SlotId(self.slots.len());

                        self.slots.insert(name, slot);

                        (slot, AssignmentKind::Create)
                    }
                };

                ResolvedStmtKind::Assignment {
                    slot,
                    action,
                    name_span,
                    value,
                }
            }

            LoweredStmtKind::Call(expression) => {
                ResolvedStmtKind::Call(self.expression(expression)?)
            }
        };

        Ok(ResolvedStmt {
            kind,
            span: statement.span,
        })
    }

    fn expression(&self, expression: LoweredExpr) -> Result<ResolvedExpr, Diagnostic> {
        let LoweredExpr { kind, span } = expression;

        let kind = match kind {
            LoweredExprKind::Integer(value) => ResolvedExprKind::Integer(value),

            LoweredExprKind::Text(value) => ResolvedExprKind::Text(value),

            LoweredExprKind::Bool(value) => ResolvedExprKind::Bool(value),

            LoweredExprKind::Name(name) => {
                let slot = self.slots.get(&name).copied().ok_or_else(|| {
                    Diagnostic::error(
                        DiagnosticCode::UndefinedName,
                        format!("undefined variable '{name}'"),
                        Some(span),
                    )
                })?;

                ResolvedExprKind::Variable(slot)
            }

            LoweredExprKind::Unary { op, operand } => ResolvedExprKind::Unary {
                op,

                operand: Box::new(self.expression(*operand)?),
            },

            LoweredExprKind::Binary { op, left, right } => ResolvedExprKind::Binary {
                op,

                left: Box::new(self.expression(*left)?),

                right: Box::new(self.expression(*right)?),
            },

            LoweredExprKind::Call { callee, args } => {
                let builtin = Builtin::lookup(&callee).ok_or_else(|| {
                    if self.slots.contains_key(&callee) {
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
                    }
                })?;

                let args = args
                    .into_iter()
                    .map(|argument| self.expression(argument))
                    .collect::<Result<Vec<_>, _>>()?;

                ResolvedExprKind::Call {
                    callee: builtin,
                    args,
                }
            }
        };

        Ok(ResolvedExpr { kind, span })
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
}
