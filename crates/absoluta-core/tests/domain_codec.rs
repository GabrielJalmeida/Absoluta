//! Fictional, schema-directed wire tests; no socket or external data.

use std::time::{Duration, Instant};

use absoluta_core::backend_codec::CodecLimits;
use absoluta_core::backend_codec::domain::{decode_arguments, encode_return};
use absoluta_core::backend_compound::{DataKind, DataValue};
use absoluta_core::backend_contract::{ScalarKind, ScalarValue};
use absoluta_core::backend_control::{CancellationToken, InvocationControl};
use absoluta_core::backend_domain::{
    AtomKind, AtomValue, DomainContract, DomainKind, DomainReturn, DomainReturnKind, DomainValue,
    ModelKind,
};
use absoluta_core::{
    CheckedProgram, FileId, RuntimeLimits, SourceFile, check_program, lower_program, parse_program,
    resolve_program,
};

fn program() -> CheckedProgram {
    let source = SourceFile::from_bytes(
        FileId::new(1),
        "wire.abs".into(),
        b"model Produto:\n    int id\n    text nome\n    list int codigos".to_vec(),
    )
    .unwrap();
    check_program(resolve_program(lower_program(parse_program(&source).unwrap())).unwrap()).unwrap()
}

fn control() -> InvocationControl {
    InvocationControl::new(
        CancellationToken::new(),
        Instant::now() + Duration::from_secs(60),
    )
}

fn contract(kind: DomainKind<'_>) -> DomainContract<'_> {
    DomainContract::new(vec![kind], DomainReturnKind::Value(kind))
}

fn roundtrip(contract: &DomainContract<'_>, body: &[u8]) -> Vec<u8> {
    let control = control();
    let mut values = decode_arguments(
        contract,
        body,
        CodecLimits::default(),
        RuntimeLimits::default(),
        &control,
    )
    .unwrap();
    encode_return(
        contract,
        &DomainReturn::Value(values.pop().unwrap()),
        CodecLimits::default(),
        RuntimeLimits::default(),
        &control,
    )
    .unwrap()
}

#[test]
fn model_object_is_order_independent_and_emits_schema_order() {
    let program = program();
    let kind = ModelKind::new(program.models().find("Produto").unwrap());
    let contract = contract(DomainKind::Atom(AtomKind::Model(kind)));
    let output = roundtrip(
        &contract,
        br#"[{"codigos":[2,7],"nome":"caderno","id":42}]"#,
    );
    assert_eq!(output, br#"{"id":42,"nome":"caderno","codigos":[2,7]}"#);
}

#[test]
fn strict_object_rejects_missing_extra_duplicate_and_wrong_type() {
    let program = program();
    let kind = ModelKind::new(program.models().find("Produto").unwrap());
    let contract = contract(DomainKind::Atom(AtomKind::Model(kind)));
    let invalid: &[&[u8]] = &[
        br#"[{"id":42,"nome":"caderno"}]"#,
        br#"[{"id":42,"nome":"caderno","codigos":[],"extra":1}]"#,
        br#"[{"id":42,"id":7,"nome":"caderno","codigos":[]}]"#,
        br#"[{"id":42,"\u0069d":7,"nome":"caderno","codigos":[]}]"#,
        br#"[{"id":"42","nome":"caderno","codigos":[]}]"#,
        br#"[{"id":42.0,"nome":"caderno","codigos":[]}]"#,
        br#"[{"id":42,"nome":null,"codigos":[]}]"#,
        br#"[{"id":42,"nome":"caderno","codigos":[[1]]}]"#,
        br#"[{"id":42,"nome":"caderno","codigos":[],}]"#,
        br#"[null]"#,
        br#"[{}] []"#,
    ];
    for body in invalid {
        assert!(
            decode_arguments(
                &contract,
                body,
                CodecLimits::default(),
                RuntimeLimits::default(),
                &control()
            )
            .is_err()
        );
    }
}

#[test]
fn typed_model_arrays_and_empty_arrays_roundtrip() {
    let program = program();
    let kind = ModelKind::new(program.models().find("Produto").unwrap());
    let contract = contract(DomainKind::Atom(AtomKind::ModelList(kind)));
    assert_eq!(roundtrip(&contract, b"[[]]"), b"[]");
    assert_eq!(
        roundtrip(&contract, br#"[[{"id":1,"nome":"p","codigos":[]}]]"#),
        br#"[{"id":1,"nome":"p","codigos":[]}]"#
    );
}

#[test]
fn optional_absence_and_result_variants_are_explicit() {
    let program = program();
    let kind = AtomKind::ModelList(ModelKind::new(program.models().find("Produto").unwrap()));
    let optional = contract(DomainKind::Optional(kind));
    assert_eq!(roundtrip(&optional, b"[null]"), b"null");
    assert_eq!(roundtrip(&optional, b"[[]]"), b"[]");
    let result = contract(DomainKind::Result {
        success: kind,
        failure: AtomKind::Data(DataKind::Scalar(ScalarKind::Text)),
    });
    assert_eq!(roundtrip(&result, br#"[{"ok":[]}]"#), br#"{"ok":[]}"#);
    assert_eq!(
        roundtrip(&result, br#"[{"fail":"Sem estoque"}]"#),
        br#"{"fail":"Sem estoque"}"#
    );
    let invalid: &[&[u8]] = &[
        br#"[{"ok":[],"fail":"erro"}]"#,
        br#"[{"ok":[],"ok":[]}]"#,
        br#"[{"err":"erro"}]"#,
        br#"[{"fail":0}]"#,
        br#"[{}]"#,
        br#"[{"ok":null}]"#,
        br#"[null]"#,
        br#"[{"ok":[],}]"#,
    ];
    for body in invalid {
        assert!(
            decode_arguments(
                &result,
                body,
                CodecLimits::default(),
                RuntimeLimits::default(),
                &control()
            )
            .is_err()
        );
    }
}

#[test]
fn list_fields_share_one_budget_with_outer_lists_and_other_arguments() {
    let program = program();
    let kind = DomainKind::Atom(AtomKind::ModelList(ModelKind::new(
        program.models().find("Produto").unwrap(),
    )));
    let contract = DomainContract::new(vec![kind, kind], DomainReturnKind::Unit);
    let body = br#"[[{"id":1,"nome":"abc","codigos":[1]}],[{"id":2,"nome":"def","codigos":[2]}]]"#;
    let limits = RuntimeLimits {
        max_total_list_items: 4,
        max_total_text_bytes: 6,
        ..RuntimeLimits::default()
    };
    assert!(decode_arguments(&contract, body, CodecLimits::default(), limits, &control()).is_ok());
    for limits in [
        RuntimeLimits {
            max_total_list_items: 3,
            ..limits
        },
        RuntimeLimits {
            max_total_text_bytes: 5,
            ..limits
        },
    ] {
        assert!(
            decode_arguments(&contract, body, CodecLimits::default(), limits, &control()).is_err()
        );
    }
}

#[test]
fn unit_and_scalar_strictness_are_preserved() {
    let unit = DomainContract::new(Vec::new(), DomainReturnKind::Unit);
    assert_eq!(
        encode_return(
            &unit,
            &DomainReturn::Unit,
            CodecLimits::default(),
            RuntimeLimits::default(),
            &control()
        )
        .unwrap(),
        b"null"
    );
    let scalar = contract(DomainKind::Atom(AtomKind::Data(DataKind::Scalar(
        ScalarKind::Int,
    ))));
    assert_eq!(roundtrip(&scalar, b"[42]"), b"42");
    for body in [b"[1.0]".as_slice(), b"[1,2]", b"[1]x", b"[]"] {
        assert!(
            decode_arguments(
                &scalar,
                body,
                CodecLimits::default(),
                RuntimeLimits::default(),
                &control()
            )
            .is_err()
        );
    }
}

#[test]
fn byte_caps_cancellation_and_wrong_return_are_fail_closed() {
    let kind = DomainKind::Atom(AtomKind::Data(DataKind::Scalar(ScalarKind::Text)));
    let contract = contract(kind);
    let caps = CodecLimits {
        max_request_bytes: 3,
        max_response_bytes: 3,
        ..CodecLimits::default()
    };
    let payload = DomainReturn::Value(DomainValue::Atom(AtomValue::Data(DataValue::Scalar(
        ScalarValue::Text("abc".into()),
    ))));
    assert!(
        decode_arguments(
            &contract,
            br#"["abc"]"#,
            caps,
            RuntimeLimits::default(),
            &control()
        )
        .is_err()
    );
    assert!(
        encode_return(
            &contract,
            &payload,
            caps,
            RuntimeLimits::default(),
            &control()
        )
        .is_err()
    );
    assert!(
        encode_return(
            &contract,
            &DomainReturn::Unit,
            CodecLimits::default(),
            RuntimeLimits::default(),
            &control()
        )
        .is_err()
    );
    let token = CancellationToken::new();
    token.cancel();
    let cancelled = InvocationControl::new(token, Instant::now() + Duration::from_secs(60));
    assert!(
        decode_arguments(
            &contract,
            br#"["x"]"#,
            CodecLimits::default(),
            RuntimeLimits::default(),
            &cancelled
        )
        .is_err()
    );
    assert!(
        encode_return(
            &contract,
            &payload,
            CodecLimits::default(),
            RuntimeLimits::default(),
            &cancelled
        )
        .is_err()
    );
}
