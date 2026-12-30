//! F6d.1: explicit list type prefix, preserving the earlier scalar/list surface.

use std::time::{Duration, Instant};

use absoluta_core::backend_codec::{CodecLimits, compound as wire};
use absoluta_core::backend_compound::{CompoundBundle, CompoundContract, DataKind, DataReturnKind};
use absoluta_core::backend_contract::ScalarKind;
use absoluta_core::backend_control::{CancellationToken, InvocationControl};
use absoluta_core::backend_invoke::PureBundle;
use absoluta_core::{
    CheckedProgram, Diagnostic, FileId, ScalarType, SourceFile, StmtKind, Type, TypeAnnotation,
    check_program, lower_program, parse_program, resolve_program,
};

fn source(text: &str) -> SourceFile {
    SourceFile::from_bytes(
        FileId::new(1),
        "explicit_list.abs".into(),
        text.as_bytes().to_vec(),
    )
    .unwrap()
}

fn checked(text: &str) -> Result<CheckedProgram, Diagnostic> {
    check_program(resolve_program(lower_program(parse_program(&source(
        text,
    ))?))?)
}

#[test]
fn explicit_binding_uses_exact_list_type_and_retains_legacy_inference() {
    let program = checked("list int numeros = [10, 20, 30]\nlist float precos = [1.25]\nlist text nomes = []\nlist bool flags = [true, false]\nint legado = []\nlist = 7\nshow list").unwrap();
    assert_eq!(
        program.slot_types(),
        &[
            Type::List(ScalarType::Int),
            Type::List(ScalarType::Float),
            Type::List(ScalarType::Text),
            Type::List(ScalarType::Bool),
            Type::List(ScalarType::Int),
            Type::Int,
        ]
    );
    let parsed = parse_program(&source("list int numeros = []")).unwrap();
    let StmtKind::Binding {
        annotation,
        name,
        name_span,
        ..
    } = &parsed.statements[0].kind
    else {
        panic!("expected binding");
    };
    assert_eq!(*annotation, Some(TypeAnnotation::List(ScalarType::Int)));
    assert_eq!(name, "numeros");
    assert_eq!(name_span.start_byte(), 9);
}

#[test]
fn explicit_binding_does_not_accept_scalar_or_coerce_elements() {
    for body in [
        "list int numeros = 1",
        "list float numeros = [1]",
        "list int numeros = [1, 2.0]",
        "list text nomes = [true]",
        "list bool flags = [[true]]",
        "list int numeros = [1]\nlist text numeros = []",
        "numeros = 1\nlist int numeros = [1]",
        "fn f() -> int:\n    list int x = 1\n    x",
    ] {
        assert!(checked(body).is_err(), "unexpected acceptance: {body}");
    }
}

#[test]
fn unknown_compound_types_and_invalid_prefixes_remain_rejected() {
    for body in [
        "list Produto produtos = []",
        "list list numeros = []",
        "list Int numeros = []",
        "fn f(list int) -> int:\n    1",
        "fn f(xs) -> list int:\n    xs",
        "fn f(list int xs):\n    return xs",
        "fn f() -> list Produto:\n    []",
        "ask list int numeros",
    ] {
        assert!(checked(body).is_err(), "unexpected acceptance: {body}");
    }
}

#[test]
fn explicitly_typed_list_signatures_need_no_top_level_inference_call() {
    let program = checked("fn echo(list int numeros) -> list int:\n    numeros\nfn empty() -> list text:\n    []\nfn total(list int numeros) -> int:\n    soma = 0\n    for n in numeros:\n        soma = soma + n\n    soma").unwrap();
    let funcs = program.functions();
    assert_eq!(funcs[0].parameter_types(), &[Type::List(ScalarType::Int)]);
    assert_eq!(funcs[0].return_type(), Type::List(ScalarType::Int));
    assert_eq!(funcs[1].return_type(), Type::List(ScalarType::Text));
    assert_eq!(funcs[2].return_type(), Type::Int);
    let contract = CompoundContract::from_checked(&program, &funcs[0]).unwrap();
    assert_eq!(contract.parameters(), &[DataKind::List(ScalarKind::Int)]);
    assert_eq!(
        contract.return_kind(),
        DataReturnKind::Value(DataKind::List(ScalarKind::Int))
    );
    assert!(PureBundle::new(&program, &[&funcs[0]]).is_err());
}

#[test]
fn all_four_list_kinds_work_for_parameters_return_and_empty_literals() {
    for (keyword, kind, literal, body, expected) in [
        ("int", ScalarType::Int, "[1, 2]", "[[1,2]]", "[1,2]"),
        ("float", ScalarType::Float, "[1.25]", "[[1.25]]", "[1.25]"),
        (
            "text",
            ScalarType::Text,
            "[\"abc\"]",
            "[[\"abc\"]]",
            "[\"abc\"]",
        ),
        ("bool", ScalarType::Bool, "[true]", "[[true]]", "[true]"),
    ] {
        let program = checked(&format!("fn echo(list {keyword} items) -> list {keyword}:\n    items\nfn empty() -> list {keyword}:\n    []\nx = echo({literal})\ny = empty()\nz = echo([])")).unwrap();
        assert_eq!(program.slot_types(), &[Type::List(kind); 3]);
        let root = &program.functions()[0];
        let bundle = CompoundBundle::new(&program, &[root]).unwrap();
        let entry = bundle.entrypoint(root).unwrap();
        let control = InvocationControl::new(
            CancellationToken::new(),
            Instant::now() + Duration::from_secs(60),
        );
        let args = wire::decode_arguments(
            entry.contract(),
            body.as_bytes(),
            CodecLimits::default(),
            Default::default(),
            &control,
        )
        .unwrap();
        let returned = bundle
            .invoke(&entry, args, Default::default(), &control)
            .outcome
            .unwrap();
        let encoded = wire::encode_return(
            entry.contract(),
            &returned,
            CodecLimits::default(),
            Default::default(),
            &control,
        )
        .unwrap();
        assert_eq!(encoded, expected.as_bytes());
    }
}

#[test]
fn wrong_arguments_and_return_types_fail_before_execution() {
    for body in [
        "fn f(list int xs) -> int:\n    1\nx = f(1)",
        "fn f(list int xs) -> int:\n    1\nx = f([true])",
        "fn f(list int xs) -> int:\n    xs",
        "fn f() -> list int:\n    1",
        "fn f() -> list bool:\n    [1]",
        "fn f(int x) -> int:\n    x\ny = f([1])",
        "fn f(list int xs, y) -> int:\n    1",
    ] {
        assert!(checked(body).is_err(), "unexpected acceptance: {body}");
    }
}

#[test]
fn typed_multiline_signature_and_existing_list_identifier_are_compatible() {
    let program = checked("fn list(\n    list text nomes,\n    int n\n) -> text:\n    nomes[n]\nx = list([\"Ana\"], 0)").unwrap();
    assert_eq!(program.slot_types(), &[Type::Text]);
    assert_eq!(
        program.functions()[0].parameter_types(),
        &[Type::List(ScalarType::Text), Type::Int]
    );
}
