use crate::diag::{Diagnostic, DiagnosticCode};
use crate::source::{SourceFile, Span};
use crate::token::{Token, TokenKind};

const MAX_TOKENS: usize = 200_000;
const INDENT_WIDTH: usize = 4;
const MAX_BLOCK_DEPTH: usize = 128;

pub fn lex(source: &SourceFile) -> Result<Vec<Token>, Diagnostic> {
    let text = source.text();

    let mut tokens = Vec::new();
    let mut cursor = if text.starts_with('\u{feff}') { 3 } else { 0 };
    let mut at_line_start = true;
    let mut indent_level = 0;
    let mut group_depth: usize = 0;

    loop {
        if at_line_start {
            scan_line_indentation(
                source,
                &mut cursor,
                &mut indent_level,
                group_depth,
                &mut tokens,
            )?;
            at_line_start = false;
        }

        let Some(character) = text.get(cursor..).and_then(|rest| rest.chars().next()) else {
            break;
        };
        let start = cursor;

        cursor += character.len_utf8();

        let kind = match character {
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
            '-' if text.as_bytes().get(cursor) == Some(&b'>') => {
                cursor += 1;
                TokenKind::Arrow
            }
            '-' => TokenKind::Minus,
            '*' => TokenKind::Star,
            '/' => TokenKind::Slash,
            '%' => TokenKind::Percent,
            '(' => {
                group_depth += 1;
                TokenKind::LeftParen
            }
            ')' => {
                // The parser diagnoses unmatched closing parentheses.
                group_depth = group_depth.saturating_sub(1);
                TokenKind::RightParen
            }
            '[' => {
                group_depth += 1;
                TokenKind::LeftBracket
            }
            ']' => {
                group_depth = group_depth.saturating_sub(1);
                TokenKind::RightBracket
            }
            ':' => TokenKind::Colon,
            ';' => TokenKind::Semicolon,
            ',' => TokenKind::Comma,
            // A dot outside a decimal is currently lexical punctuation only
            // between contiguous identifiers. The parser restricts its use.
            '.' if tokens.last().is_some_and(|token| {
                matches!(
                    token.kind,
                    TokenKind::Identifier | TokenKind::RightBracket | TokenKind::RightParen
                ) && token.span.end_byte() == start
            }) && text
                .as_bytes()
                .get(cursor)
                .is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_') =>
            {
                TokenKind::Dot
            }

            '0'..='9' => {
                while text.as_bytes().get(cursor).is_some_and(u8::is_ascii_digit) {
                    cursor += 1;
                }

                // Decimal point belongs to this literal only when it
                // has at least one ASCII digit on both sides. No exponent
                // or locale-dependent separators in this first slice.
                if text.as_bytes().get(cursor) == Some(&b'.')
                    && text
                        .as_bytes()
                        .get(cursor + 1)
                        .is_some_and(u8::is_ascii_digit)
                {
                    cursor += 1;
                    while text.as_bytes().get(cursor).is_some_and(u8::is_ascii_digit) {
                        cursor += 1;
                    }
                    TokenKind::Float
                } else {
                    TokenKind::Integer
                }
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
                    Some("if") => TokenKind::If,
                    Some("else") => TokenKind::Else,
                    Some("for") => TokenKind::For,
                    Some("in") => TokenKind::In,
                    Some("and") => TokenKind::And,
                    Some("or") => TokenKind::Or,
                    Some("not") => TokenKind::Not,
                    Some("fn") => TokenKind::Fn,
                    Some("return") => TokenKind::Return,
                    Some("ask") => TokenKind::Ask,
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
        push_token(&mut tokens, kind, span)?;

        if kind == TokenKind::Newline {
            at_line_start = true;
        }
    }

    let eof_span = checked_span(source, cursor, cursor)?;
    while indent_level > 0 {
        push_token(&mut tokens, TokenKind::Dedent, eof_span)?;
        indent_level -= 1;
    }

    tokens.push(Token {
        kind: TokenKind::Eof,
        span: eof_span,
    });

    Ok(tokens)
}

// Structural indentation is examined only at the beginning of a physical
// line outside parentheses and brackets. Blank lines and comments never change the layout.
fn scan_line_indentation(
    source: &SourceFile,
    cursor: &mut usize,
    level: &mut usize,
    group_depth: usize,
    tokens: &mut Vec<Token>,
) -> Result<(), Diagnostic> {
    let bytes = source.text().as_bytes();
    let start = *cursor;
    let mut first_tab = None;

    while let Some(byte) = bytes.get(*cursor).copied() {
        match byte {
            b' ' => {}
            b'\t' => {
                if first_tab.is_none() {
                    first_tab = Some(*cursor);
                }
            }
            _ => break,
        }
        *cursor += 1;
    }

    let next = bytes.get(*cursor).copied();
    let blank_or_comment = matches!(next, None | Some(b'\n' | b'#'))
        || (next == Some(b'\r') && bytes.get(*cursor + 1) == Some(&b'\n'));

    if group_depth > 0 || blank_or_comment {
        return Ok(());
    }

    if let Some(tab) = first_tab {
        return Err(Diagnostic::error(
            DiagnosticCode::InvalidIndentation,
            "tabs are not allowed in structural indentation; use spaces",
            Some(checked_span(source, tab, tab + 1)?),
        ));
    }

    let width = *cursor - start;
    if !width.is_multiple_of(INDENT_WIDTH) {
        return Err(Diagnostic::error(
            DiagnosticCode::InvalidIndentation,
            "indentation must use four spaces per level",
            Some(checked_span(source, start, *cursor)?),
        ));
    }

    let next_level = width / INDENT_WIDTH;
    if next_level > MAX_BLOCK_DEPTH {
        return Err(Diagnostic::error(
            DiagnosticCode::InvalidIndentation,
            "block nesting limit exceeded",
            Some(checked_span(source, start, *cursor)?),
        ));
    }

    if next_level > *level {
        if next_level != *level + 1 {
            return Err(Diagnostic::error(
                DiagnosticCode::InvalidIndentation,
                "indentation may increase by only one level",
                Some(checked_span(source, start, *cursor)?),
            ));
        }
        let span = checked_span(source, start, *cursor)?;
        push_token(tokens, TokenKind::Indent, span)?;
        *level = next_level;
    } else if next_level < *level {
        // A dedent has no source characters. Anchor it at the next token.
        let span = checked_span(source, *cursor, *cursor)?;
        while *level > next_level {
            push_token(tokens, TokenKind::Dedent, span)?;
            *level -= 1;
        }
    }

    Ok(())
}

fn push_token(tokens: &mut Vec<Token>, kind: TokenKind, span: Span) -> Result<(), Diagnostic> {
    // Reserve a token for EOF, including when emitting virtual layout tokens.
    if tokens.len() >= MAX_TOKENS - 1 {
        return Err(Diagnostic::error(
            DiagnosticCode::TokenLimit,
            "token limit exceeded",
            Some(span),
        ));
    }
    tokens.push(Token { kind, span });
    Ok(())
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

    #[test]
    fn emits_nested_layout_and_colons() {
        use TokenKind::*;
        let source = create_source("if true:\n    if false:\n        show 1\nshow 2");
        let tokens = lex(&source).unwrap();
        let kinds: Vec<_> = tokens.iter().map(|token| token.kind).collect();
        assert_eq!(
            kinds,
            vec![
                If, True, Colon, Newline, Indent, If, False, Colon, Newline, Indent, Identifier,
                Integer, Newline, Dedent, Dedent, Identifier, Integer, Eof,
            ]
        );
        assert_eq!(source.slice(tokens[4].span), Some("    "));
        assert_eq!(source.slice(tokens[9].span), Some("        "));
        let final_show = tokens[15].span.start_byte();
        for token in &tokens[13..15] {
            assert_eq!(token.span.start_byte(), final_show);
            assert_eq!(source.slice(token.span), Some(""));
        }
    }

    #[test]
    fn closes_blocks_at_eof() {
        use TokenKind::*;
        for text in ["if true:\n    show 1", "if true:\n    show 1\n"] {
            let source = create_source(text);
            let tokens = lex(&source).unwrap();
            let tail = &tokens[tokens.len() - 2..];
            assert_eq!(tail[0].kind, Dedent);
            assert_eq!(tail[1].kind, Eof);
            assert_eq!(tail[0].span, tail[1].span);
            assert_eq!(source.slice(tail[0].span), Some(""));
        }
    }

    #[test]
    fn blank_lines_and_comments_do_not_change_layout() {
        use TokenKind::*;
        let source = create_source(
            "if true:\n    show 1\n\t# comment\n        \n    # inner\n    show 2\nshow 3",
        );
        let tokens = lex(&source).unwrap();
        let layout: Vec<_> = tokens
            .iter()
            .filter(|token| matches!(token.kind, Indent | Dedent))
            .map(|token| token.kind)
            .collect();
        assert_eq!(layout, vec![Indent, Dedent]);
        assert_eq!(
            tokens.iter().filter(|token| token.kind == Newline).count(),
            6
        );
    }

    #[test]
    fn ignores_alignment_inside_parentheses() {
        use TokenKind::*;
        let source = create_source("if true:\n    show (\n\t(1 +\n  2)\n)\n    show 3\nshow 4");
        let tokens = lex(&source).unwrap();
        let layout: Vec<_> = tokens
            .iter()
            .filter(|token| matches!(token.kind, Indent | Dedent))
            .map(|token| token.kind)
            .collect();
        assert_eq!(layout, vec![Indent, Dedent]);
        assert_eq!(
            tokens.iter().filter(|token| token.kind == Newline).count(),
            6
        );
    }

    #[test]
    fn rejects_indentation_tabs_and_reports_tab_span() {
        let source = create_source("if true:\n  \tshow 1");
        let error = lex(&source).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::InvalidIndentation);
        assert_eq!(source.slice(error.primary_span.unwrap()), Some("\t"));
    }

    #[test]
    fn rejects_partial_indentation_and_skipped_levels() {
        for text in [
            "if true:\n  show 1",
            "if true:\n        show 1",
            "if true:\n    if true:\n        show 1\n      show 2",
        ] {
            let source = create_source(text);
            let error = lex(&source).unwrap_err();
            assert_eq!(error.code, DiagnosticCode::InvalidIndentation);
        }
    }

    #[test]
    fn preserves_layout_offsets_with_bom_and_crlf() {
        let source = create_source("\u{feff}if true:\r\n    show 1\r\nshow 2");
        let tokens = lex(&source).unwrap();
        assert_eq!(tokens[0].span.start_byte(), 3);
        assert_eq!(tokens[3].kind, TokenKind::Newline);
        assert_eq!(source.slice(tokens[3].span), Some("\r\n"));
        assert_eq!(tokens[4].kind, TokenKind::Indent);
        assert_eq!(tokens[4].span.start_byte(), 13);
        assert_eq!(source.slice(tokens[4].span), Some("    "));
        assert_eq!(tokens[8].kind, TokenKind::Dedent);
        assert_eq!(tokens[8].span.start_byte(), tokens[9].span.start_byte());
    }

    #[test]
    fn allows_whitespace_only_lines_and_eof() {
        let source = create_source(" \t\r\n  # comment\n    ");
        let tokens = lex(&source).unwrap();
        let kinds: Vec<_> = tokens.iter().map(|token| token.kind).collect();
        assert_eq!(
            kinds,
            vec![TokenKind::Newline, TokenKind::Newline, TokenKind::Eof]
        );
    }

    #[test]
    fn enforces_block_nesting_limit() {
        let mut text = String::new();
        for level in 1..=MAX_BLOCK_DEPTH {
            text.push_str(&" ".repeat(level * INDENT_WIDTH));
            text.push_str("a\n");
        }
        let source = create_source(&text);
        let tokens = lex(&source).unwrap();
        assert_eq!(
            tokens
                .iter()
                .filter(|token| token.kind == TokenKind::Indent)
                .count(),
            MAX_BLOCK_DEPTH
        );
        text.push_str(&" ".repeat((MAX_BLOCK_DEPTH + 1) * INDENT_WIDTH));
        text.push('a');
        let error = lex(&create_source(&text)).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::InvalidIndentation);
    }

    #[test]
    fn counts_virtual_layout_tokens_towards_token_limit() {
        let valid = create_source(&format!("    {}", "+".repeat(MAX_TOKENS - 3)));
        assert_eq!(lex(&valid).unwrap().len(), MAX_TOKENS);
        let invalid = create_source(&format!("    {}", "+".repeat(MAX_TOKENS - 2)));
        assert_eq!(lex(&invalid).unwrap_err().code, DiagnosticCode::TokenLimit);
    }

    #[test]
    fn recognizes_conditional_keywords() {
        let source = create_source("if else else if if_value else_value");

        let tokens = lex(&source).unwrap();

        let kinds: Vec<_> = tokens.iter().map(|token| token.kind).collect();

        assert_eq!(
            kinds,
            vec![
                TokenKind::If,
                TokenKind::Else,
                TokenKind::Else,
                TokenKind::If,
                TokenKind::Identifier,
                TokenKind::Identifier,
                TokenKind::Eof,
            ]
        );
    }

    #[test]
    fn recognizes_logical_keywords_without_reserving_prefixes() {
        let source = create_source("and or not and_value order notice AND OR NOT");
        let tokens = lex(&source).unwrap();
        let kinds: Vec<_> = tokens.iter().map(|token| token.kind).collect();

        assert_eq!(
            kinds,
            vec![
                TokenKind::And,
                TokenKind::Or,
                TokenKind::Not,
                TokenKind::Identifier,
                TokenKind::Identifier,
                TokenKind::Identifier,
                TokenKind::Identifier,
                TokenKind::Identifier,
                TokenKind::Identifier,
                TokenKind::Eof,
            ]
        );

        assert_eq!(source.slice(tokens[0].span), Some("and"));
        assert_eq!(source.slice(tokens[1].span), Some("or"));
        assert_eq!(source.slice(tokens[2].span), Some("not"));
    }

    #[test]
    fn tokenizes_multiline_list_without_layout_tokens() {
        let source = create_source("int numeros = [\n   1,\n   2\n]");
        let tokens = lex(&source).unwrap();
        let kinds: Vec<_> = tokens.iter().map(|token| token.kind).collect();

        assert_eq!(
            kinds,
            vec![
                TokenKind::Identifier,
                TokenKind::Identifier,
                TokenKind::Assign,
                TokenKind::LeftBracket,
                TokenKind::Newline,
                TokenKind::Integer,
                TokenKind::Comma,
                TokenKind::Newline,
                TokenKind::Integer,
                TokenKind::Newline,
                TokenKind::RightBracket,
                TokenKind::Eof,
            ]
        );
        assert_eq!(source.slice(tokens[3].span), Some("["));
        assert_eq!(source.slice(tokens[10].span), Some("]"));
    }

    #[test]
    fn recognizes_iteration_keywords_only_as_whole_words() {
        let source = create_source("for n in numeros forma inicio len");
        let tokens = lex(&source).unwrap();
        let kinds: Vec<_> = tokens.iter().map(|token| token.kind).collect();
        assert_eq!(
            kinds,
            vec![
                TokenKind::For,
                TokenKind::Identifier,
                TokenKind::In,
                TokenKind::Identifier,
                TokenKind::Identifier,
                TokenKind::Identifier,
                TokenKind::Identifier,
                TokenKind::Eof,
            ]
        );
    }

    #[test]
    fn tokenizes_function_headers_and_preserves_arrow_span() {
        let source = create_source("fn multiplicar(int a, int b) -> int:\n    a * b");
        let tokens = lex(&source).unwrap();
        let kinds: Vec<_> = tokens.iter().map(|token| token.kind).collect();
        assert_eq!(
            kinds,
            vec![
                TokenKind::Fn,
                TokenKind::Identifier,
                TokenKind::LeftParen,
                TokenKind::Identifier,
                TokenKind::Identifier,
                TokenKind::Comma,
                TokenKind::Identifier,
                TokenKind::Identifier,
                TokenKind::RightParen,
                TokenKind::Arrow,
                TokenKind::Identifier,
                TokenKind::Colon,
                TokenKind::Newline,
                TokenKind::Indent,
                TokenKind::Identifier,
                TokenKind::Star,
                TokenKind::Identifier,
                TokenKind::Dedent,
                TokenKind::Eof,
            ]
        );
        assert_eq!(source.slice(tokens[9].span), Some("->"));
    }

    #[test]
    fn recognizes_function_keywords_without_reserving_prefixes() {
        let source = create_source("fn return fnx returns a-b a - > b");
        let tokens = lex(&source).unwrap();
        assert_eq!(
            tokens.iter().map(|token| token.kind).collect::<Vec<_>>(),
            vec![
                TokenKind::Fn,
                TokenKind::Return,
                TokenKind::Identifier,
                TokenKind::Identifier,
                TokenKind::Identifier,
                TokenKind::Minus,
                TokenKind::Identifier,
                TokenKind::Identifier,
                TokenKind::Minus,
                TokenKind::Greater,
                TokenKind::Identifier,
                TokenKind::Eof,
            ]
        );
    }

    #[test]
    fn tokenizes_float_literals_and_preserves_decimal_spans() {
        let source = create_source("\u{feff}x = -12.50 + 0.25\r\nshow 2");
        let tokens = lex(&source).unwrap();
        let kinds = tokens.iter().map(|token| token.kind).collect::<Vec<_>>();
        assert_eq!(
            kinds,
            vec![
                TokenKind::Identifier,
                TokenKind::Assign,
                TokenKind::Minus,
                TokenKind::Float,
                TokenKind::Plus,
                TokenKind::Float,
                TokenKind::Newline,
                TokenKind::Identifier,
                TokenKind::Integer,
                TokenKind::Eof,
            ]
        );
        assert_eq!(source.slice(tokens[3].span), Some("12.50"));
        assert_eq!(source.slice(tokens[5].span), Some("0.25"));
        assert_eq!(tokens[3].span.start_byte(), 8);
        assert_eq!(tokens[3].span.end_byte(), 13);
    }

    #[test]
    fn rejects_decimal_points_without_digits_on_both_sides() {
        for text in ["show .5", "show 1.", "show 1.2.3", "show 1..2"] {
            let error = lex(&create_source(text)).unwrap_err();
            assert_eq!(error.code, DiagnosticCode::InvalidCharacter, "{text}");
            assert!(error.primary_span.is_some());
        }
    }

    #[test]
    fn keeps_float_as_contextual_identifier_not_keyword() {
        let tokens = lex(&create_source("float medidas = [1.0]")).unwrap();
        assert_eq!(tokens[0].kind, TokenKind::Identifier);
        assert_eq!(tokens[4].kind, TokenKind::Float);
    }

    #[test]
    fn recognizes_ask_only_as_a_whole_keyword() {
        let source = create_source("ask nome\nask int age = \"Idade: \"\nasking = 1");
        let tokens = lex(&source).unwrap();
        assert_eq!(tokens[0].kind, TokenKind::Ask);
        assert_eq!(source.slice(tokens[0].span), Some("ask"));
        assert_eq!(tokens[3].kind, TokenKind::Ask);
        assert_eq!(tokens[4].kind, TokenKind::Identifier);
        assert_eq!(tokens[9].kind, TokenKind::Identifier);
        assert_eq!(source.slice(tokens[9].span), Some("asking"));
    }
}
