use absoluta_core::ai::ClassifyOptions;
use absoluta_core::ai::runtime::{
    Authorization, FailureKind, FixtureProvider, FixtureStep, Limits, ProviderFailure, Session,
    Usage,
};
use absoluta_core::table::{Cell, ColumnSpec, Schema, Separator, Table, read_csv, save_csv};
use absoluta_core::{
    CheckedExprKind, CheckedStmtKind, FileId, ScalarType, SourceFile, analyze_program,
    lower_program, parse_program, resolve_program,
};

fn table(rows: &str) -> Table {
    let schema = Schema::new(vec![
        ColumnSpec {
            name: "id".into(),
            kind: ScalarType::Text,
        },
        ColumnSpec {
            name: "texto".into(),
            kind: ScalarType::Text,
        },
        ColumnSpec {
            name: "idade".into(),
            kind: ScalarType::Int,
        },
    ])
    .unwrap();
    read_csv(
        format!("id,texto,idade\n{rows}").as_bytes(),
        schema,
        Separator::default(),
    )
    .unwrap()
}

fn options(fallback: bool) -> ClassifyOptions {
    ClassifyOptions {
        column: "texto".into(),
        categories: vec!["Financeiro".into(), "Suporte".into(), "Outros".into()],
        output: "categoria".into(),
        fallback: fallback.then(|| "Outros".into()),
    }
}

fn reply(text: &str) -> FixtureStep {
    FixtureStep::Reply(text.as_bytes().to_vec())
}

fn session(steps: Vec<FixtureStep>, limits: Limits) -> Session<FixtureProvider> {
    Session::new(
        FixtureProvider::new(steps).unwrap(),
        Authorization::FixtureOnly,
        limits,
    )
    .unwrap()
}

fn assert_result(result: &Table, row: usize, category: &str, status: &str, reason: &str) {
    assert_eq!(result.cell(row, 3), Some(Cell::Text(category)));
    assert_eq!(result.cell(row, 4), Some(Cell::Text(status)));
    assert_eq!(result.cell(row, 5), Some(Cell::Text(reason)));
}

#[test]
fn checked_plan_to_engine_and_deterministic_csv() {
    let code = r#"read chamados from: "entrada/chamados.csv" columns:
    text id
    text texto
    int idade
classificados = ai.classify chamados column: "texto" into: ["Financeiro", "Suporte", "Outros"] as: "categoria" fallback: "Outros"
"#;
    let source =
        SourceFile::from_bytes(FileId::new(1), "ai.abs".into(), code.as_bytes().to_vec()).unwrap();
    let analysis =
        analyze_program(resolve_program(lower_program(parse_program(&source).unwrap())).unwrap())
            .unwrap();
    let CheckedStmtKind::Assignment { value, .. } = &analysis.statements()[1].kind else {
        panic!("expected assignment");
    };
    let CheckedExprKind::Classify(plan) = &value.kind else {
        panic!("expected classify");
    };
    let input = table("0001,Pagamento,22\n0002,Erro,31\n0003,Outro,26\n");
    let mut engine = session(
        vec![
            reply(r#"{"category":"Financeiro"}"#),
            reply(r#"{"category":"Suporte"}"#),
            reply(r#"{"abstain":true}"#),
        ],
        Limits::default(),
    );
    let result = engine.classify(&input, &plan.options).unwrap();
    assert_eq!(
        result.schema(),
        analysis.schema(plan.output_schema).unwrap()
    );
    assert_eq!(result.len(), input.len());
    for row in 0..input.len() {
        assert_eq!(input.row_origin(row), result.row_origin(row));
        for col in 0..3 {
            assert_eq!(input.cell(row, col), result.cell(row, col));
        }
    }
    assert_result(&result, 0, "Financeiro", "valid", "none");
    assert_result(&result, 1, "Suporte", "valid", "none");
    assert_result(&result, 2, "Outros", "fallback", "abstained");
    assert_eq!(save_csv(&result, Separator::default()).unwrap(),
        b"id,texto,idade,categoria,categoria_status,categoria_reason\n0001,Pagamento,22,Financeiro,valid,none\n0002,Erro,31,Suporte,valid,none\n0003,Outro,26,Outros,fallback,abstained\n");
    assert_eq!(engine.provider().remaining(), 0);
    assert_eq!(engine.usage().calls, 3);
    assert_eq!(input.schema().columns().len(), 3);
}

#[test]
fn exact_domain_and_json_escapes() {
    let input = table("1,Texto,1\n2,Texto,2\n3,Texto,3\n");
    let mut engine = session(
        vec![
            reply(r#"{"category":"S\u0075porte"}"#),
            reply(r#" {"category":"Outros"} "#),
            reply(r#"{"category":"suporte"}"#),
        ],
        Limits::default(),
    );
    let result = engine.classify(&input, &options(true)).unwrap();
    assert_result(&result, 0, "Suporte", "valid", "none");
    assert_result(&result, 1, "Outros", "valid", "none");
    assert_result(&result, 2, "Outros", "fallback", "out_of_domain");
}

#[test]
fn strict_reply_refuses_extra_wrong_duplicate_trailing_and_malformed() {
    let input = table("1,Texto,1\n");
    for invalid in [
        r#"{"category":"Suporte","category":"Suporte"}"#,
        r#"{"category":"Suporte","abstain":true}"#,
        r#"{"abstain":true,"category":"Suporte"}"#,
        r#"{"category":null}"#,
        r#"{"category":42}"#,
        r#"{"category":["Suporte"]}"#,
        r#"{"category":{"name":"Suporte"}}"#,
        r#"{"category":"Suporte","tool":"secret"}"#,
        r#"{"category":"Suporte"}{}"#,
        r#"{"category":"Suporte"} secret"#,
        r#"{"abstain":false}"#,
        r#"{"abstain":"true"}"#,
        r#"{"abstain":true,"abstain":true}"#,
        r#"{"unknown":"Suporte"}"#,
        r#"{}"#,
        r#"["Suporte"]"#,
        r#""Suporte""#,
        r#"null"#,
        r#"{"category":"Suporte",}"#,
        r#"{"category":"Suporte""#,
        "not json",
        "",
    ] {
        let mut engine = session(vec![reply(invalid)], Limits::default());
        let err = engine.classify(&input, &options(false)).unwrap_err();
        assert_eq!(err.kind, FailureKind::InvalidResponse, "{invalid}");
        assert_eq!(err.row, Some(1));
        assert_eq!(engine.usage().calls, 1);
        assert_eq!(engine.usage().response_bytes, invalid.len());
    }
    let mut engine = session(
        vec![FixtureStep::Reply(vec![0xff, 0xfe])],
        Limits::default(),
    );
    let result = engine.classify(&input, &options(true)).unwrap();
    assert_result(&result, 0, "Outros", "fallback", "invalid_response");
}

#[test]
fn fallback_only_on_semantic_failure_and_empty_input() {
    let input = table("1, ,1\n2,Texto,2\n3,Texto,3\n4,Texto,4\n");
    let mut engine = session(
        vec![
            reply(r#"{"abstain":true}"#),
            reply(r#"{"category":"invented"}"#),
            reply("secret untrusted payload"),
        ],
        Limits::default(),
    );
    let result = engine.classify(&input, &options(true)).unwrap();
    assert_result(&result, 0, "Outros", "fallback", "empty_input");
    assert_result(&result, 1, "Outros", "fallback", "abstained");
    assert_result(&result, 2, "Outros", "fallback", "out_of_domain");
    assert_result(&result, 3, "Outros", "fallback", "invalid_response");
    assert_eq!(engine.usage().calls, 3);
}

#[test]
fn without_fallback_late_abstention_never_returns_partial_table() {
    let input = table("1,Texto,1\n2,Texto,2\n3,Texto,3\n");
    let mut engine = session(
        vec![
            reply(r#"{"category":"Suporte"}"#),
            reply(r#"{"abstain":true}"#),
            reply(r#"{"category":"Financeiro"}"#),
        ],
        Limits::default(),
    );
    let err = engine.classify(&input, &options(false)).unwrap_err();
    assert_eq!(err.kind, FailureKind::Abstained);
    assert_eq!(err.row, Some(2));
    assert_eq!(engine.usage().calls, 2);
    assert!(engine.usage().materialized_bytes > 0);
    assert_eq!(engine.provider().remaining(), 1);
    assert_eq!(input.schema().columns().len(), 3);

    let mut engine = session(
        vec![reply(r#"{"category":"not_declared"}"#)],
        Limits::default(),
    );
    assert_eq!(
        engine
            .classify(&table("1,Texto,1\n"), &options(false))
            .unwrap_err()
            .kind,
        FailureKind::OutOfDomain
    );
}

#[test]
fn denial_before_even_empty_input() {
    let mut engine = Session::new(
        FixtureProvider::new(vec![reply(r#"{"category":"Suporte"}"#)]).unwrap(),
        Authorization::Denied,
        Limits::default(),
    )
    .unwrap();
    for input in [table("1,Texto,1\n"), table("")] {
        assert_eq!(
            engine.classify(&input, &options(true)).unwrap_err().kind,
            FailureKind::Denied
        );
    }
    assert_eq!(engine.usage(), Usage::default());
    assert_eq!(engine.provider().remaining(), 1);
}

#[test]
fn validates_host_options_and_derived_schema_before_invocations() {
    let input = table("1,Texto,1\n");
    let mut engine = session(vec![reply(r#"{"category":"Suporte"}"#)], Limits::default());
    let mut invalid = options(true);
    invalid.categories.push("Suporte".into());
    assert_eq!(
        engine.classify(&input, &invalid).unwrap_err().kind,
        FailureKind::InvalidOptions
    );
    invalid = options(true);
    invalid.categories.push("bad\ncategory".into());
    assert_eq!(
        engine.classify(&input, &invalid).unwrap_err().kind,
        FailureKind::InvalidOptions
    );
    invalid = options(true);
    invalid.fallback = Some("missing".into());
    assert_eq!(
        engine.classify(&input, &invalid).unwrap_err().kind,
        FailureKind::InvalidOptions
    );
    invalid = options(true);
    invalid.output = "if".into();
    assert_eq!(
        engine.classify(&input, &invalid).unwrap_err().kind,
        FailureKind::InvalidOptions
    );
    invalid = options(true);
    invalid.column = "idade".into();
    assert_eq!(
        engine.classify(&input, &invalid).unwrap_err().kind,
        FailureKind::InvalidSchema
    );
    invalid.column = "missing".into();
    assert_eq!(
        engine.classify(&input, &invalid).unwrap_err().kind,
        FailureKind::InvalidSchema
    );
    invalid = options(true);
    invalid.output = "id".into();
    assert_eq!(
        engine.classify(&input, &invalid).unwrap_err().kind,
        FailureKind::InvalidSchema
    );
    invalid.output = "a".repeat(128);
    assert_eq!(
        engine.classify(&input, &invalid).unwrap_err().kind,
        FailureKind::InvalidSchema
    );
    assert_eq!(engine.usage(), Usage::default());
    assert_eq!(engine.provider().remaining(), 1);
}

#[test]
fn empty_table_and_blank_cells_do_not_invoke_provider() {
    let mut engine = session(
        vec![],
        Limits {
            calls: 0,
            input_bytes: 0,
            response_bytes: 0,
            max_response_bytes: 0,
            ..Limits::default()
        },
    );
    let empty = engine.classify(&table(""), &options(false)).unwrap();
    assert!(empty.is_empty());
    assert_eq!(empty.schema().columns().len(), 6);
    let input = table("1,,1\n2, ,2\n");
    let result = engine.classify(&input, &options(true)).unwrap();
    assert_result(&result, 0, "Outros", "fallback", "empty_input");
    assert_result(&result, 1, "Outros", "fallback", "empty_input");
    assert_eq!(engine.usage().calls, 0);
    assert_eq!(engine.usage().input_bytes, 0);
    assert_eq!(engine.usage().response_bytes, 0);
}

#[test]
fn full_preflight_rejects_late_text_or_empty_before_consumption() {
    let mut engine = session(
        vec![reply(r#"{"category":"Suporte"}"#)],
        Limits {
            max_text_bytes: 5,
            ..Limits::default()
        },
    );
    let err = engine
        .classify(&table("1,Curto,1\n2,Excedeu,2\n"), &options(true))
        .unwrap_err();
    assert_eq!(err.kind, FailureKind::TextLimit);
    assert_eq!(err.row, Some(2));
    let err = engine
        .classify(&table("1,Curto,1\n2,,2\n"), &options(false))
        .unwrap_err();
    assert_eq!(err.kind, FailureKind::EmptyInput);
    assert_eq!(err.row, Some(2));
    assert_eq!(engine.usage(), Usage::default());
    assert_eq!(engine.provider().remaining(), 1);
}

#[test]
fn budget_preflight_denies_impossible_calls_input_and_materialization() {
    let input = table("1,Texto,1\n2,Texto,2\n");
    for (limits, kind) in [
        (
            Limits {
                calls: 1,
                ..Limits::default()
            },
            FailureKind::CallBudget,
        ),
        (
            Limits {
                input_bytes: 1,
                ..Limits::default()
            },
            FailureKind::InputBudget,
        ),
        (
            Limits {
                materialized_bytes: 1,
                ..Limits::default()
            },
            FailureKind::MaterializationBudget,
        ),
        (
            Limits {
                response_bytes: 0,
                ..Limits::default()
            },
            FailureKind::ResponseBudget,
        ),
        (
            Limits {
                max_response_bytes: 0,
                ..Limits::default()
            },
            FailureKind::ResponseBudget,
        ),
    ] {
        let mut engine = session(vec![reply(r#"{"category":"Suporte"}"#)], limits);
        assert_eq!(
            engine.classify(&input, &options(true)).unwrap_err().kind,
            kind
        );
        assert_eq!(engine.usage(), Usage::default());
        assert_eq!(engine.provider().remaining(), 1);
    }
}

#[test]
fn cumulative_calls_and_input_do_not_reset_between_operations() {
    let input = table("1,Texto,1\n");
    let mut engine = session(
        vec![
            reply(r#"{"category":"Suporte"}"#),
            reply(r#"{"category":"Suporte"}"#),
        ],
        Limits {
            calls: 1,
            ..Limits::default()
        },
    );
    engine.classify(&input, &options(true)).unwrap();
    let before = engine.usage();
    assert!(before.input_bytes > 5);
    assert_eq!(
        engine.classify(&input, &options(true)).unwrap_err().kind,
        FailureKind::CallBudget
    );
    assert_eq!(engine.usage(), before);
    assert_eq!(engine.provider().remaining(), 1);

    let mut engine = session(
        vec![
            reply(r#"{"category":"Suporte"}"#),
            reply(r#"{"category":"Suporte"}"#),
        ],
        Limits {
            input_bytes: before.input_bytes,
            ..Limits::default()
        },
    );
    engine.classify(&input, &options(true)).unwrap();
    assert_eq!(
        engine.classify(&input, &options(true)).unwrap_err().kind,
        FailureKind::InputBudget
    );
    assert_eq!(engine.provider().remaining(), 1);
}

#[test]
fn oversized_and_aggregate_response_fail_closed_even_with_fallback() {
    let input = table("1,Texto,1\n2,Texto,2\n");
    let bytes = r#"{"category":"Suporte"}"#;
    let mut engine = session(
        vec![reply(bytes), reply(bytes)],
        Limits {
            max_response_bytes: bytes.len() - 1,
            ..Limits::default()
        },
    );
    let err = engine.classify(&input, &options(true)).unwrap_err();
    assert_eq!(err.kind, FailureKind::ResponseLimit);
    assert_eq!(engine.usage().calls, 1);
    assert_eq!(engine.usage().response_bytes, bytes.len());
    assert_eq!(engine.provider().remaining(), 1);

    let mut engine = session(
        vec![reply(bytes), reply(bytes)],
        Limits {
            response_bytes: bytes.len() * 2 - 1,
            ..Limits::default()
        },
    );
    let err = engine.classify(&input, &options(true)).unwrap_err();
    assert_eq!(err.kind, FailureKind::ResponseBudget);
    assert_eq!(err.row, Some(2));
    assert_eq!(engine.usage().response_bytes, bytes.len() * 2);
    assert_eq!(engine.usage().calls, 2);

    let mut engine = session(
        vec![reply(bytes), reply(bytes)],
        Limits {
            response_bytes: bytes.len(),
            ..Limits::default()
        },
    );
    assert_eq!(
        engine.classify(&input, &options(true)).unwrap_err().kind,
        FailureKind::ResponseBudget
    );
    assert_eq!(engine.usage().calls, 1);
    assert_eq!(engine.provider().remaining(), 1);
}

#[test]
fn provider_failures_are_not_retried_or_masked_by_fallback() {
    let input = table("1,Texto,1\n");
    for kind in [
        ProviderFailure::Unavailable,
        ProviderFailure::Timeout,
        ProviderFailure::Cancelled,
        ProviderFailure::Denied,
        ProviderFailure::FixtureExhausted,
    ] {
        let mut engine = session(
            vec![FixtureStep::Fail(kind), reply(r#"{"category":"Suporte"}"#)],
            Limits::default(),
        );
        let err = engine.classify(&input, &options(true)).unwrap_err();
        assert_eq!(err.kind, FailureKind::Provider(kind));
        assert_eq!(err.row, Some(1));
        assert_eq!(engine.usage().calls, 1);
        assert!(engine.usage().input_bytes > 0);
        assert_eq!(engine.usage().response_bytes, 0);
        assert_eq!(engine.provider().remaining(), 1);
    }
    let mut engine = session(vec![], Limits::default());
    assert_eq!(
        engine.classify(&input, &options(true)).unwrap_err().kind,
        FailureKind::Provider(ProviderFailure::FixtureExhausted)
    );
}

#[test]
fn limits_can_only_narrow_and_fixtures_have_absolute_bounds() {
    let max = Limits::default();
    for candidate in [
        Limits {
            calls: max.calls + 1,
            ..max
        },
        Limits {
            input_bytes: max.input_bytes + 1,
            ..max
        },
        Limits {
            response_bytes: max.response_bytes + 1,
            ..max
        },
        Limits {
            max_text_bytes: max.max_text_bytes + 1,
            ..max
        },
        Limits {
            max_response_bytes: max.max_response_bytes + 1,
            ..max
        },
        Limits {
            materialized_bytes: max.materialized_bytes + 1,
            ..max
        },
    ] {
        let result = Session::new(
            FixtureProvider::new(vec![]).unwrap(),
            Authorization::FixtureOnly,
            candidate,
        );
        assert!(matches!(result, Err(err) if err.kind == FailureKind::InvalidLimits));
    }
    assert!(FixtureProvider::new((0..129).map(|_| reply("")).collect()).is_err());
    assert!(FixtureProvider::new(vec![FixtureStep::Reply(vec![0; 256 * 1024 + 1])]).is_err());
}

#[test]
fn failed_materialization_reservation_is_not_refunded() {
    let input = table("1,Texto,1\n");
    let mut engine = session(vec![reply("invalid")], Limits::default());
    assert!(engine.classify(&input, &options(false)).is_err());
    let charged = engine.usage().materialized_bytes;
    assert!(charged > 0);

    let mut engine = session(
        vec![reply("invalid"), reply(r#"{"category":"Suporte"}"#)],
        Limits {
            materialized_bytes: charged,
            ..Limits::default()
        },
    );
    assert!(engine.classify(&input, &options(false)).is_err());
    assert_eq!(
        engine.classify(&input, &options(false)).unwrap_err().kind,
        FailureKind::MaterializationBudget
    );
    assert_eq!(engine.usage().materialized_bytes, charged);
    assert_eq!(engine.provider().remaining(), 1);
}

#[test]
fn widened_table_must_still_fit_cell_limit() {
    let width = 125;
    let rows = 1040;
    let names: Vec<_> = (0..width).map(|n| format!("c{n}")).collect();
    let schema = Schema::new(
        names
            .iter()
            .map(|name| ColumnSpec {
                name: name.clone(),
                kind: ScalarType::Text,
            })
            .collect(),
    )
    .unwrap();
    let records = format!("x{}\n", ",".repeat(width - 1)).repeat(rows);
    let csv = format!("{}\n{records}", names.join(","));
    let input = read_csv(csv.as_bytes(), schema, Separator::default()).unwrap();
    let mut opts = options(true);
    opts.column = "c0".into();
    let mut engine = session(vec![], Limits::default());
    assert_eq!(
        engine.classify(&input, &opts).unwrap_err().kind,
        FailureKind::TableLimit
    );
    assert_eq!(engine.usage(), Usage::default());
}

#[test]
fn categories_are_unicode_and_csv_safety_is_not_bypassed() {
    let input = table("1,Texto,1\n");
    let mut opts = options(false);
    opts.categories = vec!["Ação".into(), "=1+1".into()];
    let mut engine = session(
        vec![
            reply(r#"{"category":"A\u00e7\u00e3o"}"#),
            reply(r#"{"category":"=1+1"}"#),
        ],
        Limits::default(),
    );
    let output = engine.classify(&input, &opts).unwrap();
    assert_result(&output, 0, "Ação", "valid", "none");
    let output = engine.classify(&input, &opts).unwrap();
    assert_result(&output, 0, "=1+1", "valid", "none");
    assert_eq!(
        save_csv(&output, Separator::default()).unwrap_err().kind,
        absoluta_core::table::ErrorKind::FormulaRisk
    );
}
