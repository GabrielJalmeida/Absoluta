//! E4.3a: scalar codec fixture tests, synthetic data only.

use std::time::{Duration, Instant};

use absoluta_core::backend_codec::{CodecError, CodecLimits, decode_arguments, encode_return};
use absoluta_core::backend_contract::{
    ReturnKind, ScalarContract, ScalarKind, ScalarReturn, ScalarValue,
};
use absoluta_core::backend_control::{CancellationToken, ControlExit, InvocationControl};
use absoluta_core::backend_invoke::{InvokeError, PureBundle};
use absoluta_core::{
    CheckedProgram, FileId, FiniteFloat, RuntimeLimits, SourceFile, check_program, lower_program,
    parse_program, resolve_program,
};

fn checked(text: &str) -> CheckedProgram {
    let source = SourceFile::from_bytes(
        FileId::new(1),
        "fixture.abs".into(),
        text.as_bytes().to_vec(),
    )
    .unwrap();
    check_program(resolve_program(lower_program(parse_program(&source).unwrap())).unwrap()).unwrap()
}

fn contract(source: &str) -> ScalarContract {
    let program = checked(source);
    ScalarContract::from_checked(&program, &program.functions()[0]).unwrap()
}

fn control() -> InvocationControl {
    InvocationControl::new(
        CancellationToken::new(),
        Instant::now() + Duration::from_secs(60),
    )
}

const INT: &str = "fn identity(int n) -> int:\n    n";
const FLOAT: &str = "fn identity(float n) -> float:\n    n";
const TEXT: &str = "fn identity(text n) -> text:\n    n";
const PAIR: &str = "fn first(text a, text b) -> text:\n    a";
const UNIT: &str = "fn noop():\n    return";

fn decode(contract: &ScalarContract, body: &[u8]) -> Result<Vec<ScalarValue>, CodecError> {
    decode_arguments(
        contract,
        body,
        CodecLimits::default(),
        RuntimeLimits::default(),
        &control(),
    )
}

fn encode(contract: &ScalarContract, value: ScalarReturn) -> Result<Vec<u8>, CodecError> {
    encode_return(
        contract,
        &value,
        CodecLimits::default(),
        RuntimeLimits::default(),
        &control(),
    )
}

#[test]
fn decodes_all_scalar_types_and_escaped_utf8() {
    let contract = contract("fn first(int i, float f, text t, bool b) -> int:\n    i");
    let arguments = decode(
        &contract,
        br#" [ -9223372036854775808, 1.25e0, "\uD83E\uDDEA \u00e9 \" \\ \n", true ] "#,
    )
    .unwrap();
    assert_eq!(
        arguments,
        vec![
            ScalarValue::Int(i64::MIN),
            ScalarValue::Float(FiniteFloat::new(1.25).unwrap()),
            ScalarValue::Text("🧪 é \" \\ \n".into()),
            ScalarValue::Bool(true),
        ]
    );
}

#[test]
fn integer_extremes_and_numeric_tokens_are_not_coerced() {
    let int = contract(INT);
    for (raw, n) in [
        (b"[9223372036854775807]".as_slice(), i64::MAX),
        (b"[-9223372036854775808]".as_slice(), i64::MIN),
        (b"[-0]".as_slice(), 0),
    ] {
        assert_eq!(decode(&int, raw), Ok(vec![ScalarValue::Int(n)]));
    }
    for raw in [
        b"[9223372036854775808]".as_slice(),
        b"[-9223372036854775809]",
    ] {
        assert_eq!(
            decode(&int, raw),
            Err(CodecError::IntegerRange { index: 0 })
        );
    }
    assert_eq!(
        decode(&int, b"[1.0]"),
        Err(CodecError::ArgumentType {
            index: 0,
            expected: ScalarKind::Int,
        })
    );
    let float = contract(FLOAT);
    for raw in [b"[1]".as_slice(), b"[9223372036854775808]"] {
        assert_eq!(
            decode(&float, raw),
            Err(CodecError::ArgumentType {
                index: 0,
                expected: ScalarKind::Float,
            })
        );
    }
    assert!(decode(&float, b"[1e9999]").is_err());
    assert!(decode(&float, b"[NaN]").is_err());
}

#[test]
fn finite_float_roundtrips_and_zero_is_canonical() {
    let float = contract(FLOAT);
    for number in [
        f64::MAX,
        f64::MIN,
        f64::MIN_POSITIVE,
        f64::from_bits(1),
        1.2345678901234567,
        0.0,
        -0.0,
        2.0,
    ] {
        let expected = FiniteFloat::new(number).unwrap();
        let bytes = encode(&float, ScalarReturn::Scalar(ScalarValue::Float(expected))).unwrap();
        let mut body = vec![b'['];
        body.extend(bytes);
        body.push(b']');
        let arguments = decode(&float, &body).unwrap();
        assert_eq!(arguments, vec![ScalarValue::Float(expected)]);
        let ScalarValue::Float(actual) = &arguments[0] else {
            panic!("float required");
        };
        assert_eq!(actual.get().to_bits(), expected.get().to_bits());
    }
    assert_eq!(
        decode(&float, b"[-0.0]"),
        Ok(vec![ScalarValue::Float(FiniteFloat::new(0.0).unwrap())])
    );
}

#[test]
fn rejects_nested_shapes_wrong_types_and_invalid_json() {
    let int = contract(INT);
    for raw in [
        b"1".as_slice(),
        b"{}",
        b"[[1]]",
        b"[{\"x\":1,\"x\":2}]",
        b"[null]",
        b"[\"1\"]",
        b"[true]",
        b"[01]",
        b"[+1]",
        b"[1e]",
        b"[1.0.0]",
        b"[1,]",
        b"[1 2]",
        b"[1] {}",
        b"[1",
        b"\xef\xbb\xbf[1]",
    ] {
        assert!(decode(&int, raw).is_err(), "accepted {:?}", raw);
    }
    let nested = format!("[{}0{}]", "[".repeat(10_000), "]".repeat(10_000));
    assert_eq!(
        decode(&int, nested.as_bytes()),
        Err(CodecError::ArgumentType {
            index: 0,
            expected: ScalarKind::Int,
        })
    );
    assert_eq!(
        decode(&int, b"[]"),
        Err(CodecError::MissingArgument { index: 0 })
    );
    assert_eq!(
        decode(&int, b"[1, 2]"),
        Err(CodecError::ExtraArgument { expected: 1 })
    );
}

#[test]
fn rejects_invalid_utf8_escape_and_trailing_data_without_leaking_payloads() {
    let text = contract(TEXT);
    for raw in [
        b"[\"\xff\"]".as_slice(),
        br#"["\uD800"]"#,
        br#"["\q"]"#,
        br#"["fixture secret"] false"#,
        b"[\"unterminated",
    ] {
        let error = decode(&text, raw).unwrap_err();
        assert!(!format!("{error:?}").contains("fixture secret"));
    }
}

#[test]
fn request_and_parameter_limits_apply_before_parsing_and_cannot_be_raised() {
    let int = contract(INT);
    let limits = RuntimeLimits::default();
    let codec = CodecLimits {
        max_request_bytes: 3,
        ..CodecLimits::default()
    };
    assert_eq!(
        decode_arguments(&int, b"[1]", codec, limits, &control()),
        Ok(vec![ScalarValue::Int(1)])
    );
    assert_eq!(
        decode_arguments(&int, b"[1] ", codec, limits, &control()),
        Err(CodecError::RequestLimit { limit: 3 })
    );
    assert_eq!(
        decode_arguments(
            &int,
            &vec![b' '; 64 * 1024 + 1],
            CodecLimits {
                max_request_bytes: usize::MAX,
                ..codec
            },
            limits,
            &control(),
        ),
        Err(CodecError::RequestLimit { limit: 64 * 1024 })
    );
    assert_eq!(
        decode_arguments(
            &contract(PAIR),
            b"not json",
            CodecLimits {
                max_arguments: 1,
                ..CodecLimits::default()
            },
            limits,
            &control(),
        ),
        Err(CodecError::ParameterLimit { limit: 1 })
    );
}

#[test]
fn decoded_utf8_budget_is_separate_from_encoded_body() {
    let pair = contract(PAIR);
    let limits = RuntimeLimits {
        max_text_bytes: 4,
        max_total_text_bytes: 5,
        ..RuntimeLimits::default()
    };
    let codec = CodecLimits::default();
    assert_eq!(
        decode_arguments(&pair, br#"["\uD83E\uDDEA","a"]"#, codec, limits, &control()),
        Ok(vec![
            ScalarValue::Text("🧪".into()),
            ScalarValue::Text("a".into())
        ])
    );
    assert_eq!(
        decode_arguments(&pair, br#"["\uD83E\uDDEAa",""]"#, codec, limits, &control()),
        Err(CodecError::ArgumentTextLimit { index: 0, limit: 4 })
    );
    assert_eq!(
        decode_arguments(
            &pair,
            br#"["\u00e9\u00e9","\u00e9"]"#,
            codec,
            limits,
            &control()
        ),
        Err(CodecError::TotalArgumentTextLimit { index: 1, limit: 5 })
    );
    let zero = RuntimeLimits {
        max_text_bytes: 0,
        max_total_text_bytes: 0,
        ..limits
    };
    assert_eq!(
        decode_arguments(&pair, br#"["",""]"#, codec, zero, &control()),
        Ok(vec![
            ScalarValue::Text(String::new()),
            ScalarValue::Text(String::new())
        ])
    );
}

#[test]
fn unit_and_boolean_are_encoded_without_new_language_types() {
    let unit = contract(UNIT);
    assert_eq!(decode(&unit, b" [ ] "), Ok(vec![]));
    assert_eq!(
        decode(&unit, b"[null]"),
        Err(CodecError::ExtraArgument { expected: 0 })
    );
    assert_eq!(encode(&unit, ScalarReturn::Unit), Ok(b"null".to_vec()));
    let boolean = contract("fn flag(bool n) -> bool:\n    n");
    assert_eq!(
        decode(&boolean, b"[false]"),
        Ok(vec![ScalarValue::Bool(false)])
    );
    assert_eq!(
        encode(&boolean, ScalarReturn::Scalar(ScalarValue::Bool(true))),
        Ok(b"true".to_vec())
    );
    assert_eq!(
        encode(&unit, ScalarReturn::Scalar(ScalarValue::Bool(true))),
        Err(CodecError::ReturnType {
            expected: ReturnKind::Unit,
            actual: ReturnKind::Scalar(ScalarKind::Bool),
        })
    );
}

#[test]
fn output_limits_include_quotes_and_escapes_and_never_return_partial_bytes() {
    let text = contract(TEXT);
    let value = ScalarReturn::Scalar(ScalarValue::Text("\n".into()));
    let limits = RuntimeLimits::default();
    let codec = CodecLimits {
        max_response_bytes: 4,
        ..CodecLimits::default()
    };
    assert_eq!(
        encode_return(&text, &value, codec, limits, &control()),
        Ok(br#""\n""#.to_vec())
    );
    assert_eq!(
        encode_return(
            &text,
            &value,
            CodecLimits {
                max_response_bytes: 3,
                ..codec
            },
            limits,
            &control()
        ),
        Err(CodecError::ResponseLimit { limit: 3 })
    );
    let value = ScalarReturn::Scalar(ScalarValue::Text("x".repeat(256 * 1024)));
    assert_eq!(
        encode_return(
            &text,
            &value,
            CodecLimits {
                max_response_bytes: usize::MAX,
                ..codec
            },
            limits,
            &control()
        ),
        Err(CodecError::ResponseLimit { limit: 256 * 1024 })
    );
    assert_eq!(
        encode_return(
            &text,
            &ScalarReturn::Scalar(ScalarValue::Text("🧪".into())),
            CodecLimits::default(),
            RuntimeLimits {
                max_total_text_bytes: 3,
                ..limits
            },
            &control(),
        ),
        Err(CodecError::ReturnTextLimit { limit: 3 })
    );
}

#[test]
fn already_cancelled_or_expired_codec_cannot_return_data() {
    let int = contract(INT);
    let token = CancellationToken::new();
    token.cancel();
    for (control, exit) in [
        (
            InvocationControl::new(token, Instant::now()),
            ControlExit::Cancelled,
        ),
        (
            InvocationControl::new(CancellationToken::new(), Instant::now()),
            ControlExit::DeadlineExceeded,
        ),
    ] {
        assert_eq!(
            decode_arguments(
                &int,
                b"[1]",
                CodecLimits::default(),
                RuntimeLimits::default(),
                &control
            ),
            Err(CodecError::Control(exit))
        );
        assert_eq!(
            encode_return(
                &int,
                &ScalarReturn::Scalar(ScalarValue::Int(1)),
                CodecLimits::default(),
                RuntimeLimits::default(),
                &control,
            ),
            Err(CodecError::Control(exit))
        );
    }
    assert_eq!(decode(&int, b"[1]"), Ok(vec![ScalarValue::Int(1)]));
}

#[test]
fn fixture_decode_invoke_encode_preserves_checked_bundle_and_typed_outcome() {
    let program = checked("fn multiply(int a, int b) -> int:\n    a * b\nshow 99");
    let root = &program.functions()[0];
    let bundle = PureBundle::new(&program, &[root]).unwrap();
    let entry = bundle.entrypoint(root).unwrap();
    let deadline = Instant::now() + Duration::from_secs(60);
    let token = CancellationToken::new();
    let codec_control = InvocationControl::new(token.clone(), deadline);
    let limits = RuntimeLimits::default();
    let codec = CodecLimits::default();
    let arguments =
        decode_arguments(entry.contract(), b"[6,7]", codec, limits, &codec_control).unwrap();
    let report = bundle.invoke_controlled_report(
        &entry,
        arguments,
        limits,
        InvocationControl::new(token.clone(), deadline),
    );
    let result = report.outcome.unwrap();
    assert!(report.usage.is_some());
    assert_eq!(
        encode_return(entry.contract(), &result, codec, limits, &codec_control),
        Ok(b"42".to_vec())
    );
    let other = PureBundle::new(&program, &[root]).unwrap();
    assert_eq!(
        other.invoke_controlled(
            &entry,
            vec![ScalarValue::Int(6), ScalarValue::Int(7)],
            limits,
            InvocationControl::new(token, deadline),
        ),
        Err(InvokeError::ForeignEntrypoint)
    );
}
