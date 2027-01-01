//! F6d.6c3 — nominal error model in `result`, without automatic propagation.

use std::time::{Duration, Instant};

use absoluta_core::backend_codec::CodecLimits;
use absoluta_core::backend_codec::domain::{decode_arguments, encode_return};
use absoluta_core::backend_control::{CancellationToken, InvocationControl};
use absoluta_core::backend_domain::{AtomKind, DomainKind, DomainReturn};
use absoluta_core::backend_project::ModuleProject;
use absoluta_core::{
    CheckedProgram, Diagnostic, FileId, RuntimeHost, RuntimeLimits, SourceFile, check_program,
    lower_program, parse_program, resolve_program, run_program,
};

const PREFIX: &str = "model Produto:\n    int id\n    text nome\nmodel ErroProduto:\n    text codigo\n    text mensagem\nmodel OutroErro:\n    text codigo\n    text mensagem\nProduto caderno:\n    id: 1\n    nome: \"Caderno\"\nErroProduto erro:\n    codigo: \"sem_estoque\"\n    mensagem: \"Sem estoque\"\nOutroErro outro:\n    codigo: \"outro\"\n    mensagem: \"Outro\"\nlist Produto produtos = [caderno]\n";

fn checked(text: &str) -> Result<CheckedProgram, Diagnostic> {
    let source = SourceFile::from_bytes(
        FileId::new(1),
        "nominal_error_result.abs".into(),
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
    let mut host = Host::default();
    run_program(&checked(text)?, &mut host, RuntimeLimits::default())?;
    Ok(host.0)
}

fn control() -> InvocationControl {
    InvocationControl::new(
        CancellationToken::new(),
        Instant::now() + Duration::from_secs(60),
    )
}

#[test]
fn nominal_error_flows_through_binding_function_and_chained_read() {
    let source = format!(
        "{PREFIX}fn buscar(int id) -> result list Produto ErroProduto:\n    if id <= 0:\n        ErroProduto invalido:\n            codigo: \"id_invalido\"\n            mensagem: \"id deve ser positivo\"\n        result list Produto ErroProduto resposta = fail(invalido)\n        return resposta\n    list Produto encontrados = []\n    encontrados.add Produto:\n        id: id\n        nome: \"Caderno\"\n    result list Produto ErroProduto resposta = ok(encontrados)\n    return resposta\nfn repassar(result list Produto ErroProduto r) -> result list Produto ErroProduto:\n    return r\nresult list Produto ErroProduto falha = buscar(0)\nshow is_ok(falha)\nshow error(falha).codigo\nshow error(falha).mensagem\nresult list Produto ErroProduto sucesso = repassar(buscar(7))\nshow is_ok(sucesso)\nlist Produto encontrados = value(sucesso)\nshow encontrados[0].id\nshow encontrados[0].nome"
    );
    assert_eq!(
        output(&source).unwrap(),
        "false\nid_invalido\nid deve ser positivo\ntrue\n7\nCaderno\n"
    );
    let crlf = source.replace('\n', "\r\n");
    assert_eq!(output(&crlf).unwrap(), output(&source).unwrap());
}

#[test]
fn nominal_error_identity_and_forms_are_exact() {
    for tail in [
        "result list Produto ErroProduto r = fail(\"Sem estoque\")",
        "result list Produto ErroProduto r = fail(outro)",
        "result list Produto ErroProduto r = ok(caderno)",
        "result Produto ErroProduto r = ok(produtos)",
        "result Produto Inexistente r = ok(caderno)",
        "result Produto int r = fail(2)",
        "result Produto optional r = ok(caderno)",
        "fn f(result Produto ErroProduto r) -> result Produto OutroErro:\n    return r",
        "fn f(result Produto ErroProduto r) -> result Produto text:\n    return r",
        "result Produto ErroProduto r = fail(erro)\nshow error(r).inexistente",
        "result Produto ErroProduto r = fail(erro)\nr = ok(caderno)",
    ] {
        assert!(
            checked(&format!("{PREFIX}{tail}")).is_err(),
            "accepted {tail}"
        );
    }
    // Legacy text failure remains valid beside the nominal form.
    assert!(
        output(&format!(
            "{PREFIX}result Produto text r = fail(\"Sem estoque\")\nshow error(r)"
        ))
        .is_ok()
    );
}

#[test]
fn nominal_error_crosses_domain_and_strict_json() {
    let code = "model Produto:\n    int id\n    text nome\nmodel ErroProduto:\n    text codigo\n    text mensagem\npub fn buscar(result list Produto ErroProduto r) -> result list Produto ErroProduto:\n    return r";
    let project = ModuleProject::load_with("estoque", &["buscar"], |_, _| {
        Some(code.as_bytes().to_vec())
    })
    .unwrap();
    let contract = project
        .export_domain_contract("estoque", "estoque", "buscar")
        .unwrap();
    let DomainKind::Result { success, failure } = contract.parameters()[0] else {
        panic!("expected result");
    };
    assert!(matches!(success, AtomKind::ModelList(_)));
    assert!(matches!(failure, AtomKind::Model(_)));

    for body in [
        br#"[{"ok":[{"id":1,"nome":"Caderno"}]}]"#.as_slice(),
        br#"[{"fail":{"codigo":"sem_estoque","mensagem":"Sem estoque"}}]"#,
    ] {
        let arguments = decode_arguments(
            &contract,
            body,
            CodecLimits::default(),
            RuntimeLimits::default(),
            &control(),
        )
        .unwrap();
        let report = project
            .invoke_domain_export(
                "estoque",
                "estoque",
                "buscar",
                arguments,
                RuntimeLimits::default(),
                &control(),
            )
            .unwrap();
        let returned: DomainReturn<'_> = report.outcome.unwrap();
        let encoded = encode_return(
            &contract,
            &returned,
            CodecLimits::default(),
            RuntimeLimits::default(),
            &control(),
        )
        .unwrap();
        assert_eq!(encoded, &body[1..body.len() - 1]);
    }

    for body in [
        br#"[{"fail":"Sem estoque"}]"#.as_slice(),
        br#"[{"fail":{"codigo":"sem_estoque"}}]"#,
        br#"[{"fail":{"codigo":"sem_estoque","mensagem":"x","extra":1}}]"#,
        br#"[{"fail":{"codigo":1,"mensagem":"x"}}]"#,
        br#"[{"ok":[],"fail":{"codigo":"x","mensagem":"y"}}]"#,
    ] {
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
