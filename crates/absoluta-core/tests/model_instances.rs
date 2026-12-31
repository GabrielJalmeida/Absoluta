//! F6d.1b.2: indented, immutable local model instances using synthetic data.

use absoluta_core::{
    CapabilitySet, CheckedProgram, Diagnostic, DiagnosticCode, Effect, FileId, RuntimeHost,
    RuntimeLimits, SourceFile, StmtKind, Type, analyze_effects, check_program, lower_program,
    parse_program, resolve_program, run_program, run_program_with_capabilities,
};

const PRODUCT: &str =
    "model Produto:\n    int id\n    text nome\n    int quantidade\n    list int codigos\n";
const INSTANCE: &str = "Produto produto:\n    nome: \"Notebook\"\n    codigos: [10, 20]\n    quantidade: 7\n    id: 1\n";

#[derive(Default)]
struct MemoryHost(String);

impl RuntimeHost for MemoryHost {
    fn emit_output(&mut self, text: &str) -> Result<(), String> {
        self.0.push_str(text);
        Ok(())
    }
}

fn source(text: &str) -> SourceFile {
    SourceFile::from_bytes(
        FileId::new(1),
        "model_instance.abs".into(),
        text.as_bytes().to_vec(),
    )
    .unwrap()
}

fn checked(text: &str) -> Result<CheckedProgram, Diagnostic> {
    check_program(resolve_program(lower_program(parse_program(&source(
        text,
    ))?))?)
}

fn output(text: &str, limits: RuntimeLimits) -> Result<String, Diagnostic> {
    let program = checked(text)?;
    let mut host = MemoryHost::default();
    run_program(&program, &mut host, limits)?;
    Ok(host.0)
}

#[test]
fn approved_indentation_and_read_only_fields_execute_end_to_end() {
    let input = format!(
        "{PRODUCT}{INSTANCE}show produto.nome\nshow produto.quantidade + produto.id\nshow produto.codigos[0]\nnome = produto.nome\nquantidade = produto.quantidade\nshow \"{{nome}}: {{quantidade}}\""
    );
    let parsed = parse_program(&source(&input)).unwrap();
    let StmtKind::ModelBinding(binding) = &parsed.statements[1].kind else {
        panic!("expected instance");
    };
    assert_eq!(binding.model, "Produto");
    assert_eq!(binding.name, "produto");
    assert_eq!(binding.fields[0].name, "nome");
    assert_eq!(
        output(&input, RuntimeLimits::default()).unwrap(),
        "Notebook\n8\n10\nNotebook: 7\n"
    );
}

#[test]
fn instances_have_distinct_fields_and_empty_lists_receive_exact_context() {
    let input = format!(
        "{PRODUCT}{INSTANCE}Produto outro:\n    id: produto.id + 1\n    nome: \"Monitor\"\n    quantidade: 2\n    codigos: []\nshow produto.nome\nshow outro.nome\nshow len(outro.codigos)\ncopia = produto.codigos\ncopia[0] = 99\nshow produto.codigos[0]\nshow copia[0]"
    );
    assert_eq!(
        output(&input, RuntimeLimits::default()).unwrap(),
        "Notebook\nMonitor\n0\n10\n99\n"
    );
}

#[test]
fn local_models_work_inside_functions_branches_and_repeated_iterations() {
    let input = format!(
        "{PRODUCT}fn estoque(int n) -> int:\n    Produto item:\n        id: 1\n        nome: \"A\"\n        quantidade: n\n        codigos: []\n    item.quantidade + 1\nfor n in [1, 2, 3]:\n    if n > 0:\n        Produto item:\n            id: n\n            nome: \"B\"\n            quantidade: estoque(n)\n            codigos: []\n        show item.quantidade\nshow estoque(4)"
    );
    assert_eq!(
        output(&input, RuntimeLimits::default()).unwrap(),
        "2\n3\n4\n5\n"
    );
}

#[test]
fn field_initializers_evaluate_once_in_written_order_even_if_schema_order_differs() {
    let input = "model P:\n    int primeiro\n    int segundo\nfn mark(int n) -> int:\n    show n\n    n\nP item:\n    segundo: mark(2)\n    primeiro: mark(1)\nshow item.primeiro + item.segundo";
    assert_eq!(
        output(input, RuntimeLimits::default()).unwrap(),
        "2\n1\n3\n"
    );
    let effect_only =
        "model P:\n    int id\nfn mark(int n) -> int:\n    show n\n    n\nP item:\n    id: mark(2)";
    let program = checked(effect_only).unwrap();
    let requirements = analyze_effects(&program).unwrap();
    assert!(
        requirements
            .iter()
            .any(|req| req.effect == Effect::ConsoleWrite)
    );
    let mut host = MemoryHost::default();
    assert_eq!(
        run_program_with_capabilities(
            &program,
            &mut host,
            RuntimeLimits::default(),
            CapabilitySet::none()
        )
        .unwrap_err()
        .code,
        DiagnosticCode::CapabilityDenied
    );
    assert!(host.0.is_empty());
}

#[test]
fn exact_shape_types_and_visibility_are_checked_before_execution() {
    for input in [
        "P item:\n    id: 1",
        "model P:\n    int id\n    text nome\nP item:\n    id: 1",
        "model P:\n    int id\nP item:\n    id: 1\n    id: 2",
        "model P:\n    int id\nP item:\n    other: 1",
        "model P:\n    int id\nP item:\n    id: \"wrong\"",
        "model P:\n    int id\nP item:\n    id: 1.0",
        "model P:\n    int id\nP item:\n    id: [1]",
        "model P:\n    list int id\nP item:\n    id: [true]",
        "model P:\n    int id\nP item:\n    id: item.id",
        "model P:\n    int id\nP item:\n    id: 1\nshow item.unknown",
        "model P:\n    int id\nif true:\n    P item:\n        id: 1\nshow item.id",
        "model P:\n    int id\nitem = 4\nP item:\n    id: 1",
        "model P:\n    int id\nP item:\n    id: 1\nP item:\n    id: 2",
        "model P:\n    int id\nP item:\n    id: 1\nfor item in [1]:\n    show item",
        "model P:\n    int id\nfn f() -> int:\n    P item:\n        id: 1\n    item.unknown",
    ] {
        assert!(checked(input).is_err(), "accepted invalid source: {input}");
    }
}

#[test]
fn immutable_fields_and_not_yet_implemented_whole_model_forms_are_rejected() {
    for suffix in [
        "produto.nome = \"A\"",
        "produto.codigos[0] = 2",
        "produto = 7",
        "ask produto",
        "show produto",
        "p = produto",
        "list Produto produtos = []",
        "show produto.nome.outro",
    ] {
        assert!(
            checked(&format!("{PRODUCT}{INSTANCE}{suffix}")).is_err(),
            "accepted {suffix}"
        );
    }
    for input in [
        "model P:\n    int id\nP item:\n    id: 1, id: 2",
        "model P:\n    int id\nP item:\n    id: 1; id: 2",
        "model P:\n    int id\nP item = id: 1",
        "model P:\n    int id\nP item = P(id: 1)",
    ] {
        assert!(
            checked(input).is_err(),
            "accepted unapproved construction: {input}"
        );
    }
}

#[test]
fn model_fields_share_runtime_limits_and_skipped_branches_allocate_nothing() {
    let input = "model P:\n    text a\n    text b\n    list int xs\n    list int ys\nP item:\n    a: \"ab\"\n    b: \"cd\"\n    xs: [1, 2]\n    ys: [3, 4]";
    let text_limit = RuntimeLimits {
        max_total_text_bytes: 3,
        ..RuntimeLimits::default()
    };
    assert_eq!(
        output(input, text_limit).unwrap_err().code,
        DiagnosticCode::RuntimeLimit
    );
    let list_limit = RuntimeLimits {
        max_total_list_items: 3,
        ..RuntimeLimits::default()
    };
    assert_eq!(
        output(input, list_limit).unwrap_err().code,
        DiagnosticCode::RuntimeLimit
    );
    let skipped = "model P:\n    text nome\nif false:\n    P item:\n        nome: \"abc\"";
    let zero = RuntimeLimits {
        max_total_text_bytes: 0,
        ..RuntimeLimits::default()
    };
    assert_eq!(output(skipped, zero).unwrap(), "");
}

#[test]
fn syntax_remains_contextual_and_existing_decimal_and_named_commands_work() {
    let input = format!("{PRODUCT}{INSTANCE}model = 7\nshow model\nshow 12.5\nshow produto.id");
    assert_eq!(
        output(&input, RuntimeLimits::default()).unwrap(),
        "7\n12.5\n1\n"
    );
    assert!(checked("v = 1\nshow v.campo").is_err());
}

#[test]
fn each_instance_has_one_nominal_checked_slot_even_for_equal_schema_shapes() {
    let input = "model Produto:\n    int id\n    text nome\nmodel Pedido:\n    int id\n    text nome\nProduto p:\n    nome: \"Notebook\"\n    id: 1\nPedido pedido:\n    id: 2\n    nome: \"Compra\"";
    let program = checked(input).unwrap();
    let product = program.models().find("Produto").unwrap();
    let order = program.models().find("Pedido").unwrap();
    assert_eq!(
        program.slot_types(),
        &[Type::Model(product.id()), Type::Model(order.id())]
    );
    assert_ne!(product.id(), order.id());
    assert!(std::mem::size_of_val(&product.id()) <= 2);
    assert!(std::mem::size_of::<Type>() <= 4);
}

#[test]
fn indexed_model_lists_preserve_direct_read_budget_without_copying_the_list() {
    let input = "model P:\n    list int xs\nP item:\n    xs: [10, 20]\nshow item.xs[1]";
    let limits = RuntimeLimits {
        max_total_list_items: 2,
        ..RuntimeLimits::default()
    };
    assert_eq!(output(input, limits).unwrap(), "20\n");
    let copy = "model P:\n    list int xs\nP item:\n    xs: [10, 20]\ncopia = item.xs";
    assert_eq!(
        output(copy, limits).unwrap_err().code,
        DiagnosticCode::RuntimeLimit
    );
}

#[test]
fn a_single_nominal_slot_preserves_the_prior_logical_frame_charge() {
    use std::time::{Duration, Instant};

    use absoluta_core::backend_compound::CompoundBundle;
    use absoluta_core::backend_control::{CancellationToken, InvocationControl};

    let with_model = "model P:\n    int a\n    int b\nfn f() -> int:\n    if false:\n        P item:\n            a: 1\n            b: 2\n    7";
    let with_scalars = "fn f() -> int:\n    if false:\n        a = 1\n        b = 2\n    7";
    let usage = |input| {
        let program = checked(input).unwrap();
        let function = &program.functions()[0];
        let bundle = CompoundBundle::new(&program, &[function]).unwrap();
        let entry = bundle.entrypoint(function).unwrap();
        let control = InvocationControl::new(
            CancellationToken::new(),
            Instant::now() + Duration::from_secs(60),
        );
        let report = bundle.invoke(&entry, vec![], RuntimeLimits::default(), &control);
        assert!(report.outcome.is_ok());
        report.usage.unwrap()
    };
    assert_eq!(usage(with_model), usage(with_scalars));
}
