//! F6d.6c1: finite composite model fields and chained read-only access.

use absoluta_core::backend_project::{ModuleProject, ModuleSource};
use absoluta_core::{
    CheckedProgram, Diagnostic, DiagnosticCode, FileId, RuntimeHost, RuntimeLimits, SourceFile,
    check_program, lower_program, parse_program, resolve_program, run_program,
};

const PREFIX: &str = "model Cliente:\n    int id\n    text nome\nmodel Produto:\n    int id\n    text nome\n    int quantidade\nmodel Pedido:\n    int id\n    Cliente cliente\n    list Produto itens\n    optional text observacao\n    optional Produto produto_principal\n    optional list Produto brindes\nCliente ana:\n    id: 1\n    nome: \"Ana\"\nProduto caderno:\n    id: 10\n    nome: \"Caderno\"\n    quantidade: 4\nProduto caneta:\n    id: 11\n    nome: \"Caneta\"\n    quantidade: 7\nlist Produto produtos = [caderno]\nPedido pedido:\n    id: 100\n    cliente: ana\n    itens: [caderno, caneta]\n    observacao: \"Entregar cedo\"\n    produto_principal: caderno\n    brindes: none\nPedido vazio:\n    id: 101\n    cliente: ana\n    itens: produtos\n    observacao: none\n    produto_principal: none\n    brindes: [caneta]\n";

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
        "composite_fields.abs".into(),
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
fn composite_fields_read_chain_index_len_for_and_optional() {
    let source = format!(
        "{PREFIX}show pedido.cliente.nome\nshow pedido.itens[1].nome\nshow len(pedido.itens)\nfor item in pedido.itens:\n    show item.id\nshow has(pedido.observacao)\nshow value(pedido.observacao)\nshow has(vazio.observacao)\nshow has(pedido.produto_principal)\nshow value(pedido.produto_principal).nome\nshow has(pedido.brindes)\nshow has(vazio.brindes)\nshow len(value(vazio.brindes))\nshow value(vazio.brindes)[0].nome"
    );
    assert_eq!(
        output(&source).unwrap(),
        "Ana\nCaneta\n2\n10\n11\ntrue\nEntregar cedo\nfalse\ntrue\nCaderno\nfalse\ntrue\n1\nCaneta\n"
    );
    let crlf = source.replace('\n', "\r\n");
    assert_eq!(output(&crlf).unwrap(), output(&source).unwrap());
}

#[test]
fn composite_copy_and_reassignment_do_not_alias() {
    let source = format!(
        "{PREFIX}Pedido copia = pedido\nlist Produto itens = pedido.itens\nitens.add(caneta)\nshow len(pedido.itens)\nshow len(itens)\ncopia = vazio\nshow copia.id\nshow pedido.id\nprodutos.add(caneta)\nshow len(vazio.itens)\nshow len(produtos)"
    );
    assert_eq!(output(&source).unwrap(), "2\n3\n101\n100\n1\n2\n");
}

#[test]
fn composite_construction_in_return_and_add_uses_only_approved_forms() {
    let source = format!(
        "{PREFIX}fn novo(Cliente cliente) -> Pedido:\n    return Pedido:\n        id: 102\n        cliente: cliente\n        itens: []\n        observacao: none\n        produto_principal: none\n        brindes: none\nPedido criado = novo(ana)\nshow criado.cliente.nome\nlist Pedido pedidos = [pedido]\npedidos.add Pedido:\n    id: 103\n    cliente: ana\n    itens: [caneta]\n    observacao: \"x\"\n    produto_principal: caneta\n    brindes: [caderno]\nshow pedidos[1].itens[0].nome\nshow value(pedidos[1].produto_principal).id"
    );
    assert_eq!(output(&source).unwrap(), "Ana\nCaneta\n11\n");
}

#[test]
fn forbidden_composition_and_wrong_identity_are_rejected() {
    for source in [
        "model A:\n    optional optional text valor",
        "model A:\n    list list Produto valores",
        "model A:\n    result Produto text valor",
        "model A:\n    A filho",
        "model A:\n    B filho\nmodel B:\n    A pai",
        "model A:\n    list A filhos",
        "model A:\n    optional A filho",
        "model A:\n    Inexistente filho",
        "model A:\n    optional list int valores",
    ] {
        assert!(
            checked(&format!("{PREFIX}{source}")).is_err(),
            "accepted {source}"
        );
    }
    for tail in [
        "Pedido errado:\n    id: 1\n    cliente: caderno\n    itens: []\n    observacao: none\n    produto_principal: none\n    brindes: none",
        "Pedido errado:\n    id: 1\n    cliente: ana\n    itens: [ana]\n    observacao: none\n    produto_principal: none\n    brindes: none",
        "Pedido errado:\n    id: 1\n    cliente: ana\n    itens: []\n    observacao: 1\n    produto_principal: none\n    brindes: none",
        "Pedido errado:\n    id: 1\n    cliente: ana\n    itens: []\n    observacao: none\n    produto_principal: ana\n    brindes: none",
        "show pedido.cliente.inexistente",
        "show pedido.id.nome",
        "pedido.cliente.nome = \"Outra\"",
        "pedido.itens.add(caneta)",
        "show pedido == vazio",
        "show none",
    ] {
        assert!(
            checked(&format!("{PREFIX}{tail}")).is_err(),
            "accepted {tail}"
        );
    }
}

#[test]
fn composite_copy_enters_ledger() {
    let source = format!("{PREFIX}Pedido copia = pedido\nshow copia.cliente.nome");
    let limits = RuntimeLimits {
        max_total_text_bytes: 20,
        ..RuntimeLimits::default()
    };
    assert_eq!(
        output_with_limits(&source, limits).unwrap_err().code,
        DiagnosticCode::RuntimeLimit
    );
}

#[test]
fn composite_identity_is_nominal_between_modules() {
    let pedidos = SourceFile::from_bytes(
        FileId::new(2),
        "pedidos.abs".into(),
        b"model Cliente:\n    text nome\nmodel Pedido:\n    Cliente cliente\npub fn nome_cliente(Pedido pedido) -> text:\n    pedido.cliente.nome\n"
            .to_vec(),
    )
    .unwrap();
    let app_ok =
        SourceFile::from_bytes(FileId::new(3), "app.abs".into(), b"use pedidos\n".to_vec())
            .unwrap();
    assert!(
        ModuleProject::load(&[
            ModuleSource {
                name: "app",
                source: &app_ok,
                exports: &[]
            },
            ModuleSource {
                name: "pedidos",
                source: &pedidos,
                exports: &["nome_cliente"]
            },
        ])
        .is_ok()
    );
    // Same names in another module are a different nominal identity.
    let app_bad = SourceFile::from_bytes(
        FileId::new(4),
        "app.abs".into(),
        b"use pedidos\nmodel Cliente:\n    text nome\nmodel Pedido:\n    Cliente cliente\npub fn chamar(Pedido pedido) -> text:\n    pedidos.nome_cliente(pedido)\n"
            .to_vec(),
    )
    .unwrap();
    assert!(
        ModuleProject::load(&[
            ModuleSource {
                name: "app",
                source: &app_bad,
                exports: &["chamar"]
            },
            ModuleSource {
                name: "pedidos",
                source: &pedidos,
                exports: &["nome_cliente"]
            },
        ])
        .is_err()
    );
}
