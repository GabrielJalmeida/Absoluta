//! F6d.3a — immutable list transitions and pure Produto rules.

use std::time::{Duration, Instant};

use absoluta_core::backend_compound::DataValue;
use absoluta_core::backend_contract::ScalarValue;
use absoluta_core::backend_control::{CancellationToken, InvocationControl};
use absoluta_core::backend_domain::{
    AtomKind, AtomValue, DomainKind, DomainReturn, DomainValue, ModelKind,
};
use absoluta_core::backend_model::{ModelValue, NamedField};
use absoluta_core::backend_project::ModuleProject;
use absoluta_core::{
    Builtin, CheckedProgram, Diagnostic, DiagnosticCode, Effect, RuntimeHost, RuntimeLimits,
    SourceFile, analyze_effects, check_program, lower_program, parse_program, resolve_program,
    run_program,
};

const TRANSITIONS: &str = include_str!("../../../examples/core/produto_transitions.abs");

fn crlf(source: &str) -> String {
    source.replace("\r\n", "\n").replace('\n', "\r\n")
}

fn transition_definitions(source: &str) -> String {
    source
        .split("Produto caderno:")
        .next()
        .unwrap()
        .trim_end_matches(['\r', '\n'])
        .replace("fn criar", "pub fn criar")
}
const PREFIX: &str = "model Produto:\n    int id\n    text nome\n    int quantidade\nmodel Pedido:\n    int id\n    text nome\n    int quantidade\nProduto p1:\n    id: 1\n    nome: \"A\"\n    quantidade: 2\nProduto p2:\n    id: 2\n    nome: \"B\"\n    quantidade: 3\nPedido pedido:\n    id: 3\n    nome: \"C\"\n    quantidade: 4\nlist Produto produtos = [p1]\n";

fn checked(text: &str) -> Result<CheckedProgram, Diagnostic> {
    let source = SourceFile::from_bytes(
        absoluta_core::FileId::new(1),
        "list_transitions.abs".into(),
        text.as_bytes().to_vec(),
    )
    .unwrap();
    check_program(resolve_program(lower_program(parse_program(&source)?))?)
}

#[derive(Default)]
struct Host(String);

impl RuntimeHost for Host {
    fn emit_output(&mut self, text: &str) -> Result<(), String> {
        self.0.push_str(text);
        Ok(())
    }
}

fn output(text: &str) -> Result<String, Diagnostic> {
    output_with_limits(text, RuntimeLimits::default())
}

fn output_with_limits(text: &str, limits: RuntimeLimits) -> Result<String, Diagnostic> {
    let program = checked(text)?;
    let mut host = Host::default();
    run_program(&program, &mut host, limits)?;
    Ok(host.0)
}

#[test]
fn scalar_transitions_are_immutable_and_len_preserves_existing_lists() {
    let source = "numeros = [10, 20]\n\
        adicionados = append(numeros, 30)\n\
        substituidos = replace(adicionados, 1, 99)\n\
        removidos = remove(substituidos, 0)\n\
        show numeros\n\
        show adicionados\n\
        show substituidos\n\
        show removidos\n\
        show len(numeros)\n\
        show len(removidos)";
    assert_eq!(
        output(source).unwrap(),
        "[10, 20]\n[10, 20, 30]\n[10, 99, 30]\n[99, 30]\n2\n2\n"
    );
}

#[test]
fn inferred_scalar_function_preserves_list_type_through_transitions() {
    let source = "fn transformar(valores):\n    return remove(replace(append(valores, 30), 0, 99), 1)\n\
        resultado = transformar([10, 20])\n\
        show resultado\n\
        show len(resultado)";
    assert_eq!(output(source).unwrap(), "[99, 30]\n2\n");
}

#[test]
fn nominal_transitions_return_new_exact_lists_without_mutating_original() {
    let source = format!(
        "{PREFIX}\
        list Produto adicionados = append(produtos, p2)\n\
        Produto substituto:\n    id: 9\n    nome: \"Z\"\n    quantidade: 8\n\
        list Produto substituidos = replace(adicionados, 0, substituto)\n\
        list Produto removidos = remove(substituidos, 1)\n\
        show len(produtos)\n\
        show len(adicionados)\n\
        show len(removidos)\n\
        for produto in produtos:\n    show produto.id\n\
        for produto in substituidos:\n    show produto.id\n\
        for produto in removidos:\n    show produto.nome"
    );
    assert_eq!(output(&source).unwrap(), "1\n2\n1\n1\n9\n2\nZ\n");
}

#[test]
fn transition_names_are_pure_builtins_and_reserved() {
    for name in ["append", "replace", "remove"] {
        let builtin = Builtin::lookup(name).unwrap();
        assert!(builtin.is_list_transition());
        assert!(builtin.spec().effects.is_empty());
        assert!(checked(&format!("fn {name}(int n) -> int:\n    n")).is_err());
    }
    let program = checked(&format!(
        "{PREFIX}list Produto adicionados = append(produtos, p2)\nshow len(adicionados)"
    ))
    .unwrap();
    let requirements = analyze_effects(&program).unwrap();
    assert!(
        requirements
            .iter()
            .all(|requirement| requirement.effect == Effect::ConsoleWrite)
    );
}

#[test]
fn exact_item_and_index_types_fail_closed() {
    for tail in [
        "list Produto x = append(produtos, pedido)",
        "list Produto x = append(produtos, 1)",
        "list Produto x = replace(produtos, true, p2)",
        "list Produto x = replace(produtos, 0, pedido)",
        "list Produto x = remove(produtos, \"0\")",
        "numeros = [1]\nx = append(numeros, \"2\")",
        "numeros = [1]\nx = replace(numeros, 0.0, 2)",
        "x = append(1, 2)",
        "x = len(p1)",
        "x = append(produtos)",
        "x = replace(produtos, 0)",
        "x = remove(produtos, 0, p2)",
    ] {
        assert!(
            checked(&format!("{PREFIX}{tail}")).is_err(),
            "accepted {tail}"
        );
    }
}

#[test]
fn invalid_indexes_are_controlled_and_original_remains_usable() {
    for tail in [
        "list Produto x = replace(produtos, -1, p2)",
        "list Produto x = replace(produtos, 1, p2)",
        "list Produto x = remove(produtos, -1)",
        "list Produto x = remove(produtos, 1)",
    ] {
        let error = output(&format!("{PREFIX}{tail}")).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::IndexOutOfBounds, "{tail}");
    }
    assert_eq!(
        output(&format!("{PREFIX}show len(produtos)")).unwrap(),
        "1\n"
    );
}

#[test]
fn append_enforces_size_and_cumulative_list_limits() {
    let source = "numeros = [1, 2]\nshow append(numeros, 3)";
    let size = RuntimeLimits {
        max_list_items: 2,
        ..RuntimeLimits::default()
    };
    assert_eq!(
        output_with_limits(source, size).unwrap_err().code,
        DiagnosticCode::RuntimeLimit
    );

    // The literal charges two items, evaluating the variable charges its
    // two-item copy, and append charges the one genuinely new slot.
    let cumulative = RuntimeLimits {
        max_total_list_items: 4,
        ..RuntimeLimits::default()
    };
    assert_eq!(
        output_with_limits(source, cumulative).unwrap_err().code,
        DiagnosticCode::RuntimeLimit
    );
    let cumulative = RuntimeLimits {
        max_total_list_items: 5,
        ..RuntimeLimits::default()
    };
    assert_eq!(
        output_with_limits(source, cumulative).unwrap(),
        "[1, 2, 3]\n"
    );
}

#[test]
fn nominal_len_does_not_copy_the_snapshot() {
    // Constructing the one-item list is the only list-item charge. Counting
    // the binding must not materialize a second copy of the model list.
    let limits = RuntimeLimits {
        max_total_list_items: 1,
        ..RuntimeLimits::default()
    };
    assert_eq!(
        output_with_limits(&format!("{PREFIX}show len(produtos)"), limits).unwrap(),
        "1\n"
    );
}

#[test]
fn produto_example_proves_create_list_and_original_snapshot() {
    assert_eq!(
        output(TRANSITIONS).unwrap(),
        "true\n2\n1\nCaderno\nCaneta\n"
    );
}

#[test]
fn produto_example_executes_with_crlf_line_endings() {
    assert_eq!(
        output(&crlf(TRANSITIONS)).unwrap(),
        "true\n2\n1\nCaderno\nCaneta\n"
    );
}

#[test]
fn produto_transitions_cover_update_delete_consult_and_failures() {
    let source = format!(
        "{TRANSITIONS}\n\
        Produto atualizado:\n    id: 2\n    nome: \"Caneta azul\"\n    quantidade: 7\n\
        result list Produto text atualizacao = atualizar(criados, atualizado)\n\
        list Produto atualizados = value(atualizacao)\n\
        for produto in atualizados:\n    show produto.nome\n\
        result list Produto text exclusao = excluir(atualizados, 1)\n\
        list Produto restantes = value(exclusao)\n\
        show len(restantes)\n\
        show len(atualizados)\n\
        optional Produto encontrado = consultar(restantes, 2)\n\
        show has(encontrado)\n\
        Produto recebido = value(encontrado)\n\
        show recebido.quantidade\n\
        optional Produto ausente = consultar(restantes, 99)\n\
        show has(ausente)\n\
        result list Produto text duplicado = criar(restantes, atualizado)\n\
        show is_ok(duplicado)\n\
        show error(duplicado)\n\
        result list Produto text inexistente = excluir(restantes, 99)\n\
        show error(inexistente)\n\
        result list Produto text atualizacao_inexistente = atualizar(restantes, caderno)\n\
        show error(atualizacao_inexistente)\n\
        show len(restantes)"
    );
    assert_eq!(
        output(&source).unwrap(),
        "true\n2\n1\nCaderno\nCaneta\nCaderno\nCaneta azul\n1\n2\ntrue\n7\nfalse\nfalse\nproduto duplicado\nproduto nao encontrado\nproduto nao encontrado\n1\n"
    );
}

#[test]
fn produto_validation_rejects_invalid_values_without_changing_snapshot() {
    let source = format!(
        "{TRANSITIONS}\n\
        Produto id_invalido:\n    id: 0\n    nome: \"X\"\n    quantidade: 1\n\
        Produto nome_vazio:\n    id: 3\n    nome: \"\"\n    quantidade: 1\n\
        Produto quantidade_negativa:\n    id: 4\n    nome: \"Y\"\n    quantidade: -1\n\
        result list Produto text a = criar(criados, id_invalido)\n\
        show error(a)\n\
        result list Produto text b = criar(criados, nome_vazio)\n\
        show error(b)\n\
        result list Produto text c = atualizar(criados, quantidade_negativa)\n\
        show error(c)\n\
        result list Produto text d = excluir(criados, 0)\n\
        show error(d)\n\
        show len(criados)"
    );
    assert_eq!(
        output(&source).unwrap(),
        "true\n2\n1\nCaderno\nCaneta\nid deve ser positivo\nnome nao pode ser vazio\nquantidade nao pode ser negativa\nid deve ser positivo\n2\n"
    );
}

fn control() -> InvocationControl {
    InvocationControl::new(
        CancellationToken::new(),
        Instant::now() + Duration::from_secs(60),
    )
}

fn product<'a>(kind: ModelKind<'a>, id: i64) -> ModelValue<'a> {
    ModelValue::construct_named(
        kind.schema(),
        vec![
            NamedField {
                name: "id".into(),
                value: DataValue::Scalar(ScalarValue::Int(id)),
            },
            NamedField {
                name: "nome".into(),
                value: DataValue::Scalar(ScalarValue::Text(format!("Produto {id}"))),
            },
            NamedField {
                name: "quantidade".into(),
                value: DataValue::Scalar(ScalarValue::Int(1)),
            },
        ],
        RuntimeLimits::default(),
        &control(),
    )
    .unwrap()
}

#[test]
fn produto_capacity_is_enforced_by_the_pure_transition() {
    // Force the Windows checkout shape even when this test runs on Linux.
    // Splitting on the marker alone leaves the preceding CRLF at the end of
    // the definitions; removing that final line break must not leave a lone CR.
    let definitions = transition_definitions(&crlf(TRANSITIONS));
    let project = ModuleProject::load_with("estoque", &["criar"], |name, _| {
        (name == "estoque.abs").then(|| definitions.as_bytes().to_vec())
    })
    .unwrap();
    let contract = project
        .export_domain_contract("estoque", "estoque", "criar")
        .unwrap();
    let DomainKind::Atom(AtomKind::ModelList(kind)) = contract.parameters()[0] else {
        panic!("expected product list");
    };

    for (count, expected) in [(999, None), (1000, Some("capacidade maxima atingida"))] {
        let items = (1..=count).map(|id| product(kind, id)).collect();
        let report = project
            .invoke_domain_export(
                "estoque",
                "estoque",
                "criar",
                vec![
                    DomainValue::Atom(AtomValue::ModelList {
                        element: kind,
                        items,
                    }),
                    DomainValue::Atom(AtomValue::Model(product(kind, 1001))),
                ],
                RuntimeLimits::default(),
                &control(),
            )
            .unwrap();
        let DomainReturn::Value(DomainValue::Result { outcome, .. }) = report.outcome.unwrap()
        else {
            panic!("expected result");
        };
        match (outcome, expected) {
            (Ok(AtomValue::ModelList { items, .. }), None) => assert_eq!(items.len(), 1000),
            (
                Err(AtomValue::Data(DataValue::Scalar(ScalarValue::Text(message)))),
                Some(expected),
            ) => assert_eq!(message, expected),
            _ => panic!("unexpected capacity outcome"),
        }
    }
}
