use crate::diag::{Diagnostic, DiagnosticCode};
use crate::source::{SourceFile, Span};
use crate::token::{Token, TokenKind};

const MAX_TOKENS: usize = 200_000;

pub fn lex(source: &SourceFile) -> Result<Vec<Token>, Diagnostic> {
    let text = source.text();

    let mut tokens = Vec::new();
    let mut cursor = 0;

    while let Some(character) = text.get(cursor..).and_then(|rest| rest.chars().next()) {
        let start = cursor;

        cursor += character.len_utf8();

        let kind = match character {
            '\u{feff}' if start == 0 => continue,

            ' ' | '\t' => continue,

            '\n' => TokenKind::Newline,

            '\r' if text.as_bytes().get(cursor) == Some(&b'\n') => {
                cursor += 1;
                TokenKind::Newline
            }

            '#' => {
                while let Some(character) = text.get(cursor..).and_then(|rest| rest.chars().next())
                {
                    if character == '\n' || character == '\r' {
                        break;
                    }

                    cursor += character.len_utf8();
                }

                continue;
            }

            '"' => {
                scan_string(source, start, &mut cursor)?;

                TokenKind::Text
            }

            '=' if text.as_bytes().get(cursor) == Some(&b'=') => {
                cursor += 1;
                TokenKind::EqualEqual
            }

            '!' if text.as_bytes().get(cursor) == Some(&b'=') => {
                cursor += 1;
                TokenKind::NotEqual
            }

            '<' if text.as_bytes().get(cursor) == Some(&b'=') => {
                cursor += 1;
                TokenKind::LessEqual
            }

            '>' if text.as_bytes().get(cursor) == Some(&b'=') => {
                cursor += 1;
                TokenKind::GreaterEqual
            }

            '=' => TokenKind::Assign,
            '<' => TokenKind::Less,
            '>' => TokenKind::Greater,
            '+' => TokenKind::Plus,
            '-' => TokenKind::Minus,
            '*' => TokenKind::Star,
            '/' => TokenKind::Slash,
            '%' => TokenKind::Percent,
            '(' => TokenKind::LeftParen,
            ')' => TokenKind::RightParen,
            ';' => TokenKind::Semicolon,
            ',' => TokenKind::Comma,

            '0'..='9' => {
                while text.as_bytes().get(cursor).is_some_and(u8::is_ascii_digit) {
                    cursor += 1;
                }

                TokenKind::Integer
            }

            'a'..='z' | 'A'..='Z' | '_' => {
                while text
                    .as_bytes()
                    .get(cursor)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                {
                    cursor += 1;
                }

                match text.get(start..cursor) {
                    Some("true") => TokenKind::True,
                    Some("false") => TokenKind::False,
                    _ => TokenKind::Identifier,
                }
            }

            _ => {
                return Err(Diagnostic::error(
                    DiagnosticCode::InvalidCharacter,
                    format!("invalid character: {character:?}"),
                    Some(checked_span(source, start, cursor)?),
                ));
            }
        };

        let span = checked_span(source, start, cursor)?;

        if tokens.len() >= MAX_TOKENS - 1 {
            return Err(Diagnostic::error(
                DiagnosticCode::TokenLimit,
                "token limit exceeded",
                Some(span),
            ));
        }

        tokens.push(Token { kind, span });
    }

    tokens.push(Token {
        kind: TokenKind::Eof,
        span: checked_span(source, cursor, cursor)?,
    });

    Ok(tokens)
}

fn scan_string(source: &SourceFile, start: usize, cursor: &mut usize) -> Result<(), Diagnostic> {
    let text = source.text();

    while let Some(character) = text.get(*cursor..).and_then(|rest| rest.chars().next()) {
        if character == '\n' || character == '\r' {
            break;
        }

        let character_start = *cursor;

        *cursor += character.len_utf8();

        match character {
            '"' => return Ok(()),

            '\\' => {
                let Some(escaped) = text.get(*cursor..).and_then(|rest| rest.chars().next()) else {
                    break;
                };

                if escaped == '\n' || escaped == '\r' {
                    break;
                }

                *cursor += escaped.len_utf8();

                if !matches!(escaped, '"' | '\\' | 'n' | 'r' | 't') {
                    return Err(Diagnostic::error(
                        DiagnosticCode::InvalidCharacter,
                        "invalid string escape",
                        Some(checked_span(source, character_start, *cursor)?),
                    ));
                }
            }

            _ => {}
        }
    }

    Err(Diagnostic::error(
        DiagnosticCode::UnterminatedString,
        "unterminated string",
        Some(checked_span(source, start, *cursor)?),
    ))
}

fn checked_span(source: &SourceFile, start: usize, end: usize) -> Result<Span, Diagnostic> {
    source
        .span(start, end)
        .ok_or_else(|| Diagnostic::error(DiagnosticCode::InternalError, "invalid token span", None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::FileId;

    fn create_source(text: &str) -> SourceFile {
        SourceFile::from_bytes(
            FileId::new(1),
            "test.abs".to_string(),
            text.as_bytes().to_vec(),
        )
        .expect("valid source")
    }

    #[test]
    fn tokenizes_arithmetic_binding() {
        let source = create_source("total = 10 + 5");

        let tokens = lex(&source).unwrap();

        let kinds: Vec<TokenKind> = tokens.iter().map(|token| token.kind).collect();

        assert_eq!(
            kinds,
            vec![
                TokenKind::Identifier,
                TokenKind::Assign,
                TokenKind::Integer,
                TokenKind::Plus,
                TokenKind::Integer,
                TokenKind::Eof,
            ]
        );

        assert_eq!(source.slice(tokens[0].span), Some("total"));

        assert_eq!(source.slice(tokens[2].span), Some("10"));
    }

    #[test]
    fn recognizes_show_as_identifier() {
        let source = create_source("show total");

        let tokens = lex(&source).unwrap();

        assert_eq!(tokens[0].kind, TokenKind::Identifier);
        assert_eq!(tokens[1].kind, TokenKind::Identifier);
        assert_eq!(tokens[2].kind, TokenKind::Eof);
    }

    #[test]
    fn preserves_bom_and_crlf_offsets() {
        let source = create_source("\u{feff}a\r\nb");

        let tokens = lex(&source).unwrap();

        assert_eq!(tokens[0].span.start_byte(), 3);
        assert_eq!(tokens[1].kind, TokenKind::Newline);
        assert_eq!(source.slice(tokens[1].span), Some("\r\n"));
        assert_eq!(tokens[2].span.start_byte(), 6);
    }

    #[test]
    fn reports_invalid_character() {
        let source = create_source("a @ 2");

        let error = lex(&source).unwrap_err();

        assert_eq!(error.code, DiagnosticCode::InvalidCharacter);

        assert_eq!(source.slice(error.primary_span.unwrap()), Some("@"));
    }

    #[test]
    fn tokenizes_text_with_escapes() {
        let text = r#""Olá \"Gabriel\" \\ \n \r \t""#;

        let source = create_source(text);
        let tokens = lex(&source).unwrap();

        assert_eq!(tokens[0].kind, TokenKind::Text);
        assert_eq!(source.slice(tokens[0].span), Some(text));
    }

    #[test]
    fn rejects_invalid_escape() {
        let source = create_source(r#""oi\q""#);

        let error = lex(&source).unwrap_err();

        assert_eq!(error.code, DiagnosticCode::InvalidCharacter);
        assert_eq!(source.slice(error.primary_span.unwrap()), Some("\\q"));
    }

    #[test]
    fn rejects_unterminated_strings() {
        for text in ["\"abc", "\"abc\n", "\"abc\\"] {
            let source = create_source(text);

            let error = lex(&source).unwrap_err();

            assert_eq!(error.code, DiagnosticCode::UnterminatedString);
        }
    }

    #[test]
    fn recognizes_booleans_and_comparisons() {
        let source = create_source("true false true_value == != < <= > >=");

        let tokens = lex(&source).unwrap();

        let kinds: Vec<_> = tokens.iter().map(|token| token.kind).collect();

        assert_eq!(
            kinds,
            vec![
                TokenKind::True,
                TokenKind::False,
                TokenKind::Identifier,
                TokenKind::EqualEqual,
                TokenKind::NotEqual,
                TokenKind::Less,
                TokenKind::LessEqual,
                TokenKind::Greater,
                TokenKind::GreaterEqual,
                TokenKind::Eof,
            ]
        );
    }

    #[test]
    fn preserves_newline_after_comment() {
        let source = create_source("a # comentário\r\nb");

        let tokens = lex(&source).unwrap();

        assert_eq!(tokens.len(), 4);
        assert_eq!(tokens[1].kind, TokenKind::Newline);
        assert_eq!(source.slice(tokens[1].span), Some("\r\n"));
        assert_eq!(source.slice(tokens[2].span), Some("b"));
    }

    #[test]
    fn tokenizes_hello_source() {
        let text = include_str!("../../../examples/core/hello.abs");

        let source = create_source(text);
        let tokens = lex(&source).unwrap();

        assert!(tokens.iter().any(|token| { token.kind == TokenKind::Text }));

        assert_eq!(tokens.last().unwrap().kind, TokenKind::Eof);
    }

    #[test]
    fn enforces_token_limit() {
        let valid = create_source(&"+".repeat(MAX_TOKENS - 1));

        assert_eq!(lex(&valid).unwrap().len(), MAX_TOKENS);

        let invalid = create_source(&"+".repeat(MAX_TOKENS));

        let error = lex(&invalid).unwrap_err();

        assert_eq!(error.code, DiagnosticCode::TokenLimit);
    }
}
