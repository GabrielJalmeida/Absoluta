//! F6d.1i — trusted local invocation of nominal domain values.

use std::time::{Duration, Instant};

use absoluta_core::RuntimeLimits;
use absoluta_core::backend_compound::{DataError, DataValue};
use absoluta_core::backend_contract::{ScalarKind, ScalarValue};
use absoluta_core::backend_control::{CancellationToken, InvocationControl};
use absoluta_core::backend_domain::{
    AtomKind, AtomValue, DomainError, DomainInvokeError, DomainKind, DomainReturn, DomainValue,
    ModelKind,
};
use absoluta_core::backend_model::{FieldValue, ModelValue, NamedField};
use absoluta_core::backend_project::{ModuleProject, ProjectError};

const SOURCE: &str = "model Produto:\n    text nome\n    list int quantidades\nmodel Outro:\n    text nome\n    list int quantidades\npub fn consultar(Produto p) -> Produto:\n    return p\npub fn listar(list Produto produtos) -> list Produto:\n    return produtos\npub fn escala(int n) -> int:\n    n + 1\npub fn outro(Outro p) -> Outro:\n    return p\npub fn escondido(Produto p) -> Produto:\n    return p";

fn project() -> ModuleProject {
    ModuleProject::load_with(
        "estoque",
        &["consultar", "listar", "escala", "outro"],
        |name, _| (name == "estoque.abs").then(|| SOURCE.as_bytes().to_vec()),
    )
    .unwrap()
}

fn control() -> InvocationControl {
    InvocationControl::new(
        CancellationToken::new(),
        Instant::now() + Duration::from_secs(60),
    )
}

fn kind<'a>(project: &'a ModuleProject, name: &str) -> ModelKind<'a> {
    let contract = project
        .export_domain_contract("estoque", "estoque", name)
        .unwrap();
    match contract.parameters()[0] {
        DomainKind::Atom(AtomKind::Model(kind) | AtomKind::ModelList(kind)) => kind,
        _ => panic!("expected nominal kind"),
    }
}

fn model(kind: ModelKind<'_>) -> ModelValue<'_> {
    ModelValue::construct_named(
        kind.schema(),
        vec![
            NamedField {
                name: "nome".into(),
                value: FieldValue::Data(DataValue::Scalar(ScalarValue::Text("caderno".into()))),
            },
            NamedField {
                name: "quantidades".into(),
                value: FieldValue::Data(DataValue::List {
                    element: ScalarKind::Int,
                    items: vec![ScalarValue::Int(3), ScalarValue::Int(7)],
                }),
            },
        ],
        RuntimeLimits::default(),
        &control(),
    )
    .unwrap()
}

#[test]
fn nominal_identity_preserves_fields_and_runtime_charges() {
    let project = project();
    let kind = kind(&project, "consultar");
    let report = project
        .invoke_domain_export(
            "estoque",
            "estoque",
            "consultar",
            vec![DomainValue::Atom(AtomValue::Model(model(kind)))],
            RuntimeLimits::default(),
            &control(),
        )
        .unwrap();
    let DomainReturn::Value(DomainValue::Atom(AtomValue::Model(value))) = report.outcome.unwrap()
    else {
        panic!("expected model");
    };
    assert!(value.belongs_to(kind.schema()));
    assert_eq!(
        value.data_field("nome"),
        Some(&DataValue::Scalar(ScalarValue::Text("caderno".into())))
    );
    let usage = report.usage.unwrap();
    assert_eq!(usage.text_bytes.charged, 14);
    assert_eq!(usage.list_items.charged, 4);
    assert_eq!(usage.console_output_bytes.charged, 0);
}

#[test]
fn typed_empty_and_populated_model_lists_round_trip() {
    let project = project();
    let element = kind(&project, "listar");
    for count in [0, 2] {
        let items = (0..count).map(|_| model(element)).collect();
        let report = project
            .invoke_domain_export(
                "estoque",
                "estoque",
                "listar",
                vec![DomainValue::Atom(AtomValue::ModelList { element, items })],
                RuntimeLimits::default(),
                &control(),
            )
            .unwrap();
        let DomainReturn::Value(DomainValue::Atom(AtomValue::ModelList {
            element: actual,
            items,
        })) = report.outcome.unwrap()
        else {
            panic!("expected list");
        };
        assert_eq!(actual, element);
        assert_eq!(items.len(), count);
        assert!(items.iter().all(|item| item.belongs_to(element.schema())));
        assert_eq!(report.usage.unwrap().list_items.charged, count * 6);
    }
}

#[test]
fn rejects_foreign_and_structurally_equal_models_before_evaluation() {
    let project = project();
    let foreign = self::project();
    for other in [kind(&project, "outro"), kind(&foreign, "consultar")] {
        let report = project
            .invoke_domain_export(
                "estoque",
                "estoque",
                "consultar",
                vec![DomainValue::Atom(AtomValue::Model(model(other)))],
                RuntimeLimits::default(),
                &control(),
            )
            .unwrap();
        assert!(matches!(
            report.outcome,
            Err(DomainInvokeError::Domain(DomainError::Type { index: 0 }))
        ));
        assert!(report.usage.is_none());
    }
}

#[test]
fn model_lists_and_fields_share_boundary_and_evaluator_budgets() {
    let project = project();
    let element = kind(&project, "listar");
    let call = |max_total_list_items| {
        project
            .invoke_domain_export(
                "estoque",
                "estoque",
                "listar",
                vec![DomainValue::Atom(AtomValue::ModelList {
                    element,
                    items: vec![model(element)],
                })],
                RuntimeLimits {
                    max_total_list_items,
                    ..RuntimeLimits::default()
                },
                &control(),
            )
            .unwrap()
    };
    let boundary = call(2);
    assert!(matches!(
        boundary.outcome,
        Err(DomainInvokeError::Domain(DomainError::Data(
            DataError::TotalListLimit { .. }
        )))
    ));
    assert!(boundary.usage.is_none());
    let runtime = call(5);
    assert!(matches!(
        runtime.outcome,
        Err(DomainInvokeError::Compound(_))
    ));
    assert!(runtime.usage.unwrap().list_items.denied_charge);
    assert!(call(6).outcome.is_ok());
}

#[test]
fn narrow_compound_api_is_not_widened_and_public_visibility_is_not_authority() {
    let project = project();
    let kind = kind(&project, "consultar");
    assert!(matches!(
        project.invoke_export(
            "estoque",
            "estoque",
            "consultar",
            vec![],
            RuntimeLimits::default(),
            &control()
        ),
        Err(ProjectError::Invocation(_))
    ));
    assert!(
        project
            .invoke_export(
                "estoque",
                "estoque",
                "escala",
                vec![DataValue::Scalar(ScalarValue::Int(3))],
                RuntimeLimits::default(),
                &control(),
            )
            .unwrap()
            .outcome
            .is_ok()
    );
    assert!(matches!(
        project.invoke_domain_export(
            "estoque",
            "estoque",
            "escondido",
            vec![DomainValue::Atom(AtomValue::Model(model(kind)))],
            RuntimeLimits::default(),
            &control(),
        ),
        Err(ProjectError::NotExported)
    ));
}

#[test]
fn effectful_nominal_export_and_duplicate_allowlist_fail_closed() {
    let effect =
        "model Produto:\n    int id\npub fn f(Produto p) -> Produto:\n    show p.id\n    return p";
    assert!(matches!(
        ModuleProject::load_with("estoque", &["f"], |_, _| Some(effect.as_bytes().to_vec())),
        Err(ProjectError::InvalidExport { .. })
    ));
    assert!(matches!(
        ModuleProject::load_with("estoque", &["consultar", "consultar"], |_, _| Some(
            SOURCE.as_bytes().to_vec()
        )),
        Err(ProjectError::InvalidExport { .. })
    ));
}
