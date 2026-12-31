//! F6d.1h — explicit nominal list signatures and model result bindings.

use absoluta_core::backend_compound::{CompoundContract, DataError};
use absoluta_core::backend_domain::{
    AtomKind, DomainContract, DomainKind, DomainReturnKind, ModelKind,
};
use absoluta_core::{
    CheckedProgram, Diagnostic, DiagnosticCode, FileId, RuntimeHost, RuntimeLimits,
    SignatureAnnotation, SourceFile, StmtKind, Type, check_program, lower_program, parse_program,
    resolve_program, run_program,
};

const MODEL: &str = "model Produto:\n    int id\n";
const VALUES: &str =
    "Produto p1:\n    id: 3\nProduto p2:\n    id: 7\nlist Produto produtos = [p1, p2]\n";

fn source(text: &str) -> SourceFile {
    SourceFile::from_bytes(
        FileId::new(1),
        "nominal_fn.abs".into(),
        text.as_bytes().to_vec(),
    )
    .unwrap()
}

fn checked(text: &str) -> Result<CheckedProgram, Diagnostic> {
    check_program(resolve_program(lower_program(parse_program(&source(
        text,
    ))?))?)
}

#[derive(Default)]
struct Host(String);

impl RuntimeHost for Host {
    fn emit_output(&mut self, text: &str) -> Result<(), String> {
        self.0.push_str(text);
        Ok(())
    }
}

fn output(text: &str, limits: RuntimeLimits) -> Result<String, Diagnostic> {
    let program = checked(text)?;
    let mut host = Host::default();
    run_program(&program, &mut host, limits)?;
    Ok(host.0)
}

#[test]
fn approved_nominal_list_signature_preserves_model_identity() {
    let text =
        format!("{MODEL}fn listar(list Produto produtos) -> list Produto:\n    return produtos");
    let ast = parse_program(&source(&text)).unwrap();
    let StmtKind::Function(function) = &ast.statements[1].kind else {
        panic!("expected function");
    };
    assert!(
        matches!(&function.parameters[0].annotation, Some(SignatureAnnotation::ModelList { name, .. }) if name == "Produto")
    );
    assert!(
        matches!(&function.return_type, Some(SignatureAnnotation::ModelList { name, .. }) if name == "Produto")
    );
    let program = checked(&text).unwrap();
    let schema = program.models().find("Produto").unwrap();
    let f = &program.functions()[0];
    assert_eq!(f.parameter_types(), &[Type::ModelList(schema.id())]);
    assert_eq!(f.return_type(), Type::ModelList(schema.id()));
    let kind = DomainKind::Atom(AtomKind::ModelList(ModelKind::new(schema)));
    let contract = DomainContract::from_checked(&program, f).unwrap();
    assert_eq!(contract.parameters(), &[kind]);
    assert_eq!(contract.return_kind(), DomainReturnKind::Value(kind));
    assert!(matches!(
        CompoundContract::from_checked(&program, f),
        Err(DataError::UnsupportedParameter { index: 0 })
    ));
}

#[test]
fn list_arguments_returns_and_iteration_work_across_fresh_frames() {
    let text = format!(
        "{MODEL}fn listar(list Produto produtos) -> list Produto:\n    return produtos\nfn total(list Produto produtos) -> int:\n    soma = 0\n    for produto in produtos:\n        soma = soma + produto.id\n    soma\nfn ler(Produto p) -> int:\n    p.id\n{VALUES}show total(listar(produtos))\nshow ler(listar(produtos)[1])\nshow total(produtos)"
    );
    assert_eq!(
        output(&text, RuntimeLimits::default()).unwrap(),
        "10\n7\n10\n"
    );
}

#[test]
fn empty_list_can_be_returned_without_losing_nominal_type() {
    let text = format!(
        "{MODEL}fn vazio() -> list Produto:\n    list Produto produtos = []\n    return produtos\nfn contar(list Produto produtos) -> int:\n    n = 0\n    for produto in produtos:\n        n = n + 1\n    n\nshow contar(vazio())"
    );
    assert_eq!(output(&text, RuntimeLimits::default()).unwrap(), "0\n");
}

#[test]
fn model_return_binding_enables_fields_without_constructing_again() {
    let text = format!(
        "{MODEL}fn consultar(Produto p) -> Produto:\n    return p\nfn criar(int id) -> Produto:\n    Produto p:\n        id: id\n    return p\n{VALUES}Produto outro = consultar(p1)\nshow outro.id\nfor n in [1, 2]:\n    Produto novo = criar(n)\n    show novo.id"
    );
    assert_eq!(
        output(&text, RuntimeLimits::default()).unwrap(),
        "3\n1\n2\n"
    );
    let ast = parse_program(&source(&format!("{MODEL}fn consultar(Produto p) -> Produto:\n    return p\nProduto p:\n    id: 1\nProduto outro = consultar(p)"))).unwrap();
    assert!(matches!(
        &ast.statements[3].kind,
        StmtKind::ModelValueBinding(_)
    ));
}

#[test]
fn copies_across_calls_charge_outer_list_and_fields() {
    let text = format!(
        "{MODEL}fn listar(list Produto produtos) -> list Produto:\n    return produtos\nfn total(list Produto produtos) -> int:\n    n = 0\n    for p in produtos:\n        n = n + p.id\n    n\n{VALUES}show total(listar(produtos))"
    );
    let limits = RuntimeLimits {
        max_total_list_items: 6,
        ..RuntimeLimits::default()
    };
    assert_eq!(output(&text, limits).unwrap(), "10\n");
    let limits = RuntimeLimits {
        max_total_list_items: 5,
        ..RuntimeLimits::default()
    };
    assert_eq!(
        output(&text, limits).unwrap_err().code,
        DiagnosticCode::RuntimeLimit
    );
}

#[test]
fn same_shape_models_and_model_lists_are_not_interchangeable() {
    let prefix = format!(
        "{MODEL}model Pedido:\n    int id\n{VALUES}Pedido pedido:\n    id: 1\nlist Pedido pedidos = [pedido]\n"
    );
    for tail in [
        "fn f(list Produto p) -> int:\n    1\nshow f(pedidos)",
        "fn f(list Produto p) -> list Pedido:\n    return p",
        "fn f(Produto p) -> Produto:\n    return p\nPedido outro = f(p1)",
        "fn f(int n) -> int:\n    n\nProduto outro = f(1)",
    ] {
        assert_eq!(
            checked(&format!("{prefix}{tail}")).unwrap_err().code,
            DiagnosticCode::TypeMismatch
        );
    }
}

#[test]
fn immutable_bindings_and_unapproved_forms_remain_rejected() {
    let prefix = format!(
        "{MODEL}fn consultar(Produto p) -> Produto:\n    return p\nfn listar(list Produto p) -> list Produto:\n    return p\n{VALUES}"
    );
    for tail in [
        "Produto outro = p1",
        "Produto outro = Produto(id: 1)",
        "Produto p1 = consultar(p2)",
        "Produto outro = consultar(p1)\noutro.id = 2",
        "Produto outro = consultar(p1)\noutro = p2",
        "fn f(list Produto p) -> list Produto:\n    p[0] = p[1]\n    return p",
        "fn f(p):\n    return p\nf(produtos)",
        "fn f(list Produto p) -> list Produto:\n    p",
        "fn f(list Produto p) -> list Produto:\n    return p[0]",
        "fn f(list Produto p) -> list Produto:\n    return p + p",
        "copia = listar(produtos)",
        "show listar(produtos)",
        "for p in listar(produtos):\n    show p.id",
    ] {
        assert!(
            checked(&format!("{prefix}{tail}")).is_err(),
            "accepted {tail}"
        );
    }
}

#[test]
fn approved_list_return_binding_is_immutable_and_iterable() {
    let text = format!(
        "{MODEL}fn listar(list Produto p) -> list Produto:\n    return p\n{VALUES}list Produto catalogo = listar(produtos)\nfor produto in catalogo:\n    show produto.id"
    );
    assert_eq!(output(&text, RuntimeLimits::default()).unwrap(), "3\n7\n");
}

#[test]
fn list_return_binding_requires_exact_nominal_type_and_a_call() {
    let prefix = format!(
        "{MODEL}model Pedido:\n    int id\nfn listar(list Produto p) -> list Produto:\n    return p\n{VALUES}"
    );
    for tail in [
        "list Pedido catalogo = listar(produtos)",
        "list Produto catalogo = produtos",
        "list Produto catalogo = listar(produtos)\ncatalogo[0] = p2",
        "list Produto catalogo = listar(produtos)\ncatalogo = produtos",
        "Produto catalogo = listar(produtos)",
    ] {
        assert!(
            checked(&format!("{prefix}{tail}")).is_err(),
            "accepted {tail}"
        );
    }
}
