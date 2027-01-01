//! F6d.6b: copy and whole-value reassignment without aliasing.

use absoluta_core::{
    CheckedProgram, Diagnostic, DiagnosticCode, FileId, RuntimeHost, RuntimeLimits, SourceFile,
    check_program, lower_program, parse_program, resolve_program, run_program,
};

const PREFIX: &str = "model Produto:\n    int id\n    text nome\n    int quantidade\n    list int codigos\nmodel Pedido:\n    int id\n    text nome\n    int quantidade\n    list int codigos\nProduto caderno:\n    id: 1\n    nome: \"Caderno\"\n    quantidade: 4\n    codigos: [10, 20]\nProduto caneta:\n    id: 2\n    nome: \"Caneta\"\n    quantidade: 7\n    codigos: [30]\nPedido pedido:\n    id: 3\n    nome: \"Compra\"\n    quantidade: 1\n    codigos: [40]\nlist Produto produtos = [caderno]\n";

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
        "value_copy_reassignment.abs".into(),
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
fn typed_copy_and_reassignment_are_independent() {
    let source = format!(
        "{PREFIX}Produto copia = caderno\nlist Produto outra_lista = produtos\noutra_lista.add(caneta)\noutra_lista[0] = caneta\noutra_lista.remove(1)\nshow len(produtos)\nfor produto in produtos:\n    show produto.nome\nshow len(outra_lista)\nfor produto in outra_lista:\n    show produto.nome\nprodutos = outra_lista\ncaderno = caneta\nshow caderno.nome\nshow copia.nome\nshow copia.codigos[0]"
    );
    assert_eq!(
        output(&source).unwrap(),
        "1\nCaderno\n1\nCaneta\nCaneta\nCaderno\n10\n"
    );
    let crlf = source.replace('\n', "\r\n");
    assert_eq!(output(&crlf).unwrap(), output(&source).unwrap());
}

#[test]
fn scalar_list_copy_and_parameter_reassignment_do_not_alias() {
    let source = format!(
        "{PREFIX}numeros = [1, 2]\noutros = numeros\noutros.add(3)\noutros[0] = 9\noutros.remove(1)\nshow numeros\nshow outros\nfn trocar(Produto produto, list Produto lista, Produto substituto) -> int:\n    produto = substituto\n    lista.add(substituto)\n    produto.id + len(lista)\nshow trocar(caderno, produtos, caneta)\nshow caderno.nome\nshow len(produtos)"
    );
    assert_eq!(output(&source).unwrap(), "[1, 2]\n[9, 3]\n4\nCaderno\n1\n");
}

#[test]
fn exact_type_immutable_fields_and_equality_boundaries_hold() {
    for tail in [
        "Produto copia = pedido",
        "list Produto copia = [pedido]",
        "caderno = pedido",
        "produtos = [pedido]",
        "copia = caderno",
        "copia_lista = produtos",
        "caderno.quantidade = 9",
        "caderno.codigos[0] = 9",
        "show caderno == caneta",
        "list Produto copia = produtos\nshow copia == produtos",
        "Produto caderno = caneta",
        "list Produto produtos = produtos",
    ] {
        assert!(
            checked(&format!("{PREFIX}{tail}")).is_err(),
            "accepted {tail}"
        );
    }
}

#[test]
fn copy_cost_enters_text_and_list_ledger() {
    let source = format!("{PREFIX}Produto copia = caderno\nshow copia.nome");
    let text_limit = RuntimeLimits {
        max_total_text_bytes: 10,
        ..RuntimeLimits::default()
    };
    assert_eq!(
        output_with_limits(&source, text_limit).unwrap_err().code,
        DiagnosticCode::RuntimeLimit
    );

    let list_source = format!("{PREFIX}list Produto copia = produtos\nshow len(copia)");
    let list_limit = RuntimeLimits {
        max_total_list_items: 3,
        ..RuntimeLimits::default()
    };
    assert_eq!(
        output_with_limits(&list_source, list_limit)
            .unwrap_err()
            .code,
        DiagnosticCode::RuntimeLimit
    );
}
