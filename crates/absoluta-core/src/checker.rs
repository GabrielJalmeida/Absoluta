use crate::diag::{Diagnostic, DiagnosticCode};
use crate::intent::Builtin;
use crate::resolve::{
    AssignmentKind, ResolvedExpr, ResolvedExprKind, ResolvedProgram, ResolvedStmt,
    ResolvedStmtKind, SlotId,
};
use crate::source::Span;
use crate::syntax::{BinaryOp, UnaryOp};
use crate::types::Type;

#[derive(Debug, PartialEq, Eq)]
pub struct CheckedProgram {
    statements: Vec<CheckedStmt>,
    slot_types: Vec<Type>,
}

impl CheckedProgram {
    pub fn statements(&self) -> &[CheckedStmt] {
        &self.statements
    }

    pub fn slot_types(&self) -> &[Type] {
        &self.slot_types
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct CheckedStmt {
    pub kind: CheckedStmtKind,
    pub span: Span,
}

#[derive(Debug, PartialEq, Eq)]
pub enum CheckedStmtKind {
    Assignment {
        slot: SlotId,
        action: AssignmentKind,
        name_span: Span,
        value: CheckedExpr,
    },

    Call(CheckedExpr),
}

#[derive(Debug, PartialEq, Eq)]
pub struct CheckedExpr {
    pub kind: CheckedExprKind,
    pub ty: Type,
    pub span: Span,
}

#[derive(Debug, PartialEq, Eq)]
pub enum CheckedExprKind {
    Integer(i64),
    Text(String),
    Bool(bool),
    Variable(SlotId),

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
}

struct TypeChecker {
    slot_types: Vec<Type>,
}

pub fn check_program(program: ResolvedProgram) -> Result<CheckedProgram, Diagnostic> {
    let mut checker = TypeChecker {
        slot_types: Vec::new(),
    };

    let statements = program
        .statements
        .into_iter()
        .map(|statement| checker.statement(statement))
        .collect::<Result<Vec<_>, _>>()?;

    if checker.slot_types.len() != program.slot_count {
        return Err(internal_error("inconsistent slot count", None));
    }

    Ok(CheckedProgram {
        statements,
        slot_types: checker.slot_types,
    })
}

impl TypeChecker {
    fn statement(&mut self, statement: ResolvedStmt) -> Result<CheckedStmt, Diagnostic> {
        let kind = match statement.kind {
            ResolvedStmtKind::Assignment {
                slot,
                action,
                name_span,
                value,
            } => {
                let value = self.expression(value)?;

                if value.ty == Type::Unit {
                    return Err(type_error("cannot assign a Unit value", value.span));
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

            ResolvedStmtKind::Call(expression) => {
                let expression = self.expression(expression)?;

                if !matches!(&expression.kind, CheckedExprKind::Call { .. }) {
                    return Err(internal_error(
                        "expected call expression",
                        Some(expression.span),
                    ));
                }

                CheckedStmtKind::Call(expression)
            }
        };

        Ok(CheckedStmt {
            kind,
            span: statement.span,
        })
    }

    fn slot_type(&self, slot: SlotId, span: Span) -> Result<Type, Diagnostic> {
        self.slot_types
            .get(slot.index())
            .copied()
            .ok_or_else(|| internal_error("invalid variable slot", Some(span)))
    }

    fn expression(&self, expression: ResolvedExpr) -> Result<CheckedExpr, Diagnostic> {
        let ResolvedExpr { kind, span } = expression;

        let (kind, ty) = match kind {
            ResolvedExprKind::Integer(digits) => {
                let value = digits
                    .parse::<i64>()
                    .map_err(|_| type_error("integer literal out of range", span))?;

                (CheckedExprKind::Integer(value), Type::Int)
            }

            ResolvedExprKind::Text(value) => (CheckedExprKind::Text(value), Type::Text),

            ResolvedExprKind::Bool(value) => (CheckedExprKind::Bool(value), Type::Bool),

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

            ResolvedExprKind::Binary { op, left, right } => {
                let left = self.expression(*left)?;
                let right = self.expression(*right)?;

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

                (
                    CheckedExprKind::Binary {
                        op,
                        left: Box::new(left),
                        right: Box::new(right),
                    },
                    ty,
                )
            }

            ResolvedExprKind::Call { callee, args } => {
                let args = args
                    .into_iter()
                    .map(|argument| self.expression(argument))
                    .collect::<Result<Vec<_>, _>>()?;

                let ty = match callee {
                    Builtin::Show => {
                        let [argument] = args.as_slice() else {
                            return Err(Diagnostic::error(
                                DiagnosticCode::InvalidSignature,
                                "show expects exactly one argument",
                                Some(span),
                            ));
                        };

                        if !argument.ty.is_printable() {
                            return Err(Diagnostic::error(
                                DiagnosticCode::InvalidSignature,
                                "show expects Int, Text or Bool",
                                Some(argument.span),
                            ));
                        }

                        Type::Unit
                    }
                };

                (CheckedExprKind::Call { callee, args }, ty)
            }
        };

        Ok(CheckedExpr { kind, ty, span })
    }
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
    fn defers_runtime_arithmetic_errors() {
        assert!(check("x = 10 / 0").is_ok());

        assert!(check("x = 9223372036854775807 + 1").is_ok());
    }
}
