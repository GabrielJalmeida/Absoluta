//! Synthetic ERP data. Internal contracts, not new .abs value syntax.

use std::time::{Duration, Instant};

use absoluta_core::backend_compound::{DataError, DataKind, DataValue};
use absoluta_core::backend_contract::{ScalarKind, ScalarValue};
use absoluta_core::backend_control::{CancellationToken, ControlExit, InvocationControl};
use absoluta_core::backend_domain::{
    AtomKind, AtomValue, DomainContract, DomainError, DomainKind, DomainReturn, DomainReturnKind,
    DomainValue, ModelKind,
};
use absoluta_core::backend_model::{FieldValue, ModelValue, NamedField};
use absoluta_core::model_schema::ModelSchema;
use absoluta_core::{
    CheckedProgram, FileId, RuntimeLimits, SourceFile, check_program, lower_program, parse_program,
    resolve_program,
};

const MODELS: &str = "model Produto:\n    int id\n    text nome\n    list int codigos\nmodel Pedido:\n    int id\n    text nome\n    list int codigos";

fn program() -> CheckedProgram {
    let source = SourceFile::from_bytes(
        FileId::new(1),
        "domain.abs".into(),
        MODELS.as_bytes().to_vec(),
    )
    .unwrap();
    check_program(resolve_program(lower_program(parse_program(&source).unwrap())).unwrap()).unwrap()
}

fn control() -> InvocationControl {
    InvocationControl::new(
        CancellationToken::new(),
        Instant::now() + Duration::from_secs(60),
    )
}

fn int(value: i64) -> DataValue {
    DataValue::Scalar(ScalarValue::Int(value))
}

fn text(value: &str) -> DataValue {
    DataValue::Scalar(ScalarValue::Text(value.into()))
}

fn model<'a>(schema: &'a ModelSchema, name: &str, control: &InvocationControl) -> ModelValue<'a> {
    ModelValue::construct_named(
        schema,
        vec![
            NamedField {
                name: "id".into(),
                value: FieldValue::Data(int(1)),
            },
            NamedField {
                name: "nome".into(),
                value: FieldValue::Data(text(name)),
            },
            NamedField {
                name: "codigos".into(),
                value: FieldValue::Data(DataValue::List {
                    element: ScalarKind::Int,
                    items: vec![ScalarValue::Int(1)],
                }),
            },
        ],
        RuntimeLimits::default(),
        control,
    )
    .unwrap()
}

#[test]
fn nominal_parameter_and_return_reject_structural_and_foreign_matches() {
    let program = program();
    let foreign = self::program();
    let control = control();
    let p = program.models().find("Produto").unwrap();
    let o = program.models().find("Pedido").unwrap();
    let f = foreign.models().find("Produto").unwrap();
    let kind = DomainKind::Atom(AtomKind::Model(ModelKind::new(p)));
    let contract = DomainContract::new(vec![kind], DomainReturnKind::Value(kind));
    for schema in [o, f] {
        let argument = DomainValue::Atom(AtomValue::Model(model(schema, "Notebook", &control)));
        assert_eq!(
            contract.validate_arguments(&[argument], RuntimeLimits::default(), &control),
            Err(DomainError::Type { index: 0 })
        );
    }
    let value = DomainValue::Atom(AtomValue::Model(model(p, "Notebook", &control)));
    contract
        .validate_arguments(&[value], RuntimeLimits::default(), &control)
        .unwrap();
    contract
        .validate_return(
            &DomainReturn::Value(DomainValue::Atom(AtomValue::Model(model(
                p, "Notebook", &control,
            )))),
            RuntimeLimits::default(),
            &control,
        )
        .unwrap();
    assert_eq!(
        contract.validate_return(&DomainReturn::Unit, RuntimeLimits::default(), &control),
        Err(DomainError::ReturnKind)
    );
}

#[test]
fn typed_empty_model_list_and_mixed_nominal_list() {
    let program = program();
    let control = control();
    let p = program.models().find("Produto").unwrap();
    let o = program.models().find("Pedido").unwrap();
    let element = ModelKind::new(p);
    let contract = DomainContract::new(
        vec![DomainKind::Atom(AtomKind::ModelList(element))],
        DomainReturnKind::Unit,
    );
    for items in [
        vec![],
        vec![model(p, "A", &control), model(p, "B", &control)],
    ] {
        let list = DomainValue::Atom(AtomValue::ModelList { element, items });
        contract
            .validate_arguments(&[list], RuntimeLimits::default(), &control)
            .unwrap();
    }
    let mixed = DomainValue::Atom(AtomValue::ModelList {
        element,
        items: vec![model(p, "A", &control), model(o, "B", &control)],
    });
    assert_eq!(
        contract.validate_arguments(&[mixed], RuntimeLimits::default(), &control),
        Err(DomainError::ModelElement { index: 0, item: 1 })
    );
    let wrong_empty = DomainValue::Atom(AtomValue::ModelList {
        element: ModelKind::new(o),
        items: vec![],
    });
    assert_eq!(
        contract.validate_arguments(&[wrong_empty], RuntimeLimits::default(), &control),
        Err(DomainError::Type { index: 0 })
    );
}

#[test]
fn optional_keeps_the_exact_type_even_when_absent() {
    let control = control();
    let element = AtomKind::Data(DataKind::Scalar(ScalarKind::Text));
    let wrong = AtomKind::Data(DataKind::Scalar(ScalarKind::Int));
    let contract = DomainContract::new(vec![DomainKind::Optional(element)], DomainReturnKind::Unit);
    for value in [None, Some(AtomValue::Data(text("11999999999")))] {
        contract
            .validate_arguments(
                &[DomainValue::Optional { element, value }],
                RuntimeLimits::default(),
                &control,
            )
            .unwrap();
    }
    assert_eq!(
        contract.validate_arguments(
            &[DomainValue::Optional {
                element: wrong,
                value: None
            }],
            RuntimeLimits::default(),
            &control,
        ),
        Err(DomainError::Type { index: 0 })
    );
    assert_eq!(
        contract.validate_arguments(
            &[DomainValue::Optional {
                element,
                value: Some(AtomValue::Data(int(1)))
            }],
            RuntimeLimits::default(),
            &control,
        ),
        Err(DomainError::PayloadType { index: 0 })
    );
}

#[test]
fn result_validates_both_declared_branches_and_active_payload() {
    let control = control();
    let program = program();
    let schema = program.models().find("Produto").unwrap();
    let success = AtomKind::Model(ModelKind::new(schema));
    let failure = AtomKind::Data(DataKind::Scalar(ScalarKind::Text));
    let kind = DomainKind::Result { success, failure };
    let contract = DomainContract::new(vec![], DomainReturnKind::Value(kind));
    for outcome in [
        Ok(AtomValue::Model(model(schema, "Notebook", &control))),
        Err(AtomValue::Data(text("Sem estoque"))),
    ] {
        contract
            .validate_return(
                &DomainReturn::Value(DomainValue::Result {
                    success,
                    failure,
                    outcome,
                }),
                RuntimeLimits::default(),
                &control,
            )
            .unwrap();
    }
    let invalid = DomainReturn::Value(DomainValue::Result {
        success,
        failure,
        outcome: Err(AtomValue::Data(int(5))),
    });
    assert_eq!(
        contract.validate_return(&invalid, RuntimeLimits::default(), &control),
        Err(DomainError::PayloadType { index: 0 })
    );
    let wrong_inactive_kind = DomainReturn::Value(DomainValue::Result {
        success,
        failure: AtomKind::Data(DataKind::Scalar(ScalarKind::Int)),
        outcome: Ok(AtomValue::Model(model(schema, "Notebook", &control))),
    });
    assert_eq!(
        contract.validate_return(&wrong_inactive_kind, RuntimeLimits::default(), &control),
        Err(DomainError::Type { index: 0 })
    );
}

#[test]
fn outer_list_and_inner_fields_share_aggregate_budget() {
    let program = program();
    let control = control();
    let schema = program.models().find("Produto").unwrap();
    let element = ModelKind::new(schema);
    let atom = AtomKind::ModelList(element);
    let contract = DomainContract::new(vec![DomainKind::Optional(atom)], DomainReturnKind::Unit);
    let args = [DomainValue::Optional {
        element: atom,
        value: Some(AtomValue::ModelList {
            element,
            items: vec![model(schema, "AB", &control), model(schema, "CD", &control)],
        }),
    }];
    let limits = RuntimeLimits {
        max_total_list_items: 3,
        ..RuntimeLimits::default()
    };
    assert!(matches!(
        contract.validate_arguments(&args, limits, &control),
        Err(DomainError::Data(DataError::TotalListLimit { .. }))
    ));
    let limits = RuntimeLimits {
        max_total_text_bytes: 3,
        ..RuntimeLimits::default()
    };
    assert!(matches!(
        contract.validate_arguments(&args, limits, &control),
        Err(DomainError::Data(DataError::TotalTextLimit { .. }))
    ));
    contract
        .validate_arguments(&args, RuntimeLimits::default(), &control)
        .unwrap();
}

#[test]
fn aggregate_budget_applies_across_argument_positions() {
    let program = program();
    let control = control();
    let schema = program.models().find("Produto").unwrap();
    let atom = AtomKind::Model(ModelKind::new(schema));
    let contract = DomainContract::new(
        vec![DomainKind::Atom(atom), DomainKind::Optional(atom)],
        DomainReturnKind::Unit,
    );
    let args = [
        DomainValue::Atom(AtomValue::Model(model(schema, "AB", &control))),
        DomainValue::Optional {
            element: atom,
            value: Some(AtomValue::Model(model(schema, "CD", &control))),
        },
    ];
    let limits = RuntimeLimits {
        max_total_text_bytes: 3,
        ..RuntimeLimits::default()
    };
    assert!(matches!(
        contract.validate_arguments(&args, limits, &control),
        Err(DomainError::Data(DataError::TotalTextLimit {
            index: 1,
            ..
        }))
    ));
}

#[test]
fn cancellation_rejects_even_empty_or_absent_payloads() {
    let token = CancellationToken::new();
    let control = InvocationControl::new(token.clone(), Instant::now() + Duration::from_secs(60));
    token.cancel();
    let element = AtomKind::Data(DataKind::Scalar(ScalarKind::Text));
    let contract = DomainContract::new(vec![DomainKind::Optional(element)], DomainReturnKind::Unit);
    assert!(matches!(
        contract.validate_arguments(
            &[DomainValue::Optional {
                element,
                value: None
            }],
            RuntimeLimits::default(),
            &control
        ),
        Err(DomainError::Data(DataError::Control(
            ControlExit::Cancelled
        )))
    ));
}
