use crate::source::Span;
use crate::syntax::{BinaryOp, Expr, ExprKind, Program, Stmt, StmtKind, UnaryOp};

#[derive(Debug, PartialEq, Eq)]
pub struct LoweredProgram {
    pub statements: Vec<LoweredStmt>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct LoweredStmt {
    pub kind: LoweredStmtKind,
    pub span: Span,
}

#[derive(Debug, PartialEq, Eq)]
pub enum LoweredStmtKind {
    Binding {
        name: String,
        name_span: Span,
        value: LoweredExpr,
    },

    Call(LoweredExpr),
}

#[derive(Debug, PartialEq, Eq)]
pub struct LoweredExpr {
    pub kind: LoweredExprKind,
    pub span: Span,
}

#[derive(Debug, PartialEq, Eq)]
pub enum LoweredExprKind {
    Integer(String),
    Text(String),
    Bool(bool),
    Name(String),

    Unary {
        op: UnaryOp,
        operand: Box<LoweredExpr>,
    },

    Binary {
        op: BinaryOp,
        left: Box<LoweredExpr>,
        right: Box<LoweredExpr>,
    },

    Call {
        callee: String,
        args: Vec<LoweredExpr>,
    },
}

pub fn lower_program(program: Program) -> LoweredProgram {
    LoweredProgram {
        statements: program
            .statements
            .into_iter()
            .map(lower_statement)
            .collect(),
    }
}

fn lower_statement(statement: Stmt) -> LoweredStmt {
    let kind = match statement.kind {
        StmtKind::Binding {
            name,
            name_span,
            value,
        } => LoweredStmtKind::Binding {
            name,
            name_span,
            value: lower_expression(value),
        },

        StmtKind::Call(expression) => LoweredStmtKind::Call(lower_expression(expression)),
    };

    LoweredStmt {
        kind,
        span: statement.span,
    }
}

fn lower_expression(expression: Expr) -> LoweredExpr {
    let Expr { kind, span } = expression;

    let kind = match kind {
        ExprKind::Integer(value) => LoweredExprKind::Integer(value),

        ExprKind::Text(value) => LoweredExprKind::Text(value),

        ExprKind::Bool(value) => LoweredExprKind::Bool(value),

        ExprKind::Name(name) => LoweredExprKind::Name(name),

        ExprKind::Unary { op, operand } => LoweredExprKind::Unary {
            op,
            operand: Box::new(lower_expression(*operand)),
        },

        ExprKind::Binary { op, left, right } => LoweredExprKind::Binary {
            op,
            left: Box::new(lower_expression(*left)),
            right: Box::new(lower_expression(*right)),
        },

        ExprKind::Group(inner) => {
            return lower_expression(*inner);
        }

        ExprKind::Call { callee, args, .. } => LoweredExprKind::Call {
            callee,
            args: args.into_iter().map(lower_expression).collect(),
        },
    };

    LoweredExpr { kind, span }
}

#[cfg(test)]
mod tests {
    #[test]
    fn normalizes_command_and_regular_expressions() {
        let program = lower("show 10 + 10\nshow(10 + 10)");

        assert_eq!(program.statements.len(), 2);

        for statement in program.statements {
            let LoweredStmtKind::Call(call) = statement.kind else {
                panic!("expected call");
            };

            let LoweredExprKind::Call { callee, args } = call.kind else {
                panic!("expected call expression");
            };

            assert_eq!(callee, "show");
            assert_eq!(args.len(), 1);

            let LoweredExprKind::Binary { op, left, right } = &args[0].kind else {
                panic!("expected binary expression");
            };

            assert_eq!(*op, BinaryOp::Add);

            assert_eq!(left.kind, LoweredExprKind::Integer("10".to_string()));

            assert_eq!(right.kind, LoweredExprKind::Integer("10".to_string()));
        }
    }

    use super::*;
    use crate::parser::parse_program;
    use crate::source::{FileId, SourceFile};

    fn lower(text: &str) -> LoweredProgram {
        let source = SourceFile::from_bytes(
            FileId::new(1),
            "test.abs".to_string(),
            text.as_bytes().to_vec(),
        )
        .unwrap();

        let program = parse_program(&source).unwrap();

        lower_program(program)
    }

    #[test]
    fn normalizes_both_call_styles() {
        let program = lower("show nome\nshow(nome)");

        let LoweredStmtKind::Call(first) = &program.statements[0].kind else {
            panic!("expected call");
        };

        let LoweredStmtKind::Call(second) = &program.statements[1].kind else {
            panic!("expected call");
        };

        let LoweredExprKind::Call {
            callee: first_name,
            args: first_args,
        } = &first.kind
        else {
            panic!("expected call expression");
        };

        let LoweredExprKind::Call {
            callee: second_name,
            args: second_args,
        } = &second.kind
        else {
            panic!("expected call expression");
        };

        assert_eq!(first_name, second_name);
        assert_eq!(first_args.len(), 1);
        assert_eq!(second_args.len(), 1);
        assert_eq!(first_args[0].kind, second_args[0].kind);

        assert_eq!(first_name, "show");
    }

    #[test]
    fn removes_groups_and_preserves_inner_span() {
        let program = lower("x = ((10))");

        let LoweredStmtKind::Binding { value, .. } = &program.statements[0].kind else {
            panic!("expected binding");
        };

        assert_eq!(value.kind, LoweredExprKind::Integer("10".to_string()));

        assert_eq!(value.span.start_byte(), 6);
        assert_eq!(value.span.end_byte(), 8);
    }

    #[test]
    fn preserves_grouped_arithmetic_precedence() {
        let program = lower("x = (10 + 5) * 2");

        let LoweredStmtKind::Binding { value, .. } = &program.statements[0].kind else {
            panic!("expected binding");
        };

        let LoweredExprKind::Binary { op, left, .. } = &value.kind else {
            panic!("expected binary expression");
        };

        assert_eq!(*op, BinaryOp::Multiply);

        assert!(matches!(
            &left.kind,
            LoweredExprKind::Binary {
                op: BinaryOp::Add,
                ..
            }
        ));
    }

    #[test]
    fn preserves_nested_calls() {
        let program = lower("resultado = custom(dobro(21))");

        let LoweredStmtKind::Binding { value, .. } = &program.statements[0].kind else {
            panic!("expected binding");
        };

        let LoweredExprKind::Call { callee, args } = &value.kind else {
            panic!("expected call");
        };

        assert_eq!(callee, "custom");
        assert_eq!(args.len(), 1);

        let LoweredExprKind::Call { callee, args } = &args[0].kind else {
            panic!("expected nested call");
        };

        assert_eq!(callee, "dobro");

        assert_eq!(args[0].kind, LoweredExprKind::Integer("21".to_string()));
    }

    #[test]
    fn preserves_large_integer_literal() {
        let program = lower("x = -9223372036854775808");

        let LoweredStmtKind::Binding { value, .. } = &program.statements[0].kind else {
            panic!("expected binding");
        };

        let LoweredExprKind::Unary { op, operand } = &value.kind else {
            panic!("expected unary expression");
        };

        assert_eq!(*op, UnaryOp::Negate);

        assert_eq!(
            operand.kind,
            LoweredExprKind::Integer("9223372036854775808".to_string())
        );
    }

    #[test]
    fn preserves_text_and_boolean_literals() {
        let program = lower("x = \"Gabriel\"\ny = true");

        let LoweredStmtKind::Binding { value, .. } = &program.statements[0].kind else {
            panic!("expected binding");
        };

        assert_eq!(value.kind, LoweredExprKind::Text("Gabriel".to_string()));

        let LoweredStmtKind::Binding { value, .. } = &program.statements[1].kind else {
            panic!("expected binding");
        };

        assert_eq!(value.kind, LoweredExprKind::Bool(true));
    }

    #[test]
    fn lowers_empty_program() {
        let program = lower("");

        assert!(program.statements.is_empty());
    }
}
