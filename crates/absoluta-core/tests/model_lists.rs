//! F6d.1g — explicit immutable nominal lists with synthetic data.

use absoluta_core::{
    CapabilitySet, CheckedProgram, Diagnostic, DiagnosticCode, Effect, FileId, RuntimeHost,
    RuntimeLimits, SourceFile, StmtKind, Type, analyze_effects, check_program, lower_program,
    parse_program, resolve_program, run_program, run_program_with_capabilities,
};

const MODEL: &str = "model Produto:\n    int id\n    text nome\n";
const VALUES: &str =
    "Produto p1:\n    id: 1\n    nome: \"A\"\nProduto p2:\n    id: 2\n    nome: \"B\"\n";
const LIST: &str = "list Produto produtos = [p1, p2]\n";

fn source(text: &str) -> SourceFile {
    SourceFile::from_bytes(
        FileId::new(1),
        "model_lists.abs".into(),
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
fn empty_and_populated_lists_keep_exact_nominal_identity_in_one_slot() {
    let input = format!("{MODEL}{VALUES}{LIST}list Produto vazio = []");
    let parsed = parse_program(&source(&input)).unwrap();
    let StmtKind::ModelListBinding(binding) = &parsed.statements[3].kind else {
        panic!("expected nominal list binding");
    };
    assert_eq!(binding.model, "Produto");
    assert_eq!(binding.name, "produtos");
    assert_eq!(binding.items.len(), 2);
    let program = checked(&input).unwrap();
    let model = program.models().find("Produto").unwrap().id();
    assert_eq!(
        program.slot_types(),
        &[
            Type::Model(model),
            Type::Model(model),
            Type::ModelList(model),
            Type::ModelList(model)
        ]
    );
    assert!(std::mem::size_of::<Type>() <= 4);
    assert!(!Type::ALL.contains(&Type::ModelList(model)));
}

#[test]
fn index_passes_one_model_to_function_and_iteration_reads_fields_in_order() {
    let input = format!(
        "{MODEL}fn ler(Produto p) -> text:\n    p.nome\n{VALUES}{LIST}show ler(produtos[1])\nfor produto in produtos:\n    show produto.id\n    show produto.nome"
    );
    assert_eq!(
        output(&input, RuntimeLimits::default()).unwrap(),
        "B\n1\nA\n2\nB\n"
    );
}

#[test]
fn empty_and_repeated_scoped_lists_have_no_stale_items() {
    let input = format!(
        "{MODEL}{VALUES}list Produto vazio = []\nfor produto in vazio:\n    show produto.nome\nfor n in [1, 2]:\n    {LIST}    for produto in produtos:\n        show produto.id"
    );
    assert_eq!(
        output(&input, RuntimeLimits::default()).unwrap(),
        "1\n2\n1\n2\n"
    );
}

#[test]
fn early_return_from_model_iteration_never_visits_remaining_items() {
    let input = format!(
        "{MODEL}fn primeiro(Produto a, Produto b) -> Produto:\n    list Produto items = [a, b]\n    for item in items:\n        return item\n    return b\nfn ler(Produto p) -> int:\n    p.id\n{VALUES}show ler(primeiro(p1, p2))"
    );
    // Two root strings, two argument copies, two list copies, one
    // iteration copy and one returned model copy: no remaining item copied.
    let limits = RuntimeLimits {
        max_total_list_items: 2,
        max_total_text_bytes: 8,
        ..RuntimeLimits::default()
    };
    assert_eq!(output(&input, limits).unwrap(), "1\n");
}

#[test]
fn direct_index_and_iteration_do_not_allocate_a_second_outer_list() {
    let input = format!(
        "{MODEL}fn ler(Produto p) -> int:\n    p.id\n{VALUES}{LIST}show ler(produtos[0])\nfor produto in produtos:\n    show produto.id"
    );
    let limits = RuntimeLimits {
        max_total_list_items: 2,
        ..RuntimeLimits::default()
    };
    assert_eq!(output(&input, limits).unwrap(), "1\n1\n2\n");
    let limit = RuntimeLimits {
        max_total_list_items: 1,
        ..RuntimeLimits::default()
    };
    assert_eq!(
        output(&input, limit).unwrap_err().code,
        DiagnosticCode::RuntimeLimit
    );
    let limit = RuntimeLimits {
        max_list_items: 1,
        ..RuntimeLimits::default()
    };
    assert_eq!(
        output(&input, limit).unwrap_err().code,
        DiagnosticCode::RuntimeLimit
    );
}

#[test]
fn copying_nested_scalar_fields_charges_the_shared_ledger() {
    let input =
        format!("{MODEL}fn ler(Produto p) -> int:\n    p.id\n{VALUES}{LIST}show ler(produtos[0])");
    let limit = RuntimeLimits {
        max_total_text_bytes: 4,
        ..RuntimeLimits::default()
    };
    assert_eq!(
        output(&input, limit).unwrap_err().code,
        DiagnosticCode::RuntimeLimit
    );
    let limit = RuntimeLimits {
        max_total_text_bytes: 5,
        ..RuntimeLimits::default()
    };
    assert_eq!(output(&input, limit).unwrap(), "1\n");

    let input = "model P:\n    list int xs\nP p:\n    xs: [1, 2]\nlist P ps = [p]\nfor x in ps:\n    show x.xs[0]";
    let limit = RuntimeLimits {
        max_total_list_items: 6,
        ..RuntimeLimits::default()
    };
    assert_eq!(
        output(input, limit).unwrap_err().code,
        DiagnosticCode::RuntimeLimit
    );
    assert_eq!(output(input, RuntimeLimits::default()).unwrap(), "1\n");
}

#[test]
fn indexes_are_zero_based_and_bounds_are_controlled() {
    let prefix = format!(
        "{MODEL}fn ler(Produto p) -> int:\n    p.id\n{VALUES}{LIST}list Produto vazio = []\n"
    );
    for tail in [
        "show ler(produtos[-1])",
        "show ler(produtos[2])",
        "show ler(vazio[0])",
    ] {
        assert_eq!(
            output(&format!("{prefix}{tail}"), RuntimeLimits::default())
                .unwrap_err()
                .code,
            DiagnosticCode::IndexOutOfBounds
        );
    }
}

#[test]
fn nominal_identity_mutation_and_unapproved_forms_fail_closed() {
    let prefix = format!(
        "{MODEL}model Pedido:\n    int id\n    text nome\n{VALUES}Pedido pedido:\n    id: 3\n    nome: \"C\"\n{LIST}"
    );
    for tail in [
        "list Produto outra = [pedido]",
        "list Produto outra = [1]",
        "list Produto outra = [[p1]]",
        "list Outro outra = []",
        "list Produto outra = produtos",
        "list Produto outra = 1",
        "list Produto produtos = []",
        "list Produto ai = []",
        "produtos = []",
        "produtos[0] = p2",
        "copia = produtos",
        "copia = [p1, p2]",
        "copia = produtos[0]",
        "show produtos",
        "show produtos[0]",
        "show produtos[true]",
        "for produto in produtos:\n    produto.nome = \"X\"",
        "for produto in produtos:\n    produto = p1",
        "for p1 in produtos:\n    show p1.id",
        "for produto in produtos:\n    show produto.id\nshow produto.id",
        "if true:\n    list Produto interna = [p1]\nfor produto in interna:\n    show produto.id",
        "fn f(list Produto p) -> int:\n    1",
        "fn f() -> list Produto:\n    []",
    ] {
        assert!(
            checked(&format!("{prefix}{tail}")).is_err(),
            "accepted {tail}"
        );
    }
}

#[test]
fn initializer_call_effects_are_preflighted_before_list_publication() {
    let input = "model P:\n    int id\nfn criar(int n) -> P:\n    show n\n    P p:\n        id: n\n    return p\nlist P ps = [criar(1), criar(2)]";
    let program = checked(input).unwrap();
    assert!(
        analyze_effects(&program)
            .unwrap()
            .iter()
            .any(|r| r.effect == Effect::ConsoleWrite)
    );
    let mut host = Host::default();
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
    assert_eq!(output(input, RuntimeLimits::default()).unwrap(), "1\n2\n");
}
