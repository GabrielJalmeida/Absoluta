use absoluta_core::table::{MAX_SCHEMAS, Separator};
use absoluta_core::{
    BinaryOp, Builtin, CheckedAnalysis, CheckedExprKind, CheckedStmtKind, Diagnostic,
    DiagnosticCode, FileId, ScalarType, SourceFile, Type, analyze_program, check_program,
    lower_program, parse_program, resolve_program,
};

const READ: &str =
    "read dados from: \"entrada/dados.csv\" columns:\n    text id\n    int idade\n    bool ativo\n";
fn source(text: &str) -> SourceFile {
    SourceFile::from_bytes(FileId::new(1), "table.abs".into(), text.as_bytes().to_vec()).unwrap()
}

fn analyze(text: &str) -> Result<CheckedAnalysis, Diagnostic> {
    let parsed = parse_program(&source(text))?;
    analyze_program(resolve_program(lower_program(parsed))?)
}

fn with_read(body: &str) -> String {
    format!("{READ}{body}")
}

#[test]
fn resolves_schema_identity_by_ordered_names_and_types_not_path_or_separator() {
    let analysis = analyze(&with_read(
        "read outro from: \"other.csv\" separator: \";\" columns:\n    text id\n    int idade\n    bool ativo\nread diferente from: \"third.csv\" columns:\n    int idade\n    text id\n    bool ativo\ndados = outro",
    )).unwrap();
    let types = analysis.slot_types();
    assert_eq!(types.len(), 3);
    assert_eq!(types[0], types[1]);
    assert_ne!(types[0], types[2]);
    let first = types[0].table_schema().unwrap();
    let different = types[2].table_schema().unwrap();
    assert_eq!(first.index(), 0);
    assert_eq!(different.index(), 1);
    assert_eq!(analysis.table_schemas().len(), 2);
    assert_eq!(
        analysis.schema(first).unwrap().columns()[1].kind,
        ScalarType::Int
    );
    let CheckedStmtKind::Assignment { value, .. } = &analysis.statements()[1].kind else {
        panic!("expected read binding");
    };
    let CheckedExprKind::TableRead {
        schema,
        separator,
        path,
    } = &value.kind
    else {
        panic!("expected typed table read");
    };
    assert_eq!(*schema, first);
    assert_eq!(*separator, Some(Separator::new(";").unwrap()));
    assert_eq!(path.ty, Type::Text);
}

#[test]
fn filter_binds_columns_to_the_schema_not_lexical_variables() {
    let analysis = analyze(&with_read(
        "idade = \"not a number\"\nativos = filter dados where idade == 21\nnovos = filter ativos where ativo == true",
    )).unwrap();
    let table = analysis.slot_types()[0];
    assert_eq!(analysis.slot_types(), &[table, Type::Text, table, table]);
    let CheckedStmtKind::Assignment { value, .. } = &analysis.statements()[2].kind else {
        panic!("expected filtered binding");
    };
    let CheckedExprKind::Filter {
        table: source,
        predicate,
    } = &value.kind
    else {
        panic!("expected filter");
    };
    assert_eq!(source.index(), 0);
    assert_eq!(predicate.column, 1);
    assert_eq!(predicate.constant.ty, Type::Int);
    assert!(matches!(
        predicate.constant.kind,
        CheckedExprKind::Integer(21)
    ));
    assert_eq!(value.ty, table);
}

#[test]
fn catalog_accepts_table_show_len_and_save_and_preserves_scalar_contracts() {
    let analysis = analyze(&with_read(
        "total = len(dados)\nshow dados\nsave dados to: \"saida/dados.csv\"\nshow total",
    ))
    .unwrap();
    let table = analysis.slot_types()[0];
    assert_eq!(analysis.slot_types()[1], Type::Int);
    for (index, expected) in [(2, Builtin::Show), (3, Builtin::Save)] {
        let CheckedStmtKind::Call(expression) = &analysis.statements()[index].kind else {
            panic!("expected call");
        };
        let CheckedExprKind::Call { callee, args } = &expression.kind else {
            panic!("expected builtin");
        };
        assert_eq!(*callee, expected);
        assert_eq!(args[0].ty, table);
        assert_eq!(expression.ty, Type::Unit);
    }
    assert!(
        Builtin::Len
            .spec()
            .accepts_signature([table].into_iter(), Type::Int)
    );
    assert!(
        Builtin::Save
            .spec()
            .accepts_signature([Type::Text, Type::Text].into_iter(), Type::Unit)
    );
    assert!(
        !Builtin::Save
            .spec()
            .accepts_signature([table, table].into_iter(), Type::Unit)
    );
    assert!(
        !Builtin::Read
            .spec()
            .accepts_signature([table].into_iter(), Type::Text)
    );
    assert_eq!(table.binary_result(BinaryOp::Equal, table), None);
    assert!(table.as_scalar().is_none());
    assert!(table.list_element().is_none());
}

#[test]
fn schema_changes_are_rejected_even_in_unselected_branches() {
    for declaration in [
        "    text id\n    float idade\n    bool ativo",
        "    int idade\n    text id\n    bool ativo",
        "    text chave\n    int idade\n    bool ativo",
        "    text id\n    int idade",
    ] {
        let script = with_read(&format!(
            "read outro from: \"b.csv\" columns:\n{declaration}\nif false:\n    dados = outro"
        ));
        let error = analyze(&script).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::TypeMismatch);
        assert!(error.message.contains("table schema"), "{error:?}");
    }
}

#[test]
fn filters_report_precise_column_and_type_errors_before_any_effect() {
    let text = with_read("show \"before\"\nout = filter dados where missing == true");
    let error = analyze(&text).unwrap_err();
    assert_eq!(error.code, DiagnosticCode::UndefinedName);
    assert_eq!(
        source(&text).slice(error.primary_span.unwrap()),
        Some("missing")
    );
    for (body, code) in [
        (
            "out = filter dados where idade == \"21\"",
            DiagnosticCode::TypeMismatch,
        ),
        (
            "out = filter dados where idade == 21.0",
            DiagnosticCode::TypeMismatch,
        ),
        (
            "out = filter dados where ativo == 1",
            DiagnosticCode::TypeMismatch,
        ),
        (
            "out = filter dados where idade == 9223372036854775808",
            DiagnosticCode::TypeMismatch,
        ),
        (
            "out = filter dados where idade >= 21",
            DiagnosticCode::UnsupportedFeature,
        ),
        (
            "limite = 21\nout = filter dados where idade == limite",
            DiagnosticCode::UnsupportedFeature,
        ),
        (
            "if false:\n    out = filter dados where missing == true",
            DiagnosticCode::UndefinedName,
        ),
    ] {
        assert_eq!(analyze(&with_read(body)).unwrap_err().code, code, "{body}");
    }
}

#[test]
fn tables_do_not_silently_become_scalars_lists_or_operators() {
    for body in [
        "dados = 1",
        "x = 1\nx = dados",
        "int x = dados",
        "x = [dados]",
        "x = dados[0]",
        "dados[0] = 1",
        "x = dados + dados",
        "x = dados == dados",
        "x = not dados",
        "show \"{dados}\"",
        "if dados:\n    show 1",
        "for row in dados:\n    show row",
        "ask dados",
        "data = 1\nout = filter data where id == 1",
        "read outro from: dados columns:\n    text id",
    ] {
        let error = analyze(&with_read(body)).unwrap_err();
        assert_eq!(
            error.code,
            DiagnosticCode::TypeMismatch,
            "{body}: {error:?}"
        );
    }
    assert_eq!(
        analyze("read dados from: 42 columns:\n    text id")
            .unwrap_err()
            .code,
        DiagnosticCode::TypeMismatch
    );
    assert_eq!(
        analyze("out = filter dados where id == 1")
            .unwrap_err()
            .code,
        DiagnosticCode::UndefinedName
    );
}

#[test]
fn table_slots_obey_existing_lexical_scope_rules() {
    let analysis = analyze(&with_read("if true:\n    dados = filter dados where ativo == true\n    locais = filter dados where ativo == false\nshow len(dados)")).unwrap();
    assert_eq!(analysis.slot_types().len(), 2);
    assert_eq!(analysis.slot_types()[0], analysis.slot_types()[1]);
    assert_eq!(
        analyze(&with_read(
            "if true:\n    locais = filter dados where ativo == false\nshow locais"
        ))
        .unwrap_err()
        .code,
        DiagnosticCode::UndefinedName
    );
}

#[test]
fn tables_coexist_with_ordinary_function_inference_but_cannot_cross_frames() {
    let analysis = analyze(&with_read(
        "fn dobro(n):\n    return n * 2\nfn path():\n    return \"other.csv\"\nread outro from: path() columns:\n    text id\n    int idade\n    bool ativo\nx = dobro(len(outro))",
    )).unwrap();
    assert_eq!(analysis.functions()[0].parameter_types(), &[Type::Int]);
    assert_eq!(analysis.functions()[0].return_type(), Type::Int);
    assert_eq!(analysis.functions()[1].return_type(), Type::Text);
    assert_eq!(analysis.slot_types()[2], Type::Int);
    assert_eq!(analysis.slot_types()[0], analysis.slot_types()[1]);
    assert_eq!(
        analyze(&with_read(
            "fn identidade(n):\n    return n\nx = identidade(dados)"
        ))
        .unwrap_err()
        .code,
        DiagnosticCode::TypeMismatch
    );
    assert_eq!(analyze("fn f():\n    read dados from: \"a.csv\" columns:\n        text id\n    return dados\nshow 1").unwrap_err().code, DiagnosticCode::UnsupportedFeature);
    assert_eq!(
        analyze("fn f(x):\n    return filter x where id == 1\nshow 1")
            .unwrap_err()
            .code,
        DiagnosticCode::UnsupportedFeature
    );
}

#[test]
fn bounds_distinct_schema_registry_without_counting_equal_declarations_twice() {
    let mut script = String::new();
    for i in 0..MAX_SCHEMAS {
        script.push_str(&format!(
            "read t{i} from: \"a.csv\" columns:\n    text c{i}\n"
        ));
    }
    script.push_str("read same from: \"b.csv\" columns:\n    text c0\n");
    let analysis = analyze(&script).unwrap();
    assert_eq!(analysis.table_schemas().len(), MAX_SCHEMAS);
    assert_eq!(analysis.slot_types()[MAX_SCHEMAS], analysis.slot_types()[0]);
    script.push_str("read excess from: \"a.csv\" columns:\n    text extra\n");
    let err = analyze(&script).unwrap_err();
    assert_eq!(err.code, DiagnosticCode::TypeMismatch);
    assert!(err.message.contains("schema limit"));
}

#[test]
fn successful_analysis_does_not_create_an_executable_program() {
    let script = with_read("show dados\nsave dados to: \"out.csv\"");
    assert!(analyze(&script).is_ok());
    let resolved =
        resolve_program(lower_program(parse_program(&source(&script)).unwrap())).unwrap();
    let diagnostic = check_program(resolved).unwrap_err();
    assert_eq!(diagnostic.code, DiagnosticCode::UnsupportedFeature);
    assert!(diagnostic.primary_span.is_some());
    let plain = "x = 21\nshow x";
    let checked = check_program(
        resolve_program(lower_program(parse_program(&source(plain)).unwrap())).unwrap(),
    )
    .unwrap();
    assert_eq!(checked.slot_types(), &[Type::Int]);
}

#[test]
fn table_schema_id_does_not_inflate_every_scalar_type() {
    assert_eq!(std::mem::size_of::<absoluta_core::SchemaId>(), 2);
    assert!(std::mem::size_of::<Type>() <= 4);
}

#[test]
fn table_analysis_handles_arithmetic_chain_at_existing_depth_limit() {
    let chain = format!("total = {}1\nshow total", "1+".repeat(127));
    for (case, script) in [
        ("no user functions", with_read(&chain)),
        (
            "with inference",
            with_read(&format!(
                "fn twice(n):\n    return n * 2\n{chain}\nresult = twice(total)"
            )),
        ),
    ] {
        eprintln!("table depth [{case}]: parse");
        let parsed = parse_program(&source(&script)).unwrap();
        eprintln!("table depth [{case}]: lower");
        let lowered = lower_program(parsed);
        eprintln!("table depth [{case}]: resolve");
        let resolved = resolve_program(lowered).unwrap();
        eprintln!("table depth [{case}]: check");
        let checked = analyze_program(resolved).unwrap();
        assert_eq!(checked.slot_types()[1], Type::Int);
        assert_eq!(checked.table_schemas().len(), 1);
        eprintln!("table depth [{case}]: completed");
    }
}
