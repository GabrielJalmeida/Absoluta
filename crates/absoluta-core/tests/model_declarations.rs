//! F6d.1 model schema and trusted owned-value preview.

use std::time::{Duration, Instant};

use absoluta_core::backend_compound::{DataError, DataValue};
use absoluta_core::backend_contract::{ScalarKind, ScalarValue};
use absoluta_core::backend_control::{CancellationToken, ControlExit, InvocationControl};
use absoluta_core::backend_model::{FieldValue, ModelValue, ModelValueError, NamedField};
use absoluta_core::model_schema::{MAX_MODEL_FIELDS, MAX_MODELS};
use absoluta_core::{
    CheckedProgram, Diagnostic, DiagnosticCode, FileId, RuntimeLimits, ScalarType, SourceFile,
    StmtKind, Type, check_program, lower_program, parse_program, resolve_program,
};

const PRODUCT: &str = "model Produto:\n    int id\n    text nome\n    list int codigos\n";

fn source(text: &str) -> SourceFile {
    SourceFile::from_bytes(FileId::new(1), "model.abs".into(), text.as_bytes().to_vec()).unwrap()
}

fn checked(text: &str) -> Result<CheckedProgram, Diagnostic> {
    check_program(resolve_program(lower_program(parse_program(&source(
        text,
    ))?))?)
}

fn control() -> InvocationControl {
    InvocationControl::new(
        CancellationToken::new(),
        Instant::now() + Duration::from_secs(60),
    )
}

fn field(name: &str, value: DataValue) -> NamedField<'_> {
    NamedField {
        name: name.into(),
        value: FieldValue::Data(value),
    }
}

fn int(value: i64) -> DataValue {
    DataValue::Scalar(ScalarValue::Int(value))
}

fn text(value: &str) -> DataValue {
    DataValue::Scalar(ScalarValue::Text(value.into()))
}

fn ints(values: &[i64]) -> DataValue {
    DataValue::List {
        element: ScalarKind::Int,
        items: values.iter().copied().map(ScalarValue::Int).collect(),
    }
}

#[test]
fn declarations_survive_all_compiler_stages_without_executable_slots() {
    let input = format!(
        "{PRODUCT}\nmodel Pedido:\n    bool pago\n\nlist int xs = []\nmodel = 7\nshow model"
    );
    let ast = parse_program(&source(&input)).unwrap();
    let StmtKind::Model(decl) = &ast.statements[0].kind else {
        panic!("expected model");
    };
    assert_eq!(decl.name, "Produto");
    assert_eq!(decl.fields.len(), 3);
    let resolved = resolve_program(lower_program(ast)).unwrap();
    assert_eq!(resolved.models().schemas().len(), 2);
    assert_eq!(resolved.statements.len(), 3);
    let program = check_program(resolved).unwrap();
    assert_eq!(
        program.slot_types(),
        &[Type::List(ScalarType::Int), Type::Int]
    );
    let schema = program.models().find("Produto").unwrap();
    assert_eq!(schema.id().index(), 0);
    assert_eq!(program.models().get(schema.id()), Some(schema));
    assert_eq!(schema.field("id").unwrap().ty(), Type::Int);
    assert_eq!(schema.field("nome").unwrap().ty(), Type::Text);
    assert_eq!(
        schema.field("codigos").unwrap().ty(),
        Type::List(ScalarType::Int)
    );
    assert!(schema.field("missing").is_none());
}

#[test]
fn duplicate_names_and_global_conflicts_are_rejected_independent_of_order() {
    for input in [
        "model Produto:\n    int id\nmodel Produto:\n    int outro",
        "model Produto:\n    int id\n    text id",
        "model show:\n    int id",
        "model int:\n    int id",
        "model list:\n    int id",
        "Produto = 1\nmodel Produto:\n    int id",
        "model Produto:\n    int id\nfn Produto() -> int:\n    1",
        "model Produto:\n    int id\nfn f(int Produto) -> int:\n    Produto",
        "model Produto:\n    int id\nfor Produto in [1]:\n    show Produto",
    ] {
        assert_eq!(
            checked(input).unwrap_err().code,
            DiagnosticCode::NameConflict,
            "{input}"
        );
    }
}

#[test]
fn malformed_and_unsupported_model_fields_are_rejected() {
    for input in [
        "model Produto:",
        "model Produto:\n    int id = 1",
        "model Produto:\n    int id; text nome",
        "model Produto:\n    optional optional text telefone",
        "model Produto:\n    list Produto filhos",
        "model Produto:\n    Produto pai",
        "model Produto:\n    Inexistente pai",
        "if true:\n    model Produto:\n        int id",
        "fn f():\n    model Produto:\n        int id",
    ] {
        assert!(checked(input).is_err(), "unexpected acceptance: {input}");
    }
    let fields = (0..=MAX_MODEL_FIELDS)
        .map(|i| format!("    int f{i}\n"))
        .collect::<String>();
    assert!(checked(&format!("model Produto:\n{fields}")).is_err());
    let models = (0..=MAX_MODELS)
        .map(|i| format!("model M{i}:\n    int id\n"))
        .collect::<String>();
    assert!(checked(&models).is_err());
}

#[test]
fn named_fields_are_order_independent_exact_and_bound_to_schema_identity() {
    let program = checked(PRODUCT).unwrap();
    let foreign = checked(PRODUCT).unwrap();
    let schema = program.models().find("Produto").unwrap();
    let model = ModelValue::construct_named(
        schema,
        vec![
            field("nome", text("Notebook")),
            field("codigos", ints(&[])),
            field("id", int(7)),
        ],
        RuntimeLimits::default(),
        &control(),
    )
    .unwrap();
    assert!(model.belongs_to(schema));
    assert!(!model.belongs_to(foreign.models().find("Produto").unwrap()));
    assert_eq!(model.data_field("nome"), Some(&text("Notebook")));
    assert_eq!(model.data_field("id"), Some(&int(7)));
    assert_eq!(model.data_field("codigos"), Some(&ints(&[])));
    assert!(model.field("unknown").is_none());
    assert!(!format!("{model:?}").contains("Notebook"));
}

#[test]
fn invalid_inputs_never_produce_a_model() {
    let program = checked(PRODUCT).unwrap();
    let schema = program.models().find("Produto").unwrap();
    let build = |fields| {
        ModelValue::construct_named(schema, fields, RuntimeLimits::default(), &control())
            .unwrap_err()
    };
    assert_eq!(
        build(vec![field("x", int(7))]),
        ModelValueError::UnknownField { index: 0 }
    );
    assert_eq!(
        build(vec![field("id", int(1)), field("id", int(2))]),
        ModelValueError::DuplicateField { field: 0 }
    );
    assert_eq!(
        build(vec![field("id", int(1))]),
        ModelValueError::MissingField { field: 1 }
    );
    assert!(matches!(
        build(vec![field("id", ints(&[1]))]),
        ModelValueError::Data(DataError::Type { index: 0, .. })
    ));
    assert!(matches!(
        build(vec![field(
            "codigos",
            DataValue::List {
                element: ScalarKind::Int,
                items: vec![ScalarValue::Bool(true)]
            }
        )]),
        ModelValueError::Data(DataError::ElementType {
            index: 2,
            item: 0,
            ..
        })
    ));
    assert_eq!(
        build(vec![
            field("id", int(1)),
            field("nome", text("a")),
            field("codigos", ints(&[])),
            field("x", int(2))
        ]),
        ModelValueError::TooManyFields { limit: 3 }
    );
}

#[test]
fn limits_aggregate_across_fields_and_cancellation_prevents_construction() {
    let program =
        checked("model Cliente:\n    text nome\n    list text contatos\n    list int ids").unwrap();
    let schema = program.models().find("Cliente").unwrap();
    let fields = || {
        vec![
            field("nome", text("abc")),
            field(
                "contatos",
                DataValue::List {
                    element: ScalarKind::Text,
                    items: vec![ScalarValue::Text("é".into())],
                },
            ),
            field("ids", ints(&[1])),
        ]
    };
    let limits = RuntimeLimits {
        max_total_text_bytes: 4,
        ..RuntimeLimits::default()
    };
    assert!(matches!(
        ModelValue::construct_named(schema, fields(), limits, &control()),
        Err(ModelValueError::Data(DataError::TotalTextLimit {
            index: 1,
            ..
        }))
    ));
    let limits = RuntimeLimits {
        max_total_list_items: 1,
        ..RuntimeLimits::default()
    };
    assert!(matches!(
        ModelValue::construct_named(schema, fields(), limits, &control()),
        Err(ModelValueError::Data(DataError::TotalListLimit {
            index: 2,
            ..
        }))
    ));
    let token = CancellationToken::new();
    token.cancel();
    let cancelled = InvocationControl::new(token, Instant::now() + Duration::from_secs(60));
    assert!(matches!(
        ModelValue::construct_named(schema, fields(), RuntimeLimits::default(), &cancelled),
        Err(ModelValueError::Data(DataError::Control(
            ControlExit::Cancelled
        )))
    ));
}
