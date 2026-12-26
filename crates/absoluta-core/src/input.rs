use crate::diag::{Diagnostic, DiagnosticCode};
use crate::float::FiniteFloat;
use crate::source::Span;
use crate::syntax::ScalarType;
use crate::types::Type;
use crate::value::Value;

/// Host failures do not carry the entered data or other sensitive content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputError {
    Unavailable,
    /// A simulated read needs a value not supplied by the fixture.
    UnknownFixture,
    Io,
    TooLarge,
}

fn invalid(span: Span, message: impl Into<String>) -> Diagnostic {
    Diagnostic::error(DiagnosticCode::InvalidInput, message, Some(span))
}

fn digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

fn unsigned(text: &str) -> &str {
    text.strip_prefix('-')
        .or_else(|| text.strip_prefix('+'))
        .unwrap_or(text)
}

fn decimal(text: &str) -> bool {
    let text = unsigned(text);
    match text.split_once('.') {
        Some((whole, fraction)) => digits(whole) && digits(fraction),
        None => digits(text),
    }
}

/// Validate, do not evaluate, external input. The host removes only the
/// line ending; whitespace in stored Text is preserved.
pub(crate) fn parse_input(bytes: Vec<u8>, ty: ScalarType, span: Span) -> Result<Value, Diagnostic> {
    let text = String::from_utf8(bytes).map_err(|_| invalid(span, "input must be valid UTF-8"))?;

    // Reject control sequences before they can reach a terminal through
    // show/interpolation. Allow ordinary tab and Unicode text, but not
    // NUL, ESC, CR/LF inside a line, or directional formatting controls.
    if text.chars().any(|ch| {
        (ch.is_control() && ch != '\t')
            || matches!(ch, '\u{061c}' | '\u{200e}' | '\u{200f}'
                | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    }) {
        return Err(invalid(
            span,
            "input contains disallowed control characters",
        ));
    }

    if ty == ScalarType::Text {
        return Ok(Value::Text(text));
    }

    let trimmed = text.trim_matches([' ', '\t']);
    let value = match ty {
        ScalarType::Int if digits(unsigned(trimmed)) => trimmed.parse::<i64>().ok().map(Value::Int),
        ScalarType::Float if decimal(trimmed) => trimmed
            .parse::<f64>()
            .ok()
            .and_then(FiniteFloat::new)
            .map(Value::Float),
        ScalarType::Bool => match trimmed {
            "true" => Some(Value::Bool(true)),
            "false" => Some(Value::Bool(false)),
            _ => None,
        },
        _ => None,
    };
    value.ok_or_else(|| {
        invalid(
            span,
            format!("input is not a valid {}", Type::from_scalar(ty).as_str()),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FileId, SourceFile};

    fn span() -> Span {
        let source =
            SourceFile::from_bytes(FileId::new(1), "test.abs".into(), b"x".to_vec()).unwrap();
        source.span(0, 1).unwrap()
    }

    fn parse(text: &str, ty: ScalarType) -> Result<Value, Diagnostic> {
        parse_input(text.as_bytes().to_vec(), ty, span())
    }

    #[test]
    fn preserves_unicode_empty_text_whitespace_and_literal_code() {
        for text in [
            "",
            "  Olá, Gabriel!  ",
            "a\tb",
            "{nome}",
            "show \"não executar\"",
        ] {
            assert_eq!(
                parse(text, ScalarType::Text).unwrap(),
                Value::Text(text.into())
            );
        }
    }

    #[test]
    fn validates_integer_range_and_strict_numeric_grammar() {
        for (text, expected) in [
            ("-9223372036854775808", i64::MIN),
            ("9223372036854775807", i64::MAX),
            (" \t+42 ", 42),
            ("-0", 0),
        ] {
            assert_eq!(parse(text, ScalarType::Int).unwrap(), Value::Int(expected));
        }
        for invalid in [
            "",
            " ",
            "1.0",
            "1e2",
            "1,2",
            "1_000",
            "0x12",
            "9223372036854775808",
            "-9223372036854775809",
            "+",
            "--1",
            "١",
        ] {
            assert_eq!(
                parse(invalid, ScalarType::Int).unwrap_err().code,
                DiagnosticCode::InvalidInput
            );
        }
    }

    #[test]
    fn parses_finite_float_and_rejects_non_decimal_forms() {
        for (text, expected) in [("1.25", 1.25), (" 10 ", 10.0), ("+2.5", 2.5), ("-0.0", 0.0)] {
            assert_eq!(
                parse(text, ScalarType::Float).unwrap(),
                Value::Float(FiniteFloat::new(expected).unwrap())
            );
        }
        for invalid in [
            "",
            ".5",
            "1.",
            "1.2e3",
            "1,5",
            "NaN",
            "inf",
            "-Infinity",
            "1_000.0",
        ] {
            assert_eq!(
                parse(invalid, ScalarType::Float).unwrap_err().code,
                DiagnosticCode::InvalidInput
            );
        }
        let overflow = format!("{}.0", "9".repeat(309));
        assert_eq!(
            parse(&overflow, ScalarType::Float).unwrap_err().code,
            DiagnosticCode::InvalidInput
        );
    }

    #[test]
    fn parses_only_true_and_false_as_boolean_input() {
        for (text, expected) in [("true", true), (" false\t", false)] {
            assert_eq!(
                parse(text, ScalarType::Bool).unwrap(),
                Value::Bool(expected)
            );
        }
        for text in ["TRUE", "yes", "1", "0", "sim", ""] {
            assert_eq!(
                parse(text, ScalarType::Bool).unwrap_err().code,
                DiagnosticCode::InvalidInput
            );
        }
    }

    #[test]
    fn rejects_invalid_utf8_controls_and_bidi_without_echoing_input() {
        let error = parse_input(vec![0xff], ScalarType::Text, span()).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::InvalidInput);
        for text in [
            "secret\0",
            "secret\u{1b}[31m",
            "secret\r",
            "secret\n",
            "secret\u{9b}",
            "secret\u{202e}",
        ] {
            let error = parse(text, ScalarType::Text).unwrap_err();
            assert_eq!(error.code, DiagnosticCode::InvalidInput);
            assert!(!error.message.contains("secret"));
        }
    }
}
