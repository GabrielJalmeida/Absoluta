use crate::source::Span;
use crate::syntax::{
    BinaryOp, ColumnDecl, Expr, ExprKind, ListActionKind, ModelBinding, ModelConstruction,
    ModelDecl, ModelFieldAccess, ModelListBinding, ModelValueBinding, NamedArgument,
    NominalWrapperBinding, Parameter, Program, ScalarType, SignatureAnnotation, Stmt, StmtKind,
    TextPart, TypeAnnotation, UnaryOp, WrapperBinding,
};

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
pub struct LoweredFunction {
    pub name: String,
    pub name_span: Span,
    pub parameters: Vec<Parameter>,
    pub return_type: Option<SignatureAnnotation>,
    pub body: Vec<LoweredStmt>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum LoweredStmtKind {
    Ask {
        annotation: Option<ScalarType>,
        name: String,
        name_span: Span,
        prompt: Option<Box<LoweredExpr>>,
    },
    WrapperBinding(Box<WrapperBinding<LoweredExpr>>),
    NominalWrapperBinding(Box<NominalWrapperBinding<LoweredExpr>>),
    Use(String),
    Model(Box<ModelDecl>),
    ModelBinding(Box<ModelBinding<LoweredExpr>>),
    ModelValueBinding(Box<ModelValueBinding<LoweredExpr>>),
    ModelListBinding(Box<ModelListBinding<LoweredExpr>>),
    Function(Box<LoweredFunction>),
    PublicFunction(Box<LoweredFunction>),
    Return(Option<Box<LoweredExpr>>),

    Binding {
        annotation: Option<TypeAnnotation>,
        name: String,
        name_span: Span,
        value: LoweredExpr,
    },

    IndexAssignment {
        name: String,
        name_span: Span,
        index: Box<LoweredExpr>,
        value: LoweredExpr,
    },

    ListAction {
        name: String,
        name_span: Span,
        action: ListActionKind,
        action_span: Span,
        argument: LoweredExpr,
    },

    Call(LoweredExpr),

    For {
        name: String,
        name_span: Span,
        iterable: LoweredExpr,
        body: Vec<LoweredStmt>,
    },

    If {
        branches: Vec<(LoweredExpr, Vec<LoweredStmt>)>,
        else_body: Option<Vec<LoweredStmt>>,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub struct LoweredExpr {
    pub kind: LoweredExprKind,
    pub span: Span,
}

#[derive(Debug, PartialEq, Eq)]
pub enum LoweredExprKind {
    Inspect {
        path: Box<LoweredExpr>,
        separator: Option<Box<LoweredExpr>>,
        sheet: Option<Box<LoweredExpr>>,
    },
    ShowDocument {
        name: String,
        name_span: Span,
        view: crate::syntax::DocumentView,
    },
    Integer(String),
    Float(String),
    Text(String),
    Interpolated(Vec<TextPart<LoweredExpr>>),
    Bool(bool),
    List(Vec<LoweredExpr>),
    Index {
        target: Box<LoweredExpr>,
        index: Box<LoweredExpr>,
    },
    Name(String),
    ModelField(Box<ModelFieldAccess<LoweredExpr>>),
    ModelConstruction(Box<ModelConstruction<LoweredExpr>>),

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

    TableRead {
        path: Box<LoweredExpr>,
        separator: Option<Box<LoweredExpr>>,
        columns: Vec<ColumnDecl>,
    },

    TableReadXlsx {
        path: Box<LoweredExpr>,
        sheet: Box<LoweredExpr>,
        columns: Vec<ColumnDecl>,
    },
    Filter {
        table: String,
        table_span: Span,
        predicate: Box<LoweredExpr>,
    },

    NamedCommand {
        callee: String,
        first: Box<LoweredExpr>,
        options: Vec<NamedArgument<LoweredExpr>>,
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
        StmtKind::Inspect {
            name,
            name_span,
            path,
            separator,
            sheet,
        } => LoweredStmtKind::Binding {
            annotation: None,
            name,
            name_span,
            value: LoweredExpr {
                kind: LoweredExprKind::Inspect {
                    path: Box::new(lower_expression(*path)),
                    separator: separator.map(|value| Box::new(lower_expression(*value))),
                    sheet: sheet.map(|value| Box::new(lower_expression(*value))),
                },
                span: statement.span,
            },
        },
        StmtKind::ShowDocument {
            name,
            name_span,
            view,
        } => LoweredStmtKind::Call(LoweredExpr {
            kind: LoweredExprKind::ShowDocument {
                name,
                name_span,
                view,
            },
            span: statement.span,
        }),
        StmtKind::ReadTable {
            name,
            name_span,
            path,
            separator,
            columns,
            ..
        } => LoweredStmtKind::Binding {
            annotation: None,
            name,
            name_span,
            value: LoweredExpr {
                kind: LoweredExprKind::TableRead {
                    path: Box::new(lower_expression(*path)),
                    separator: separator.map(|value| Box::new(lower_expression(*value))),
                    columns,
                },
                span: statement.span,
            },
        },
        StmtKind::ReadTableXlsx {
            name,
            name_span,
            path,
            sheet,
            columns,
            ..
        } => LoweredStmtKind::Binding {
            annotation: None,
            name,
            name_span,
            value: LoweredExpr {
                kind: LoweredExprKind::TableReadXlsx {
                    path: Box::new(lower_expression(*path)),
                    sheet: Box::new(lower_expression(*sheet)),
                    columns,
                },
                span: statement.span,
            },
        },
        StmtKind::Read {
            name,
            name_span,
            path,
            ..
        } => {
            // The binding surface and the regular builtin share the exact
            // same typed call, assignment semantics and effect gateway.
            LoweredStmtKind::Binding {
                annotation: None,
                name,
                name_span,
                value: LoweredExpr {
                    kind: LoweredExprKind::Call {
                        callee: "read".into(),
                        args: vec![lower_expression(*path)],
                    },
                    span: statement.span,
                },
            }
        }
        StmtKind::Ask {
            annotation,
            name,
            name_span,
            prompt,
        } => LoweredStmtKind::Ask {
            annotation,
            name,
            name_span,
            prompt: prompt.map(|value| Box::new(lower_expression(*value))),
        },
        StmtKind::NominalWrapperBinding(binding) => {
            LoweredStmtKind::NominalWrapperBinding(Box::new(NominalWrapperBinding {
                kind: binding.kind,
                name: binding.name,
                name_span: binding.name_span,
                init: binding.init.map(lower_expression),
            }))
        }
        StmtKind::WrapperBinding(binding) => {
            LoweredStmtKind::WrapperBinding(Box::new(WrapperBinding {
                kind: binding.kind,
                name: binding.name,
                name_span: binding.name_span,
                active: binding.active,
                payload: binding.payload.map(lower_expression),
            }))
        }
        StmtKind::Use(name) => LoweredStmtKind::Use(name),
        StmtKind::Model(model) => LoweredStmtKind::Model(model),
        StmtKind::ModelBinding(binding) => LoweredStmtKind::ModelBinding(Box::new(ModelBinding {
            model: binding.model,
            model_span: binding.model_span,
            name: binding.name,
            name_span: binding.name_span,
            fields: binding
                .fields
                .into_iter()
                .map(|field| NamedArgument {
                    name: field.name,
                    name_span: field.name_span,
                    value: lower_expression(field.value),
                })
                .collect(),
        })),
        StmtKind::ModelValueBinding(binding) => {
            LoweredStmtKind::ModelValueBinding(Box::new(ModelValueBinding {
                list: binding.list,
                model: binding.model,
                model_span: binding.model_span,
                name: binding.name,
                name_span: binding.name_span,
                value: lower_expression(binding.value),
            }))
        }
        StmtKind::ModelListBinding(binding) => {
            LoweredStmtKind::ModelListBinding(Box::new(ModelListBinding {
                model: binding.model,
                model_span: binding.model_span,
                name: binding.name,
                name_span: binding.name_span,
                items: binding.items.into_iter().map(lower_expression).collect(),
            }))
        }
        StmtKind::PublicFunction(function) => {
            LoweredStmtKind::PublicFunction(Box::new(LoweredFunction {
                name: function.name,
                name_span: function.name_span,
                parameters: function.parameters,
                return_type: function.return_type,
                body: function.body.into_iter().map(lower_statement).collect(),
            }))
        }
        StmtKind::Function(function) => LoweredStmtKind::Function(Box::new(LoweredFunction {
            name: function.name,
            name_span: function.name_span,
            parameters: function.parameters,
            return_type: function.return_type,
            body: function.body.into_iter().map(lower_statement).collect(),
        })),
        StmtKind::Return(value) => {
            LoweredStmtKind::Return(value.map(|value| Box::new(lower_expression(*value))))
        }
        StmtKind::ImplicitReturn(value) => {
            LoweredStmtKind::Return(Some(Box::new(lower_expression(*value))))
        }

        StmtKind::For {
            name,
            name_span,
            iterable,
            body,
        } => LoweredStmtKind::For {
            name,
            name_span,
            iterable: lower_expression(iterable),
            body: body.into_iter().map(lower_statement).collect(),
        },

        StmtKind::If {
            branches,
            else_body,
        } => LoweredStmtKind::If {
            branches: branches
                .into_iter()
                .map(|(condition, body)| {
                    (
                        lower_expression(condition),
                        body.into_iter().map(lower_statement).collect(),
                    )
                })
                .collect(),

            else_body: else_body.map(|body| body.into_iter().map(lower_statement).collect()),
        },

        StmtKind::Binding {
            annotation,
            name,
            name_span,
            value,
        } => LoweredStmtKind::Binding {
            annotation,
            name,
            name_span,
            value: lower_expression(value),
        },

        StmtKind::IndexAssignment {
            name,
            name_span,
            index,
            value,
        } => LoweredStmtKind::IndexAssignment {
            name,
            name_span,
            index: Box::new(lower_expression(*index)),
            value: lower_expression(value),
        },

        StmtKind::ListAction {
            name,
            name_span,
            action,
            action_span,
            argument,
        } => LoweredStmtKind::ListAction {
            name,
            name_span,
            action,
            action_span,
            argument: lower_expression(argument),
        },

        StmtKind::Call(expression) => LoweredStmtKind::Call(lower_expression(expression)),
    };

    LoweredStmt {
        kind,
        span: statement.span,
    }
}

// Pratt chains can contain many left-associated nodes even with a small
// parser-recursion limit. Preserve the tree and spans without a native
// lowering frame per operator. Right operands are still visited in order.
fn lower_expression(mut expression: Expr) -> LoweredExpr {
    enum Pending {
        Binary(BinaryOp, Box<Expr>, Span),
        Index(Box<Expr>, Span),
        ModelField(String, Span, Span),
        Unary(UnaryOp, Span),
    }

    let mut pending = Vec::new();
    let mut lowered = loop {
        let Expr { kind, span } = expression;
        let kind = match kind {
            ExprKind::Binary { op, left, right } => {
                pending.push(Pending::Binary(op, right, span));
                expression = *left;
                continue;
            }
            ExprKind::Index { target, index } => {
                pending.push(Pending::Index(index, span));
                expression = *target;
                continue;
            }
            ExprKind::Unary { op, operand } => {
                pending.push(Pending::Unary(op, span));
                expression = *operand;
                continue;
            }
            ExprKind::ModelField(access) => {
                pending.push(Pending::ModelField(access.field, access.field_span, span));
                expression = *access.target;
                continue;
            }
            ExprKind::Group(inner) => {
                expression = *inner;
                continue;
            }
            ExprKind::Integer(value) => LoweredExprKind::Integer(value),
            ExprKind::Float(value) => LoweredExprKind::Float(value),

            ExprKind::Text(value) => LoweredExprKind::Text(value),

            ExprKind::Interpolated(parts) => LoweredExprKind::Interpolated(
                parts
                    .into_iter()
                    .map(|part| match part {
                        TextPart::Literal(value) => TextPart::Literal(value),
                        TextPart::Value(expression) => {
                            TextPart::Value(lower_expression(expression))
                        }
                    })
                    .collect(),
            ),

            ExprKind::Bool(value) => LoweredExprKind::Bool(value),

            ExprKind::List(items) => {
                LoweredExprKind::List(items.into_iter().map(lower_expression).collect())
            }

            ExprKind::Name(name) => LoweredExprKind::Name(name),
            ExprKind::ModelConstruction(construction) => {
                LoweredExprKind::ModelConstruction(Box::new(ModelConstruction {
                    model: construction.model,
                    model_span: construction.model_span,
                    fields: construction
                        .fields
                        .into_iter()
                        .map(|field| NamedArgument {
                            name: field.name,
                            name_span: field.name_span,
                            value: lower_expression(field.value),
                        })
                        .collect(),
                }))
            }

            ExprKind::Filter {
                table,
                table_span,
                predicate,
            } => LoweredExprKind::Filter {
                table,
                table_span,
                predicate: Box::new(lower_expression(*predicate)),
            },

            ExprKind::NamedCommand {
                callee,
                first,
                options,
            } => LoweredExprKind::NamedCommand {
                callee,
                first: Box::new(lower_expression(*first)),
                options: options
                    .into_iter()
                    .map(|option| NamedArgument {
                        name: option.name,
                        name_span: option.name_span,
                        value: lower_expression(option.value),
                    })
                    .collect(),
            },

            ExprKind::Call { callee, args, .. } => LoweredExprKind::Call {
                callee,
                args: args.into_iter().map(lower_expression).collect(),
            },
        };
        break LoweredExpr { kind, span };
    };

    while let Some(operation) = pending.pop() {
        let (kind, span) = match operation {
            Pending::Binary(op, right, span) => (
                LoweredExprKind::Binary {
                    op,
                    left: Box::new(lowered),
                    right: Box::new(lower_expression(*right)),
                },
                span,
            ),
            Pending::Index(index, span) => (
                LoweredExprKind::Index {
                    target: Box::new(lowered),
                    index: Box::new(lower_expression(*index)),
                },
                span,
            ),
            Pending::ModelField(field, field_span, span) => (
                LoweredExprKind::ModelField(Box::new(ModelFieldAccess {
                    target: Box::new(lowered),
                    field,
                    field_span,
                })),
                span,
            ),
            Pending::Unary(op, span) => (
                LoweredExprKind::Unary {
                    op,
                    operand: Box::new(lowered),
                },
                span,
            ),
        };
        lowered = LoweredExpr { kind, span };
    }
    lowered
}

#[cfg(test)]
mod tests {
    #[test]
    fn lowers_conditional_blocks() {
        let program = lower("if (true):\n    show 1\nelse:\n    show 2");

        let LoweredStmtKind::If {
            branches,
            else_body,
        } = &program.statements[0].kind
        else {
            panic!("expected conditional");
        };

        assert_eq!(branches.len(), 1);

        assert_eq!(branches[0].0.kind, LoweredExprKind::Bool(true));

        assert_eq!(branches[0].1.len(), 1);
        assert_eq!(else_body.as_ref().unwrap().len(), 1);
    }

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
    fn lowers_deep_left_chain_without_reassociation_or_span_changes() {
        let text = format!("x = 256{}", "-1".repeat(127));
        let program = lower(&text);
        let LoweredStmtKind::Binding { value, .. } = &program.statements[0].kind else {
            panic!("expected binding");
        };
        let mut node = value;
        for count in (1..=127).rev() {
            let LoweredExprKind::Binary { op, left, right } = &node.kind else {
                panic!("expected binary expression");
            };
            assert_eq!(*op, BinaryOp::Subtract);
            assert!(matches!(&right.kind, LoweredExprKind::Integer(value) if value == "1"));
            assert_eq!(node.span.start_byte(), 4);
            assert_eq!(node.span.end_byte(), 7 + count * 2);
            assert_eq!(right.span.end_byte(), node.span.end_byte());
            node = left;
        }
        assert!(matches!(&node.kind, LoweredExprKind::Integer(value) if value == "256"));
        assert_eq!((node.span.start_byte(), node.span.end_byte()), (4, 7));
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

    #[test]
    fn lowers_iteration_without_changing_element_names() {
        let program = lower("for n in [1, 2]:\n    show n");
        let LoweredStmtKind::For {
            name,
            iterable,
            body,
            ..
        } = &program.statements[0].kind
        else {
            panic!("expected lowered iteration");
        };
        assert_eq!(name, "n");
        assert!(matches!(&iterable.kind, LoweredExprKind::List(items) if items.len() == 2));
        assert_eq!(body.len(), 1);
    }

    #[test]
    fn lowers_interpolated_names_and_preserves_literal_parts() {
        let program = lower("show \"Olá {nome}\"");
        let LoweredStmtKind::Call(call) = &program.statements[0].kind else {
            panic!("expected call");
        };
        let LoweredExprKind::Call { args, .. } = &call.kind else {
            panic!("expected call expression");
        };
        let LoweredExprKind::Interpolated(parts) = &args[0].kind else {
            panic!("expected interpolated text");
        };
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0], TextPart::Literal("Olá ".to_string()));
        let TextPart::Value(name) = &parts[1] else {
            panic!("expected variable name");
        };
        assert_eq!(name.kind, LoweredExprKind::Name("nome".to_string()));
        assert_eq!(name.span.start_byte(), 12);
        assert_eq!(name.span.end_byte(), 16);
    }

    #[test]
    fn lowers_indexed_assignments_and_grouped_index_expressions() {
        let program = lower("numeros[(1)] = numeros[0]");
        let LoweredStmtKind::IndexAssignment {
            name, index, value, ..
        } = &program.statements[0].kind
        else {
            panic!("expected indexed assignment");
        };
        assert_eq!(name, "numeros");
        assert_eq!(index.kind, LoweredExprKind::Integer("1".to_string()));
        let LoweredExprKind::Index { target, index } = &value.kind else {
            panic!("expected indexed expression");
        };
        assert_eq!(target.kind, LoweredExprKind::Name("numeros".to_string()));
        assert_eq!(index.kind, LoweredExprKind::Integer("0".to_string()));
    }

    #[test]
    fn normalizes_explicit_and_implicit_returns_to_one_representation() {
        let program = lower(
            "fn simples(a, b):\n    return a * b\nfn avancada(int a, int b) -> int:\n    a * b",
        );
        for statement in program.statements {
            let LoweredStmtKind::Function(function) = statement.kind else {
                panic!("expected lowered function");
            };
            assert_eq!(function.parameters.len(), 2);
            let LoweredStmtKind::Return(Some(value)) = &function.body[0].kind else {
                panic!("expected normalized return");
            };
            let LoweredExprKind::Binary { op, left, right } = &value.kind else {
                panic!("expected binary expression");
            };
            assert_eq!(*op, BinaryOp::Multiply);
            assert_eq!(left.kind, LoweredExprKind::Name("a".to_string()));
            assert_eq!(right.kind, LoweredExprKind::Name("b".to_string()));
        }
    }

    #[test]
    fn preserves_bare_return_and_nested_return_spans() {
        let program =
            lower("fn parar(flag):\n    if flag:\n        return\n    show \"continuar\"");
        let LoweredStmtKind::Function(function) = &program.statements[0].kind else {
            panic!("expected function");
        };
        let LoweredStmtKind::If { branches, .. } = &function.body[0].kind else {
            panic!("expected if");
        };
        let returned = &branches[0].1[0];
        assert!(matches!(&returned.kind, LoweredStmtKind::Return(None)));
        assert_eq!(returned.span.end_byte() - returned.span.start_byte(), 6);
    }

    #[test]
    fn preserves_float_literal_text_and_span_until_checker() {
        let program = lower("x = 001.2500");
        let LoweredStmtKind::Binding { value, .. } = &program.statements[0].kind else {
            panic!("expected binding");
        };
        assert_eq!(value.kind, LoweredExprKind::Float("001.2500".into()));
        assert_eq!(value.span.start_byte(), 4);
        assert_eq!(value.span.end_byte(), 12);
    }

    #[test]
    fn lowers_ask_prompts_and_preserves_input_target_metadata() {
        let program = lower("ask int idade = (\"Idade: \" + \"anos: \")\nask nome");
        let LoweredStmtKind::Ask {
            annotation,
            name,
            prompt,
            ..
        } = &program.statements[0].kind
        else {
            panic!("expected ask");
        };
        assert_eq!(*annotation, Some(ScalarType::Int));
        assert_eq!(name, "idade");
        assert!(matches!(
            &prompt.as_ref().unwrap().kind,
            LoweredExprKind::Binary {
                op: BinaryOp::Add,
                ..
            }
        ));
        assert!(matches!(
            &program.statements[1].kind,
            LoweredStmtKind::Ask { prompt: None, .. }
        ));
    }
}
