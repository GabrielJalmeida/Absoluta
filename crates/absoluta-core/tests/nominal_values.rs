//! First-class models and homogeneous nominal lists with synthetic data.
use absoluta_core::{
    CheckedProgram, Diagnostic, DiagnosticCode, FileId, RuntimeHost, RuntimeLimits, SourceFile,
    check_program, lower_program, parse_program, resolve_program, run_program,
};

const PRODUCT: &str = "model Produto:\n    int id\n    text nome\n    list int codigos\n";
const INSTANCE: &str = "Produto produto:\n    nome: \"Notebook\"\n    codigos: [1, 2]\n    id: 7\n";

#[derive(Default)]
struct Host(String);
impl RuntimeHost for Host {
    fn emit_output(&mut self, text: &str) -> Result<(), String> {
        self.0.push_str(text);
        Ok(())
    }
}
fn checked(text: &str) -> Result<CheckedProgram, Diagnostic> {
    let source = SourceFile::from_bytes(
        FileId::new(1),
        "nominal.abs".into(),
        text.as_bytes().to_vec(),
    )
    .unwrap();
    check_program(resolve_program(lower_program(parse_program(&source)?))?)
}
fn output(text: &str, limits: RuntimeLimits) -> Result<String, Diagnostic> {
    let mut host = Host::default();
    run_program(&checked(text)?, &mut host, limits)?;
    Ok(host.0)
}

#[test]
fn model_parameters_returns_and_field_access_work_with_named_construction() {
    let text = format!(
        "{PRODUCT}fn criar(int id) -> Produto:\n    Produto item:\n        id: id\n        nome: \"Notebook\"\n        codigos: []\n    item\nfn eco(Produto item) -> Produto:\n    item\nfn nome(Produto item) -> text:\n    item.nome\np = eco(criar(10))\nshow p.id\nshow nome(p)\nshow len(p.codigos)"
    );
    assert_eq!(
        output(&text, RuntimeLimits::default()).unwrap(),
        "10\nNotebook\n0\n"
    );
}

#[test]
fn model_lists_retain_identity_when_empty_and_iterate() {
    let text = format!(
        "{PRODUCT}{INSTANCE}fn eco(list Produto itens) -> list Produto:\n    itens\nfn criar() -> list Produto:\n    []\nlist Produto produtos = [produto]\nlist Produto vazia = []\npor_funcao = eco(produtos)\nshow len(vazia)\nshow len(criar())\nshow len(eco([]))\nfor item in por_funcao:\n    show item.nome\np = por_funcao[0]\nshow p.id"
    );
    assert_eq!(
        output(&text, RuntimeLimits::default()).unwrap(),
        "0\n0\n0\nNotebook\n7\n"
    );
}

#[test]
fn list_update_copies_independently_and_does_not_mutate_models() {
    let text = format!(
        "{PRODUCT}{INSTANCE}Produto outro:\n    id: 9\n    nome: \"Monitor\"\n    codigos: []\nlist Produto produtos = [produto]\ncopia = produtos\nprodutos[0] = outro\np = copia[0]\nq = produtos[0]\nshow p.id\nshow q.id\nshow produto.id"
    );
    assert_eq!(
        output(&text, RuntimeLimits::default()).unwrap(),
        "7\n9\n7\n"
    );
}

#[test]
fn same_shape_is_not_same_nominal_type() {
    let other = "model Cliente:\n    int id\n    text nome\n    list int codigos\nCliente cliente:\n    id: 1\n    nome: \"Ana\"\n    codigos: []\n";
    for suffix in [
        "list Produto itens = [cliente]",
        "list Produto itens = [produto, cliente]",
        "list Produto itens = [produto]\nitens[0] = cliente",
        "fn eco(Produto p) -> Produto:\n    p\nx = eco(cliente)",
        "fn eco(Cliente p) -> Produto:\n    p\nx = eco(cliente)",
        "fn eco(list Produto itens) -> list Produto:\n    itens\nlist Cliente xs = []\nx = eco(xs)",
    ] {
        assert!(
            checked(&format!("{PRODUCT}{INSTANCE}{other}{suffix}")).is_err(),
            "accepted {suffix}"
        );
    }
}

#[test]
fn unsupported_operations_and_unknown_types_fail_closed() {
    for suffix in [
        "fn eco(Desconhecido p) -> int:\n    1",
        "fn f() -> Desconhecido:\n    1",
        "list Desconhecido itens = []",
        "fn f(p):\n    return p\nx = f(produto)",
        "show produto",
        "show produto == produto",
        "show produto.inexistente",
        "list Produto xs = [7]",
        "list Produto xs = [[]]",
    ] {
        assert!(
            checked(&format!("{PRODUCT}{INSTANCE}{suffix}")).is_err(),
            "accepted {suffix}"
        );
    }
}

#[test]
fn copy_costs_include_nested_text_and_list_materialization() {
    let text = format!("{PRODUCT}{INSTANCE}list Produto produtos = [produto]\ncopia = produtos");
    let limits = RuntimeLimits {
        max_total_list_items: 5,
        ..RuntimeLimits::default()
    };
    assert_eq!(
        output(&text, limits).unwrap_err().code,
        DiagnosticCode::RuntimeLimit
    );
    let limits = RuntimeLimits {
        max_total_text_bytes: 12,
        ..RuntimeLimits::default()
    };
    assert_eq!(
        output(&text, limits).unwrap_err().code,
        DiagnosticCode::RuntimeLimit
    );
}
