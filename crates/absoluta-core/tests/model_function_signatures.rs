//! Explicit nominal function signatures. No model assignment or host grants.

use std::time::{Duration, Instant};

use absoluta_core::backend_compound::{CompoundContract, DataError, DataReturn, DataValue};
use absoluta_core::backend_contract::ScalarValue;
use absoluta_core::backend_control::{CancellationToken, InvocationControl};
use absoluta_core::backend_domain::{
    AtomKind, DomainContract, DomainKind, DomainReturnKind, ModelKind,
};
use absoluta_core::backend_project::{ModuleProject, ProjectError};
use absoluta_core::{
    CheckedProgram, Diagnostic, DiagnosticCode, FileId, RuntimeHost, RuntimeLimits,
    SignatureAnnotation, SourceFile, StmtKind, Type, check_program, lower_program, parse_program,
    resolve_program, run_program,
};

const PRODUCT: &str = "model Produto:\n    int id\n    text nome\n";

fn source(text: &str) -> SourceFile {
    SourceFile::from_bytes(
        FileId::new(1),
        "model_fn.abs".into(),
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

fn control() -> InvocationControl {
    InvocationControl::new(
        CancellationToken::new(),
        Instant::now() + Duration::from_secs(60),
    )
}

#[test]
fn approved_source_syntax_resolves_nominal_parameter_and_return() {
    let input = format!("{PRODUCT}fn consultar(Produto produto) -> Produto:\n    return produto");
    let ast = parse_program(&source(&input)).unwrap();
    let StmtKind::Function(function) = &ast.statements[1].kind else {
        panic!("expected function");
    };
    assert!(matches!(&function.body[0].kind, StmtKind::Return(Some(_))));
    assert!(matches!(
        &function.parameters[0].annotation,
        Some(SignatureAnnotation::Model { name, .. }) if name == "Produto"
    ));
    let program = checked(&input).unwrap();
    let schema = program.models().find("Produto").unwrap();
    let function = &program.functions()[0];
    assert_eq!(function.parameter_types(), &[Type::Model(schema.id())]);
    assert_eq!(function.return_type(), Type::Model(schema.id()));
}

#[test]
fn models_pass_and_return_between_functions_and_fields_remain_readable() {
    let input = format!(
        "{PRODUCT}fn consultar(Produto produto) -> Produto:\n    return produto\nfn ler(Produto produto) -> text:\n    produto.nome\nProduto produto:\n    id: 7\n    nome: \"Notebook\"\nshow ler(consultar(produto))\nshow produto.nome"
    );
    assert_eq!(
        output(&input, RuntimeLimits::default()).unwrap(),
        "Notebook\nNotebook\n"
    );
}

#[test]
fn constructed_model_can_return_from_fresh_frames() {
    let input = format!(
        "{PRODUCT}fn criar(int n) -> Produto:\n    Produto p:\n        id: n\n        nome: \"Ficticio\"\n    return p\nfn ler(Produto p) -> int:\n    p.id\nfor n in [1, 2, 3]:\n    show ler(criar(n))"
    );
    assert_eq!(
        output(&input, RuntimeLimits::default()).unwrap(),
        "1\n2\n3\n"
    );
}

#[test]
fn exact_nominal_identity_beats_equal_field_shapes() {
    let prefix = format!("{PRODUCT}model Pedido:\n    int id\n    text nome\n");
    for tail in [
        "fn consultar(Produto p) -> int:\n    p.id\nPedido p:\n    id: 1\n    nome: \"A\"\nshow consultar(p)",
        "fn errado(Pedido p) -> Produto:\n    return p",
    ] {
        assert_eq!(
            checked(&format!("{prefix}{tail}")).unwrap_err().code,
            DiagnosticCode::TypeMismatch
        );
    }
}

#[test]
fn unresolved_nominal_names_and_unapproved_model_operations_fail_closed() {
    for tail in [
        "fn f(NaoExiste p) -> int:\n    1",
        "fn f() -> NaoExiste:\n    return 1",
        "fn f(Produto p, Produto p) -> int:\n    1",
        "fn f(Produto p) -> Produto:\n    p.nome = \"A\"\n    return p",
        "fn f(Produto p) -> Produto:\n    copia = p\n    return p",
        "fn f(Produto p) -> int:\n    show p\n    p.id",
        "fn f(p):\n    return p\nProduto p:\n    id: 1\n    nome: \"A\"\nf(p)",
        "fn f() -> Produto:\n    return 1",
        "fn f(Produto p) -> Produto:\n    if false:\n        return p",
        "fn f() -> list Produto:\n    []",
        "fn f(Produto p) -> Produto:\n    p",
        "fn f(Produto p) -> Produto:\n    return p + 1",
        "fn f(Produto p) -> Produto:\n    return -p",
        "fn f(Produto p) -> Produto:\n    return p[0]",
        "fn f(Produto p) -> Produto:\n    return p + indefinido",
        "fn f(Produto p) -> int:\n    return p.id",
    ] {
        assert!(checked(&format!("{PRODUCT}{tail}")).is_err(), "{tail}");
    }
}

#[test]
fn copies_charge_existing_text_and_list_budget() {
    let text = format!(
        "{PRODUCT}fn ler(Produto p) -> int:\n    p.id\nProduto p:\n    id: 1\n    nome: \"abc\"\nshow ler(p)"
    );
    let limits = RuntimeLimits {
        max_total_text_bytes: 3,
        ..RuntimeLimits::default()
    };
    assert_eq!(
        output(&text, limits).unwrap_err().code,
        DiagnosticCode::RuntimeLimit
    );
    let list = "model P:\n    list int xs\nfn ler(P p) -> int:\n    p.xs[0]\nP p:\n    xs: [1, 2]\nshow ler(p)";
    let limits = RuntimeLimits {
        max_total_list_items: 2,
        ..RuntimeLimits::default()
    };
    assert_eq!(
        output(list, limits).unwrap_err().code,
        DiagnosticCode::RuntimeLimit
    );
    assert_eq!(output(list, RuntimeLimits::default()).unwrap(), "1\n");
}

#[test]
fn checked_domain_metadata_is_nominal_but_scalar_host_cannot_admit_models() {
    let program = checked(&format!(
        "{PRODUCT}fn consultar(Produto p) -> Produto:\n    return p"
    ))
    .unwrap();
    let function = &program.functions()[0];
    let schema = program.models().find("Produto").unwrap();
    let kind = DomainKind::Atom(AtomKind::Model(ModelKind::new(schema)));
    let contract = DomainContract::from_checked(&program, function).unwrap();
    assert_eq!(contract.parameters(), &[kind]);
    assert_eq!(contract.return_kind(), DomainReturnKind::Value(kind));
    assert!(matches!(
        CompoundContract::from_checked(&program, function),
        Err(DataError::UnsupportedParameter { index: 0 })
    ));
}

#[test]
fn linked_calls_can_transfer_models_without_exporting_a_model_host_entrypoint() {
    let project = ModuleProject::load_with("app", &["consultar"], |name, _| {
        let text = match name {
            "app.abs" => "use estoque\npub fn consultar(int n) -> int:\n    estoque.ler(estoque.criar(n))",
            "estoque.abs" => "model Produto:\n    int id\npub fn criar(int n) -> Produto:\n    Produto p:\n        id: n\n    return p\npub fn ler(Produto p) -> int:\n    p.id",
            _ => return None,
        };
        Some(text.as_bytes().to_vec())
    })
    .unwrap();
    let report = project
        .invoke_export(
            "app",
            "app",
            "consultar",
            vec![DataValue::Scalar(ScalarValue::Int(14))],
            RuntimeLimits::default(),
            &control(),
        )
        .unwrap();
    assert_eq!(
        report.outcome.unwrap(),
        DataReturn::Value(DataValue::Scalar(ScalarValue::Int(14)))
    );
    assert!(matches!(
        project.invoke_export(
            "app",
            "estoque",
            "criar",
            vec![DataValue::Scalar(ScalarValue::Int(14))],
            RuntimeLimits::default(),
            &control(),
        ),
        Err(ProjectError::NotExported)
    ));
}
