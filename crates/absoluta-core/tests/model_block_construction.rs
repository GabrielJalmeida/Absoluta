//! F6d.6a: indented model construction only in `return Produto:` and
//! `produtos.add Produto:`.

use absoluta_core::{
    CapabilitySet, CheckedProgram, Diagnostic, DiagnosticCode, Effect, FileId, RuntimeHost,
    RuntimeLimits, SourceFile, analyze_effects, check_program, lower_program, parse_program,
    resolve_program, run_program, run_program_with_capabilities,
};

const MODELS: &str = "model Produto:\n    int id\n    text nome\n    int quantidade\nmodel Pedido:\n    int id\n    text nome\n    int quantidade\n";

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
        "model_block_construction.abs".into(),
        text.as_bytes().to_vec(),
    )
    .unwrap();
    check_program(resolve_program(lower_program(parse_program(&source)?))?)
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
fn return_and_add_block_construction_execute_end_to_end() {
    let source = format!(
        "{MODELS}fn novo_produto() -> Produto:\n    return Produto:\n        id: 1\n        nome: \"Caderno\"\n        quantidade: 4\nProduto caderno = novo_produto()\nlist Produto produtos = [caderno]\nprodutos.add Produto:\n    quantidade: 2\n    nome: \"Caneta\"\n    id: 2\nshow len(produtos)\nfor produto in produtos:\n    show produto.nome\n    show produto.quantidade"
    );
    assert_eq!(output(&source).unwrap(), "2\nCaderno\n4\nCaneta\n2\n");
}

#[test]
fn block_construction_works_in_if_and_for_with_crlf() {
    let source = format!(
        "{MODELS}fn escolher(bool usar) -> Produto:\n    if usar:\n        return Produto:\n            id: 1\n            nome: \"A\"\n            quantidade: 1\n    return Produto:\n        id: 2\n        nome: \"B\"\n        quantidade: 2\nProduto escolhido = escolher(false)\nshow escolhido.nome\nlist Produto produtos = []\nfor id in [3, 4]:\n    produtos.add Produto:\n        id: id\n        nome: \"Item\"\n        quantidade: id\nshow len(produtos)\nfor produto in produtos:\n    show produto.id"
    );
    assert_eq!(output(&source).unwrap(), "B\n2\n3\n4\n");
    let crlf = source.replace('\n', "\r\n");
    assert_eq!(output(&crlf).unwrap(), "B\n2\n3\n4\n");
}

#[test]
fn field_shape_type_and_identity_are_checked() {
    for source in [
        // Missing, extra, duplicate and wrong field type in return.
        "fn f() -> Produto:\n    return Produto:\n        id: 1\n        nome: \"A\"",
        "fn f() -> Produto:\n    return Produto:\n        id: 1\n        nome: \"A\"\n        quantidade: 1\n        extra: 2",
        "fn f() -> Produto:\n    return Produto:\n        id: 1\n        id: 2\n        nome: \"A\"\n        quantidade: 1",
        "fn f() -> Produto:\n    return Produto:\n        id: \"1\"\n        nome: \"A\"\n        quantidade: 1",
        // Exact nominal identity in return and add.
        "fn f() -> Produto:\n    return Pedido:\n        id: 1\n        nome: \"A\"\n        quantidade: 1",
        "list Produto produtos = []\nprodutos.add Pedido:\n    id: 1\n    nome: \"A\"\n    quantidade: 1",
        "list Produto produtos = []\nprodutos.add Produto:\n    id: 1\n    nome: \"A\"",
        "list Produto produtos = []\nprodutos.add Produto:\n    id: 1\n    nome: \"A\"\n    quantidade: \"1\"",
        "fn f() -> Produto:\n    return Inexistente:\n        id: 1",
    ] {
        assert!(
            checked(&format!("{MODELS}{source}")).is_err(),
            "accepted invalid source: {source}"
        );
    }
}

#[test]
fn parenthesized_and_unapproved_contexts_remain_rejected() {
    for source in [
        "fn f() -> Produto:\n    return Produto(id: 1, nome: \"A\", quantidade: 1)",
        "list Produto produtos = []\nprodutos.add(Produto(id: 1, nome: \"A\", quantidade: 1))",
        "Produto produto = Produto:\n    id: 1\n    nome: \"A\"\n    quantidade: 1",
        "fn usar(Produto produto) -> int:\n    return produto.id\nshow usar Produto:\n    id: 1\n    nome: \"A\"\n    quantidade: 1",
        "list Produto produtos = [Produto:\n    id: 1\n    nome: \"A\"\n    quantidade: 1\n]",
        "result Produto text resposta = ok(Produto:\n    id: 1\n    nome: \"A\"\n    quantidade: 1\n)",
        "optional Produto resposta = Produto:\n    id: 1\n    nome: \"A\"\n    quantidade: 1",
        "list Produto produtos = []\nprodutos.remove Produto:\n    id: 1\n    nome: \"A\"\n    quantidade: 1",
        "list Produto produtos = []\nprodutos.add in produto:\n    id: 1\n    nome: \"A\"\n    quantidade: 1",
    ] {
        assert!(
            checked(&format!("{MODELS}{source}")).is_err(),
            "accepted unapproved source: {source}"
        );
    }
}

#[test]
fn indentation_and_statement_boundaries_are_strict() {
    for source in [
        "fn f() -> Produto:\n    return Produto:\n    id: 1\n    nome: \"A\"\n    quantidade: 1",
        "fn f() -> Produto:\n    return Produto: id: 1",
        "list Produto produtos = []\nprodutos.add Produto:\nid: 1\nnome: \"A\"\nquantidade: 1",
        "list Produto produtos = []\nprodutos.add Produto: id: 1",
        "fn f() -> Produto:\n    return Produto:\n        id: 1\n        nome: \"A\"\n        quantidade: 1 show 1",
    ] {
        assert!(
            checked(&format!("{MODELS}{source}")).is_err(),
            "accepted invalid indentation: {source}"
        );
    }
}

#[test]
fn initializers_keep_order_effects_limits_and_add_capacity_order() {
    let source = format!(
        "{MODELS}fn mark(int n) -> int:\n    show n\n    n\nfn f() -> Produto:\n    return Produto:\n        quantidade: mark(3)\n        id: mark(1)\n        nome: \"A\"\nProduto produto = f()\nshow produto.id + produto.quantidade"
    );
    assert_eq!(output(&source).unwrap(), "3\n1\n4\n");

    let program = checked(&source).unwrap();
    let requirements = analyze_effects(&program).unwrap();
    assert!(
        requirements
            .iter()
            .any(|requirement| requirement.effect == Effect::ConsoleWrite)
    );
    let mut host = Host::default();
    assert_eq!(
        run_program_with_capabilities(
            &program,
            &mut host,
            RuntimeLimits::default(),
            CapabilitySet::none(),
        )
        .unwrap_err()
        .code,
        DiagnosticCode::CapabilityDenied
    );
    assert!(host.0.is_empty());

    let text_limit = RuntimeLimits {
        max_total_text_bytes: 3,
        ..RuntimeLimits::default()
    };
    let limited = format!(
        "{MODELS}fn f() -> Produto:\n    return Produto:\n        id: 1\n        nome: \"abcd\"\n        quantidade: 1\nProduto produto = f()"
    );
    assert_eq!(
        output_with_limits(&limited, text_limit).unwrap_err().code,
        DiagnosticCode::RuntimeLimit
    );

    // Existing add semantics check capacity before evaluating the item.
    let capacity = format!(
        "{MODELS}fn mark(int n) -> int:\n    show n\n    n\nProduto produto:\n    id: 1\n    nome: \"A\"\n    quantidade: 1\nlist Produto produtos = [produto]\nprodutos.add Produto:\n    id: mark(2)\n    nome: \"B\"\n    quantidade: 2"
    );
    let one_item = RuntimeLimits {
        max_list_items: 1,
        ..RuntimeLimits::default()
    };
    let program = checked(&capacity).unwrap();
    let mut host = Host::default();
    assert_eq!(
        run_program(&program, &mut host, one_item).unwrap_err().code,
        DiagnosticCode::RuntimeLimit
    );
    assert!(host.0.is_empty());
}
