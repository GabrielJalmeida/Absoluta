use absoluta_core::ai::CLASSIFY;
use absoluta_core::table::{MAX_COLUMNS, MAX_SCHEMAS};
use absoluta_core::{
    CheckedAnalysis, CheckedExprKind, CheckedStmtKind, Diagnostic, DiagnosticCode, FileId,
    ScalarType, SourceFile, Type, analyze_program, check_program, check_program_for_simulation,
    lower_program, parse_program, resolve_program,
};

const READ: &str = "read chamados from: \"entrada/chamados.csv\" columns:\n    text id\n    text texto\n    int idade\n";
const CLASSIFY_ARGS: &str =
    "column: \"texto\" into: [\"Financeiro\", \"Suporte\", \"Outros\"] as: \"categoria\"";
fn source(text: &str) -> SourceFile {
    SourceFile::from_bytes(FileId::new(1), "ai.abs".into(), text.as_bytes().to_vec()).unwrap()
}

fn resolve(text: &str) -> Result<absoluta_core::ResolvedProgram, Diagnostic> {
    resolve_program(lower_program(parse_program(&source(text))?))
}

fn analyze(text: &str) -> Result<CheckedAnalysis, Diagnostic> {
    analyze_program(resolve(text)?)
}

fn script(body: &str) -> String {
    format!("{READ}{body}")
}

fn classify(options: &str) -> String {
    script(&format!("classificados = ai.classify chamados {options}"))
}

#[test]
fn catalog_and_qualified_syntax_build_a_typed_analysis() {
    assert_eq!(CLASSIFY.id, "classify@1");
    assert_eq!(CLASSIFY.effect, "ai.invoke");
    let analysis = analyze(&classify(&format!("{CLASSIFY_ARGS} fallback: \"Outros\""))).unwrap();
    assert!(analysis.requires_ai());
    let original = analysis.slot_types()[0].table_schema().unwrap();
    let result = analysis.slot_types()[1].table_schema().unwrap();
    assert_ne!(original, result);
    let input = analysis.schema(original).unwrap().columns();
    let fields = analysis.schema(result).unwrap().columns();
    assert_eq!(&fields[..input.len()], input);
    assert_eq!(
        fields[input.len()..]
            .iter()
            .map(|c| (c.name.as_str(), c.kind))
            .collect::<Vec<_>>(),
        vec![
            ("categoria", ScalarType::Text),
            ("categoria_status", ScalarType::Text),
            ("categoria_reason", ScalarType::Text)
        ]
    );
    let CheckedStmtKind::Assignment { value, .. } = &analysis.statements()[1].kind else {
        panic!("expected binding");
    };
    let CheckedExprKind::Classify(plan) = &value.kind else {
        panic!("expected AI intent")
    };
    assert_eq!(plan.table.index(), 0);
    assert_eq!(plan.column, 1);
    assert_eq!(plan.output_schema, result);
    assert_eq!(plan.options.fallback.as_deref(), Some("Outros"));
    assert_eq!(
        plan.options
            .categories
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        vec!["Financeiro", "Suporte", "Outros"]
    );
}

#[test]
fn no_fallback_and_derived_schema_can_be_used_by_existing_operations() {
    let text = format!(
        "{}\nativos = filter classificados where categoria == \"Suporte\"\nshow ativos\ntotal = len(ativos)\nsave ativos to: \"saida/ativos.csv\"",
        classify(CLASSIFY_ARGS)
    );
    let analysis = analyze(&text).unwrap();
    assert_eq!(analysis.slot_types()[1], analysis.slot_types()[2]);
    assert_eq!(analysis.slot_types()[3], Type::Int);
    let CheckedStmtKind::Assignment { value, .. } = &analysis.statements()[1].kind else {
        panic!("expected binding");
    };
    let CheckedExprKind::Classify(plan) = &value.kind else {
        panic!("expected AI intent")
    };
    assert!(plan.options.fallback.is_none());
}

#[test]
fn equal_derived_schemas_intern_to_the_same_id() {
    let analysis = analyze(&format!(
        "{READ}\na = ai.classify chamados {CLASSIFY_ARGS}\nb = ai.classify chamados {CLASSIFY_ARGS} fallback: \"Outros\"\nread t from: \"existing.csv\" columns:\n    text id\n    text texto\n    int idade\n    text categoria\n    text categoria_status\n    text categoria_reason"
    )).unwrap();
    assert_eq!(analysis.table_schemas().len(), 2);
    assert_eq!(analysis.slot_types()[1], analysis.slot_types()[2]);
    assert_eq!(analysis.slot_types()[2], analysis.slot_types()[3]);
}

#[test]
fn rejects_missing_unknown_duplicate_and_misordered_options() {
    for options in [
        "",
        "column: \"texto\"",
        "column: \"texto\" into: [\"A\"]",
        "into: [\"A\"] column: \"texto\" as: \"categoria\"",
        "column: \"texto\" column: \"texto\" as: \"categoria\"",
        "column: \"texto\" into: [\"A\"] provider: \"remote\"",
        "column: \"texto\" into: [\"A\"] as: \"categoria\" model: \"secret\"",
        "column: \"texto\" into: [\"A\"] as: \"categoria\" fallback: \"A\" fallback: \"A\"",
    ] {
        assert_eq!(
            analyze(&classify(options)).unwrap_err().code,
            DiagnosticCode::InvalidSignature,
            "{options}"
        );
    }
}

#[test]
fn validates_static_columns_and_category_shapes() {
    for (options, code) in [
        (
            "column: \"missing\" into: [\"A\"] as: \"category\"",
            DiagnosticCode::UndefinedName,
        ),
        (
            "column: \"idade\" into: [\"A\"] as: \"category\"",
            DiagnosticCode::TypeMismatch,
        ),
        (
            "column: texto into: [\"A\"] as: \"category\"",
            DiagnosticCode::TypeMismatch,
        ),
        (
            "column: \"texto\" into: \"A\" as: \"category\"",
            DiagnosticCode::TypeMismatch,
        ),
        (
            "column: \"texto\" into: [] as: \"category\"",
            DiagnosticCode::TypeMismatch,
        ),
        (
            "column: \"texto\" into: [\"A\", 1] as: \"category\"",
            DiagnosticCode::TypeMismatch,
        ),
        (
            "column: \"texto\" into: [\"A\", \"A\"] as: \"category\"",
            DiagnosticCode::NameConflict,
        ),
        (
            "column: \"texto\" into: [\"\"] as: \"category\"",
            DiagnosticCode::TypeMismatch,
        ),
        (
            "column: \"texto\" into: [\" A\"] as: \"category\"",
            DiagnosticCode::TypeMismatch,
        ),
        (
            "column: \"texto\" into: [\"A\"] as: \"category\" fallback: \"B\"",
            DiagnosticCode::TypeMismatch,
        ),
        (
            "column: \"texto\" into: [\"A\"] as: \"invalid name\"",
            DiagnosticCode::TypeMismatch,
        ),
        (
            "column: \"texto\" into: [\"A\"] as: \"if\"",
            DiagnosticCode::TypeMismatch,
        ),
        (
            "column: \"texto\" into: [\"A\"] as: \"id\"",
            DiagnosticCode::NameConflict,
        ),
    ] {
        assert_eq!(
            analyze(&classify(options)).unwrap_err().code,
            code,
            "{options}"
        );
    }
    for script in [
        format!(
            "{READ}op = \"texto\"\nx = ai.classify chamados column: op into: [\"A\"] as: \"out\""
        ),
        format!(
            "{READ}ops = [\"A\"]\nx = ai.classify chamados column: \"texto\" into: ops as: \"out\""
        ),
        format!(
            "{READ}n = \"A\"\nx = ai.classify chamados column: \"texto\" into: [n] as: \"out\""
        ),
        format!(
            "{READ}n = \"A\"\nx = ai.classify chamados column: \"texto\" into: [\"A\"] as: \"out\" fallback: n"
        ),
        format!("x = 1\ny = ai.classify x {CLASSIFY_ARGS}"),
    ] {
        assert_eq!(
            analyze(&script).unwrap_err().code,
            DiagnosticCode::TypeMismatch,
            "{script}"
        );
    }
}

#[test]
fn rejects_collisions_generated_by_suffixes_and_output_schema_overflow() {
    let text =
        "read chamados from: \"a.csv\" columns:\n    text texto\n    text categoria_reason\n";
    assert_eq!(
        analyze(&format!("{text}x = ai.classify chamados {CLASSIFY_ARGS}"))
            .unwrap_err()
            .code,
        DiagnosticCode::NameConflict
    );
    let name = "x".repeat(128);
    assert_eq!(
        analyze(&classify(&format!(
            "column: \"texto\" into: [\"A\"] as: \"{name}\""
        )))
        .unwrap_err()
        .code,
        DiagnosticCode::TypeMismatch
    );
    let mut text = String::from("read chamados from: \"a.csv\" columns:\n    text texto\n");
    for index in 1..MAX_COLUMNS {
        text.push_str(&format!("    text c{index}\n"));
    }
    text.push_str(&format!("x = ai.classify chamados {CLASSIFY_ARGS}"));
    assert_eq!(
        analyze(&text).unwrap_err().code,
        DiagnosticCode::TypeMismatch
    );
}

#[test]
fn respects_category_size_and_schema_registry_limits() {
    let categories = (0..=CLASSIFY.max_categories)
        .map(|i| format!("\"c{i}\""))
        .collect::<Vec<_>>()
        .join(", ");
    assert_eq!(
        analyze(&classify(&format!(
            "column: \"texto\" into: [{categories}] as: \"out\""
        )))
        .unwrap_err()
        .code,
        DiagnosticCode::TypeMismatch
    );
    let long = "x".repeat(CLASSIFY.max_category_bytes + 1);
    assert_eq!(
        analyze(&classify(&format!(
            "column: \"texto\" into: [\"{long}\"] as: \"out\""
        )))
        .unwrap_err()
        .code,
        DiagnosticCode::TypeMismatch
    );

    let mut text = String::from(READ);
    for index in 1..MAX_SCHEMAS {
        text.push_str(&format!(
            "read t{index} from: \"a.csv\" columns:\n    text c{index}\n"
        ));
    }
    text.push_str(&format!("x = ai.classify chamados {CLASSIFY_ARGS}"));
    assert_eq!(
        analyze(&text).unwrap_err().code,
        DiagnosticCode::TypeMismatch
    );
}

#[test]
fn preserves_contextual_ai_identifier_and_decimal_semantics() {
    let analysis = analyze("ai = 1.5\nshow ai + 2.5").unwrap();
    assert!(!analysis.requires_ai());
    assert_eq!(analysis.slot_types(), &[Type::Float]);
    for input in ["show .5", "show 1.", "show 1.2.3", "show 1..2"] {
        assert_eq!(
            absoluta_core::lex(&source(input)).unwrap_err().code,
            DiagnosticCode::InvalidCharacter
        );
    }
    for input in [
        "x = ai .classify chamados",
        "x = ai. classify chamados",
        "x = ai..classify chamados",
        "x = ai.classify(chamados)",
        "x = obj.classify chamados",
        "x = ai.classify.extra chamados",
    ] {
        assert!(parse_program(&source(input)).is_err(), "{input}");
    }
    assert_eq!(
        analyze(&script("x = ai.extract chamados column: \"texto\""))
            .unwrap_err()
            .code,
        DiagnosticCode::UndefinedName
    );
}

#[test]
fn rejects_function_body_statement_only_and_schema_changing_updates() {
    let text =
        format!("fn f(x):\n    result = ai.classify x {CLASSIFY_ARGS}\n    return 1\nshow 1");
    assert_eq!(
        analyze(&text).unwrap_err().code,
        DiagnosticCode::UnsupportedFeature
    );
    assert_eq!(
        analyze(&script(&format!("ai.classify chamados {CLASSIFY_ARGS}")))
            .unwrap_err()
            .code,
        DiagnosticCode::UnsupportedFeature
    );
    assert_eq!(
        analyze(&script(&format!(
            "chamados = ai.classify chamados {CLASSIFY_ARGS}"
        )))
        .unwrap_err()
        .code,
        DiagnosticCode::TypeMismatch
    );
    assert_eq!(
        analyze(&script(
            "if false:\n    x = ai.classify chamados column: \"missing\" into: [\"A\"] as: \"out\""
        ))
        .unwrap_err()
        .code,
        DiagnosticCode::UndefinedName
    );
}

#[test]
fn inference_and_ai_static_types_coexist() {
    let text = format!(
        "fn dobro(n):\n    return n * 2\n{READ}x = ai.classify chamados {CLASSIFY_ARGS}\nn = dobro(len(x))"
    );
    let analysis = analyze(&text).unwrap();
    assert_eq!(analysis.slot_types()[2], Type::Int);
    assert_eq!(analysis.functions()[0].parameter_types(), &[Type::Int]);
    assert!(analysis.requires_ai());
}

#[test]
fn executable_constructors_fail_closed_even_if_call_is_unselected() {
    let text = script(&format!(
        "show \"before\"\nif false:\n    x = ai.classify chamados {CLASSIFY_ARGS}"
    ));
    assert!(analyze(&text).unwrap().requires_ai());
    for result in [
        check_program(resolve(&text).unwrap()),
        check_program_for_simulation(resolve(&text).unwrap()),
    ] {
        let diagnostic = result.unwrap_err();
        assert_eq!(diagnostic.code, DiagnosticCode::UnsupportedFeature);
        assert!(diagnostic.message.contains("analysis-only"));
    }
    #[cfg(feature = "experimental-files")]
    {
        let diagnostic =
            absoluta_core::check_program_for_file_execution(resolve(&text).unwrap()).unwrap_err();
        assert_eq!(diagnostic.code, DiagnosticCode::UnsupportedFeature);
        assert!(diagnostic.message.contains("analysis-only"));
    }
}
