//! F6d.6c2 — finite composite values at the domain and JSON boundaries.

use std::time::{Duration, Instant};

use absoluta_core::RuntimeLimits;
use absoluta_core::backend_codec::CodecLimits;
use absoluta_core::backend_codec::domain::{decode_arguments, encode_return};
use absoluta_core::backend_compound::DataValue;
use absoluta_core::backend_contract::ScalarValue;
use absoluta_core::backend_control::{CancellationToken, InvocationControl};
use absoluta_core::backend_domain::{AtomKind, AtomValue, DomainKind, DomainReturn, DomainValue};
use absoluta_core::backend_model::{FieldValue, ModelValue, NamedField};
use absoluta_core::backend_project::ModuleProject;

const SOURCE: &str = "model Cliente:\n    text nome\nmodel Produto:\n    int id\n    text nome\nmodel Pedido:\n    Cliente cliente\n    list Produto itens\n    optional text observacao\n    optional Produto principal\n    optional list Produto brindes\npub fn consultar(Pedido pedido) -> Pedido:\n    return pedido\npub fn nome_cliente(Pedido pedido) -> text:\n    pedido.cliente.nome";

const BODY: &[u8] = br#"[{"cliente":{"nome":"Ana"},"itens":[{"id":1,"nome":"Caderno"}],"observacao":null,"principal":{"id":2,"nome":"Caneta"},"brindes":[]}]"#;
const ENCODED: &[u8] = br#"{"cliente":{"nome":"Ana"},"itens":[{"id":1,"nome":"Caderno"}],"observacao":null,"principal":{"id":2,"nome":"Caneta"},"brindes":[]}"#;

fn project() -> ModuleProject {
    ModuleProject::load_with("pedidos", &["consultar", "nome_cliente"], |name, _| {
        (name == "pedidos.abs").then(|| SOURCE.as_bytes().to_vec())
    })
    .unwrap()
}

fn control() -> InvocationControl {
    InvocationControl::new(
        CancellationToken::new(),
        Instant::now() + Duration::from_secs(60),
    )
}

#[test]
fn composite_json_roundtrip_and_domain_invoke_preserve_nested_values() {
    let project = project();
    let contract = project
        .export_domain_contract("pedidos", "pedidos", "consultar")
        .unwrap();
    let mut arguments = decode_arguments(
        &contract,
        BODY,
        CodecLimits::default(),
        RuntimeLimits::default(),
        &control(),
    )
    .unwrap();
    let argument = arguments.pop().unwrap();
    let encoded = encode_return(
        &contract,
        &DomainReturn::Value(argument.clone()),
        CodecLimits::default(),
        RuntimeLimits::default(),
        &control(),
    )
    .unwrap();
    assert_eq!(encoded, ENCODED);

    let report = project
        .invoke_domain_export(
            "pedidos",
            "pedidos",
            "consultar",
            vec![argument],
            RuntimeLimits::default(),
            &control(),
        )
        .unwrap();
    let returned = report.outcome.unwrap();
    assert_eq!(
        encode_return(
            &contract,
            &returned,
            CodecLimits::default(),
            RuntimeLimits::default(),
            &control(),
        )
        .unwrap(),
        ENCODED
    );

    let name_contract = project
        .export_domain_contract("pedidos", "pedidos", "nome_cliente")
        .unwrap();
    let arguments = decode_arguments(
        &name_contract,
        BODY,
        CodecLimits::default(),
        RuntimeLimits::default(),
        &control(),
    )
    .unwrap();
    let report = project
        .invoke_domain_export(
            "pedidos",
            "pedidos",
            "nome_cliente",
            arguments,
            RuntimeLimits::default(),
            &control(),
        )
        .unwrap();
    assert_eq!(
        encode_return(
            &name_contract,
            &report.outcome.unwrap(),
            CodecLimits::default(),
            RuntimeLimits::default(),
            &control(),
        )
        .unwrap(),
        br#""Ana""#
    );
}

#[test]
fn composite_json_is_strict_at_every_nesting_level() {
    let project = project();
    let contract = project
        .export_domain_contract("pedidos", "pedidos", "consultar")
        .unwrap();
    let invalid: &[&[u8]] = &[
        // nested extra / missing / duplicate / wrong type / null where not optional
        br#"[{"cliente":{"nome":"Ana","extra":1},"itens":[],"observacao":null,"principal":null,"brindes":null}]"#,
        br#"[{"cliente":{},"itens":[],"observacao":null,"principal":null,"brindes":null}]"#,
        br#"[{"cliente":{"nome":"Ana","nome":"Bia"},"itens":[],"observacao":null,"principal":null,"brindes":null}]"#,
        br#"[{"cliente":{"nome":1},"itens":[],"observacao":null,"principal":null,"brindes":null}]"#,
        br#"[{"cliente":null,"itens":[],"observacao":null,"principal":null,"brindes":null}]"#,
        br#"[{"cliente":{"nome":"Ana"},"itens":null,"observacao":null,"principal":null,"brindes":null}]"#,
        br#"[{"cliente":{"nome":"Ana"},"itens":[{"id":"1","nome":"Caderno"}],"observacao":null,"principal":null,"brindes":null}]"#,
        br#"[{"cliente":{"nome":"Ana"},"itens":[],"observacao":1,"principal":null,"brindes":null}]"#,
        br#"[{"cliente":{"nome":"Ana"},"itens":[],"observacao":null,"principal":{"id":2},"brindes":null}]"#,
        br#"[{"cliente":{"nome":"Ana"},"itens":[],"observacao":null,"principal":null,"brindes":[null]}]"#,
    ];
    for body in invalid {
        assert!(
            decode_arguments(
                &contract,
                body,
                CodecLimits::default(),
                RuntimeLimits::default(),
                &control(),
            )
            .is_err(),
            "{}",
            String::from_utf8_lossy(body)
        );
    }
}

#[test]
fn composite_boundary_budget_counts_nested_text_and_list_items() {
    let project = project();
    let contract = project
        .export_domain_contract("pedidos", "pedidos", "consultar")
        .unwrap();
    // Text: Ana(3) + Caderno(7) + Caneta(6) = 16. Lists: itens(1) + brindes(0) = 1.
    for limits in [
        RuntimeLimits {
            max_total_text_bytes: 15,
            ..RuntimeLimits::default()
        },
        RuntimeLimits {
            max_total_list_items: 0,
            ..RuntimeLimits::default()
        },
    ] {
        assert!(
            decode_arguments(&contract, BODY, CodecLimits::default(), limits, &control()).is_err()
        );
    }
    assert!(
        decode_arguments(
            &contract,
            BODY,
            CodecLimits::default(),
            RuntimeLimits {
                max_total_text_bytes: 16,
                max_total_list_items: 1,
                ..RuntimeLimits::default()
            },
            &control(),
        )
        .is_ok()
    );
}

#[test]
fn nested_foreign_model_identity_is_rejected() {
    let project = project();
    let foreign = self::project();
    let contract = project
        .export_domain_contract("pedidos", "pedidos", "consultar")
        .unwrap();
    let DomainKind::Atom(AtomKind::Model(kind)) = contract.parameters()[0] else {
        panic!("expected Pedido");
    };
    let registry = kind.registry().unwrap();
    let foreign_contract = foreign
        .export_domain_contract("pedidos", "pedidos", "consultar")
        .unwrap();
    let DomainKind::Atom(AtomKind::Model(foreign_kind)) = foreign_contract.parameters()[0] else {
        panic!("expected foreign Pedido");
    };
    let foreign_registry = foreign_kind.registry().unwrap();
    let foreign_cliente = ModelValue::construct_named_in(
        foreign_registry.find("pedidos.Cliente").unwrap(),
        Some(foreign_registry),
        vec![NamedField {
            name: "nome".into(),
            value: FieldValue::Data(DataValue::Scalar(ScalarValue::Text("Ana".into()))),
        }],
        RuntimeLimits::default(),
        &control(),
    )
    .unwrap();
    let produto = registry.find("pedidos.Produto").unwrap();
    let result = ModelValue::construct_named_in(
        kind.schema(),
        Some(registry),
        vec![
            NamedField {
                name: "cliente".into(),
                value: FieldValue::Model(Box::new(foreign_cliente)),
            },
            NamedField {
                name: "itens".into(),
                value: FieldValue::ModelList {
                    element: produto,
                    items: Vec::new(),
                },
            },
            NamedField {
                name: "observacao".into(),
                value: FieldValue::Optional(None),
            },
            NamedField {
                name: "principal".into(),
                value: FieldValue::Optional(None),
            },
            NamedField {
                name: "brindes".into(),
                value: FieldValue::Optional(None),
            },
        ],
        RuntimeLimits::default(),
        &control(),
    );
    assert!(result.is_err());

    // The same shape with the local Cliente is accepted and validates.
    let cliente = ModelValue::construct_named_in(
        registry.find("pedidos.Cliente").unwrap(),
        Some(registry),
        vec![NamedField {
            name: "nome".into(),
            value: FieldValue::Data(DataValue::Scalar(ScalarValue::Text("Ana".into()))),
        }],
        RuntimeLimits::default(),
        &control(),
    )
    .unwrap();
    let pedido = ModelValue::construct_named_in(
        kind.schema(),
        Some(registry),
        vec![
            NamedField {
                name: "cliente".into(),
                value: FieldValue::Model(Box::new(cliente)),
            },
            NamedField {
                name: "itens".into(),
                value: FieldValue::ModelList {
                    element: produto,
                    items: Vec::new(),
                },
            },
            NamedField {
                name: "observacao".into(),
                value: FieldValue::Optional(None),
            },
            NamedField {
                name: "principal".into(),
                value: FieldValue::Optional(None),
            },
            NamedField {
                name: "brindes".into(),
                value: FieldValue::Optional(None),
            },
        ],
        RuntimeLimits::default(),
        &control(),
    )
    .unwrap();
    contract
        .validate_arguments(
            &[DomainValue::Atom(AtomValue::Model(pedido))],
            RuntimeLimits::default(),
            &control(),
        )
        .unwrap();
}
