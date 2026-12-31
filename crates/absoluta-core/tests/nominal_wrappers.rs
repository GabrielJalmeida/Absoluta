//! Approved optional/result nominal forms.

use absoluta_core::backend_control::{CancellationToken, InvocationControl};
use absoluta_core::backend_domain::{AtomKind, AtomValue, DomainKind, DomainReturn, DomainValue};
use absoluta_core::backend_project::ModuleProject;
use absoluta_core::{
    CheckedProgram, Diagnostic, DiagnosticCode, FileId, RuntimeHost, RuntimeLimits, SourceFile,
    check_program, lower_program, parse_program, resolve_program, run_program,
};
use std::time::{Duration, Instant};

const PREFIX: &str = "model Produto:\n    int id\nmodel Pedido:\n    int id\nProduto produto:\n    id: 42\nlist Produto produtos = [produto]\n";

fn checked(text: &str) -> Result<CheckedProgram, Diagnostic> {
    let source = SourceFile::from_bytes(
        FileId::new(1),
        "wrappers.abs".into(),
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

#[test]
fn optional_value_and_absence_remain_distinct() {
    let source = format!(
        "{PREFIX}optional Produto consulta = produto\noptional Produto ausente = none\nshow has(consulta)\nshow has(ausente)\nProduto recebido = value(consulta)\nshow recebido.id"
    );
    assert_eq!(output(&source).unwrap(), "true\nfalse\n42\n");
}

#[test]
fn result_list_keeps_variant_and_typed_empty_list() {
    let source =
        format!("{PREFIX}list Produto vazio = []\nresult list Produto sucesso = ok(vazio)");
    assert!(checked(&source).is_err()); // Error type must be explicitly text.
    let source = format!(
        "{PREFIX}list Produto vazio = []\nresult list Produto text sucesso = ok(vazio)\nresult list Produto text erro = fail(\"Sem estoque\")\nshow is_ok(sucesso)\nshow is_ok(erro)\nshow error(erro)\nlist Produto itens = value(sucesso)\nfor p in itens:\n    show p.id"
    );
    assert_eq!(output(&source).unwrap(), "true\nfalse\nSem estoque\n");
}

#[test]
fn approved_wrappers_cross_function_frames_and_return_bindings() {
    let source = format!(
        "{PREFIX}fn consultar(Produto p) -> result Produto text:\n    result Produto text resposta = ok(p)\n    return resposta\nfn repassar(result Produto text r) -> result Produto text:\n    return r\nfn buscar(list Produto p) -> optional list Produto:\n    optional list Produto consulta = p\n    return consulta\nresult Produto text resposta = consultar(produto)\nresult Produto text outra = repassar(resposta)\nProduto recebido = value(outra)\nshow recebido.id\noptional list Produto consulta = buscar(produtos)\nshow has(consulta)\nlist Produto catalogo = value(consulta)\nfor p in catalogo:\n    show p.id"
    );
    assert_eq!(output(&source).unwrap(), "42\ntrue\n42\n");
}

#[test]
fn inactive_access_is_a_controlled_runtime_error() {
    for tail in [
        "optional Produto o = none\nProduto p = value(o)",
        "result Produto text r = fail(\"erro\")\nProduto p = value(r)",
        "result Produto text r = ok(produto)\nshow error(r)",
    ] {
        assert_eq!(
            output(&format!("{PREFIX}{tail}")).unwrap_err().code,
            DiagnosticCode::InvalidInput,
            "{tail}"
        );
    }
}

#[test]
fn exact_identity_immutability_and_nonrecursive_forms_are_enforced() {
    for tail in [
        "optional Pedido x = produto",
        "optional list Pedido x = produtos",
        "result Produto text x = ok(produtos)",
        "result Produto text x = fail(2)",
        "optional Produto o = produto\no = none",
        "optional Produto o = produto\nx = o",
        "optional optional Produto x = none",
        "result Produto int x = fail(2)",
        "result Produto text x = err(\"erro\")",
        "optional Produto o = produto\nshow is_ok(o)",
        "fn f(optional Produto o) -> optional Pedido:\n    return o",
        "fn f(result Produto text r) -> result Produto text:\n    r",
    ] {
        assert!(
            checked(&format!("{PREFIX}{tail}")).is_err(),
            "accepted {tail}"
        );
    }
}

#[test]
fn local_domain_dispatch_preserves_optional_and_result_wrappers() {
    let code = "model Produto:\n    int id\npub fn consultar(optional Produto p) -> optional Produto:\n    return p\npub fn listar(result list Produto text p) -> result list Produto text:\n    return p";
    let project = ModuleProject::load_with("estoque", &["consultar", "listar"], |_, _| {
        Some(code.as_bytes().to_vec())
    })
    .unwrap();
    let control = InvocationControl::new(
        CancellationToken::new(),
        Instant::now() + Duration::from_secs(60),
    );
    let contract = project
        .export_domain_contract("estoque", "estoque", "consultar")
        .unwrap();
    let DomainKind::Optional(element) = contract.parameters()[0] else {
        panic!("expected optional");
    };
    let report = project
        .invoke_domain_export(
            "estoque",
            "estoque",
            "consultar",
            vec![DomainValue::Optional {
                element,
                value: None,
            }],
            RuntimeLimits::default(),
            &control,
        )
        .unwrap();
    assert!(matches!(
        report.outcome.unwrap(),
        DomainReturn::Value(DomainValue::Optional { value: None, .. })
    ));
    let contract = project
        .export_domain_contract("estoque", "estoque", "listar")
        .unwrap();
    let DomainKind::Result {
        success: AtomKind::ModelList(element),
        failure,
    } = contract.parameters()[0]
    else {
        panic!("expected result");
    };
    let report = project
        .invoke_domain_export(
            "estoque",
            "estoque",
            "listar",
            vec![DomainValue::Result {
                success: AtomKind::ModelList(element),
                failure,
                outcome: Ok(AtomValue::ModelList {
                    element,
                    items: vec![],
                }),
            }],
            RuntimeLimits::default(),
            &control,
        )
        .unwrap();
    assert!(
        matches!(report.outcome.unwrap(), DomainReturn::Value(DomainValue::Result { outcome: Ok(AtomValue::ModelList { items, .. }), .. }) if items.is_empty())
    );
}
