//! F4c.2a: contextual syntax, lowering and isolated static checks.
//! No checked program containing a table operation can reach the runtime yet.
use absoluta_core::table::{Cell, ColumnSpec, Schema, Separator, read_csv};
use absoluta_core::{
    BinaryOp, CheckedExprKind, DiagnosticCode, ExprKind, FileId, LoweredExpr, LoweredExprKind,
    LoweredStmtKind, ScalarType, SourceFile, StmtKind, TokenKind, Type, check_program,
    check_table_columns, check_table_equality, lex, lower_program, parse_program, resolve_program,
};

const SOURCE: &str = "read clientes from: \"entrada/clientes.csv\" separator: \";\" columns:\n    text id\n    int idade\n    float altura\n    bool ativo\n\nativos = filter clientes where ativo == true\nshow len(ativos)";

fn source(text: &str) -> SourceFile {
    SourceFile::from_bytes(FileId::new(1), "table.abs".into(), text.as_bytes().to_vec()).unwrap()
}

fn schema() -> Schema {
    Schema::new(vec![
        ColumnSpec {
            name: "id".into(),
            kind: ScalarType::Text,
        },
        ColumnSpec {
            name: "idade".into(),
            kind: ScalarType::Int,
        },
        ColumnSpec {
            name: "altura".into(),
            kind: ScalarType::Float,
        },
        ColumnSpec {
            name: "ativo".into(),
            kind: ScalarType::Bool,
        },
    ])
    .unwrap()
}

fn predicate(text: &str) -> LoweredExpr {
    let script = format!("out = filter clientes where {text}");
    let mut program = lower_program(parse_program(&source(&script)).unwrap());
    let LoweredStmtKind::Binding { value, .. } = program.statements.remove(0).kind else {
        panic!("expected binding");
    };
    let LoweredExprKind::Filter { predicate, .. } = value.kind else {
        panic!("expected filter");
    };
    *predicate
}

#[test]
fn contextual_words_remain_identifiers() {
    for word in ["columns", "separator", "filter", "where"] {
        let tokens = lex(&source(word)).unwrap();
        assert_eq!(tokens[0].kind, TokenKind::Identifier);
    }
    let text = "columns = 1\nseparator = 2\nwhere = 3\nfilter = 4\nshow columns + separator + where + filter";
    let checked = check_program(
        resolve_program(lower_program(parse_program(&source(text)).unwrap())).unwrap(),
    )
    .unwrap();
    assert_eq!(checked.slot_types(), &[Type::Int; 4]);
    let text = "fn filter(int n) -> int:\n    n + 1\nshow filter(1)";
    assert!(
        check_program(
            resolve_program(lower_program(parse_program(&source(text)).unwrap())).unwrap()
        )
        .is_ok()
    );
}

#[test]
fn parses_column_block_separator_and_predicate_spans() {
    let file = source(SOURCE);
    let program = parse_program(&file).unwrap();
    assert_eq!(program.statements.len(), 3);
    let StmtKind::ReadTable {
        name,
        name_span,
        from_span,
        path,
        separator,
        columns,
    } = &program.statements[0].kind
    else {
        panic!("expected table read");
    };
    assert_eq!(name, "clientes");
    assert_eq!(file.slice(*name_span), Some("clientes"));
    assert_eq!(file.slice(*from_span), Some("from"));
    assert!(matches!(&path.kind, ExprKind::Text(path) if path == "entrada/clientes.csv"));
    assert!(matches!(&separator.as_ref().unwrap().kind, ExprKind::Text(text) if text == ";"));
    assert_eq!(columns.len(), 4);
    assert_eq!(columns[1].name, "idade");
    assert_eq!(columns[1].kind, ScalarType::Int);
    assert_eq!(file.slice(columns[1].type_span), Some("int"));
    assert_eq!(file.slice(columns[1].name_span), Some("idade"));
    let StmtKind::Binding { value, .. } = &program.statements[1].kind else {
        panic!("expected filtered binding");
    };
    let ExprKind::Filter {
        table,
        table_span,
        predicate,
    } = &value.kind
    else {
        panic!("expected where");
    };
    assert_eq!(table, "clientes");
    assert_eq!(file.slice(*table_span), Some("clientes"));
    assert_eq!(file.slice(predicate.span), Some("ativo == true"));
    assert!(matches!(
        &predicate.kind,
        ExprKind::Binary {
            op: BinaryOp::Equal,
            ..
        }
    ));
}

#[test]
fn columns_block_at_eof_and_nested_control_preserves_following_statements() {
    for text in [
        "read dados from: \"a.csv\" columns:\n    text id",
        "read dados from: \"a.csv\" columns:\r\n    text id\r\n",
        "read dados from: \"a.csv\" columns:\n    # comment\n    text id\n\n",
    ] {
        let program = parse_program(&source(text)).unwrap();
        assert_eq!(program.statements.len(), 1, "{text}");
        assert!(matches!(
            program.statements[0].kind,
            StmtKind::ReadTable { .. }
        ));
    }
    let text =
        "if true:\n    read dados from: \"a.csv\" columns:\n        text id\n    show 1\nshow 2";
    let program = parse_program(&source(text)).unwrap();
    assert_eq!(program.statements.len(), 2);
    let StmtKind::If { branches, .. } = &program.statements[0].kind else {
        panic!("expected if");
    };
    assert_eq!(branches[0].1.len(), 2);
    assert!(matches!(branches[0].1[0].kind, StmtKind::ReadTable { .. }));
    assert!(matches!(branches[0].1[1].kind, StmtKind::Call(_)));
}

#[test]
fn rejects_malformed_column_blocks_and_unknown_options() {
    for text in [
        "read dados from: \"a.csv\" columns:",
        "read dados from: \"a.csv\" columns: text id",
        "read dados from: \"a.csv\" columns:\ntext id",
        "read dados from: \"a.csv\" columns:\n    string id",
        "read dados from: \"a.csv\" columns:\n    text id,\n",
        "read dados from: \"a.csv\" columns:\n    text id; int n",
        "read dados from: \"a.csv\" columns:\n    text id = \"x\"",
        "read dados from: \"a.csv\" columns:\n    text",
        "read dados from: \"a.csv\" separator: \";\"",
        "read dados from: \"a.csv\" separator: \";\" separator: \"|\" columns:\n    text id",
        "read dados from: \"a.csv\" extra: true columns:\n    text id",
        "read dados from: \"a.csv\"columns:\n    text id",
        "out = filter clientes where",
    ] {
        assert_eq!(
            parse_program(&source(text)).unwrap_err().code,
            DiagnosticCode::UnexpectedSyntax,
            "{text}"
        );
    }
    let skipped_level = "read dados from: \"a.csv\" columns:\n        text id";
    assert_eq!(
        parse_program(&source(skipped_level)).unwrap_err().code,
        DiagnosticCode::InvalidIndentation
    );
}

#[test]
fn bounds_column_declarations() {
    let mut text = String::from("read dados from: \"a.csv\" columns:\n");
    for i in 0..129 {
        text.push_str(&format!("    text c{i}\n"));
    }
    let err = parse_program(&source(&text)).unwrap_err();
    assert_eq!(err.code, DiagnosticCode::UnexpectedSyntax);
    assert!(err.message.contains("column declaration limit"));
}

#[test]
fn preserves_text_read_binding_and_does_not_guess_csv_by_extension() {
    let program = parse_program(&source("read dados from: \"a.csv\"\nshow dados")).unwrap();
    assert!(matches!(program.statements[0].kind, StmtKind::Read { .. }));
    let checked = check_program(resolve_program(lower_program(program)).unwrap()).unwrap();
    assert_eq!(checked.slot_types(), &[Type::Text]);
}

#[test]
fn lowering_preserves_table_schema_and_predicate() {
    let program = lower_program(parse_program(&source(SOURCE)).unwrap());
    let LoweredStmtKind::Binding { name, value, .. } = &program.statements[0].kind else {
        panic!("expected binding");
    };
    assert_eq!(name, "clientes");
    let LoweredExprKind::TableRead {
        path,
        separator,
        columns,
    } = &value.kind
    else {
        panic!("expected lowered table read");
    };
    assert!(matches!(&path.kind, LoweredExprKind::Text(_)));
    let (declared, sep) = check_table_columns(columns, separator.as_deref(), value.span).unwrap();
    assert_eq!(declared, schema());
    assert_eq!(sep, Separator::new(";").unwrap());
    let LoweredStmtKind::Binding { value, .. } = &program.statements[1].kind else {
        panic!("expected binding");
    };
    assert!(matches!(&value.kind, LoweredExprKind::Filter { table, .. } if table == "clientes"));
}

#[test]
fn static_default_separator_and_declared_schema_drive_pure_decode() {
    let script = "read dados from: \"a.csv\" columns:\n    text id\n    int idade";
    let program = lower_program(parse_program(&source(script)).unwrap());
    let LoweredStmtKind::Binding { value, .. } = &program.statements[0].kind else {
        panic!("expected binding");
    };
    let LoweredExprKind::TableRead {
        columns, separator, ..
    } = &value.kind
    else {
        panic!("expected table");
    };
    assert!(separator.is_none());
    let (schema, sep) = check_table_columns(columns, separator.as_deref(), value.span).unwrap();
    let table = read_csv(b"id,idade\n00042,21", schema, sep).unwrap();
    assert_eq!(table.cell(0, 0), Some(Cell::Text("00042")));
    assert_eq!(table.cell(0, 1), Some(Cell::Int(21)));
}

#[test]
fn static_schema_reports_duplicate_name_and_invalid_separator_before_execution() {
    let duplicate = "read dados from: \"a.csv\" columns:\n    text id\n    int id";
    let file = source(duplicate);
    let error = resolve_program(lower_program(parse_program(&file).unwrap())).unwrap_err();
    assert_eq!(error.code, DiagnosticCode::NameConflict);
    assert_eq!(file.slice(error.primary_span.unwrap()), Some("id"));
    for sep in ["42", "\"\"", "\";;\"", "\"é\"", "caminho"] {
        let script = format!("read dados from: \"a.csv\" separator: {sep} columns:\n    text id");
        let error =
            resolve_program(lower_program(parse_program(&source(&script)).unwrap())).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::TypeMismatch, "{script}");
    }
}

#[test]
fn where_uses_existing_scalar_checker_and_column_indices() {
    for (input, index, ty) in [
        ("id == \"00042\"", 0, Type::Text),
        ("idade == 42", 1, Type::Int),
        ("idade == -9223372036854775808", 1, Type::Int),
        ("altura == -1.25", 2, Type::Float),
        ("ativo == (true)", 3, Type::Bool),
    ] {
        let checked = check_table_equality(&schema(), predicate(input)).unwrap();
        assert_eq!(checked.column, index);
        assert_eq!(checked.constant.ty, ty);
    }
    let checked =
        check_table_equality(&schema(), predicate("idade == -9223372036854775808")).unwrap();
    assert!(matches!(
        checked.constant.kind,
        CheckedExprKind::Integer(i64::MIN)
    ));
}

#[test]
fn where_rejects_unknown_columns_mixed_types_and_nonliteral_expressions() {
    for (input, code) in [
        ("missing == true", DiagnosticCode::UndefinedName),
        ("idade == 1.0", DiagnosticCode::TypeMismatch),
        ("ativo == 1", DiagnosticCode::TypeMismatch),
        ("id == 42", DiagnosticCode::TypeMismatch),
        ("idade == 9223372036854775808", DiagnosticCode::TypeMismatch),
        ("1 == idade", DiagnosticCode::TypeMismatch),
        ("idade == limite", DiagnosticCode::UnsupportedFeature),
        (
            "idade == read(\"file\")",
            DiagnosticCode::UnsupportedFeature,
        ),
        ("idade == 1 + 1", DiagnosticCode::UnsupportedFeature),
        ("idade >= 18", DiagnosticCode::UnsupportedFeature),
        (
            "ativo == true and idade == 20",
            DiagnosticCode::UnsupportedFeature,
        ),
    ] {
        let error = check_table_equality(&schema(), predicate(input)).unwrap_err();
        assert_eq!(error.code, code, "{input}: {error:?}");
    }
}

#[test]
fn normal_expression_operator_precedence_is_preserved_for_future_where() {
    let expr = predicate("idade >= 18 and not ativo == false");
    let LoweredExprKind::Binary {
        op: BinaryOp::And,
        left,
        right,
    } = expr.kind
    else {
        panic!("expected and");
    };
    assert!(matches!(
        left.kind,
        LoweredExprKind::Binary {
            op: BinaryOp::GreaterEqual,
            ..
        }
    ));
    assert!(matches!(right.kind, LoweredExprKind::Unary { .. }));
}

#[test]
fn no_partial_checked_program_or_effects_can_escape() {
    for text in [
        SOURCE,
        "show \"before\"\nread dados from: \"a.csv\" columns:\n    text id",
        "if false:\n    read dados from: \"a.csv\" columns:\n        text id",
        "fn unused():\n    read dados from: \"a.csv\" columns:\n        text id\nshow 1",
        "data = 42\nout = filter data where id == 1",
    ] {
        let program = parse_program(&source(text)).unwrap();
        let error = resolve_program(lower_program(program))
            .and_then(check_program)
            .unwrap_err();
        let expected = if text.starts_with("data =") {
            DiagnosticCode::TypeMismatch
        } else {
            DiagnosticCode::UnsupportedFeature
        };
        assert_eq!(error.code, expected, "{text}");
    }
}
