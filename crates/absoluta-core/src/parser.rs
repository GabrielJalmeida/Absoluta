use crate::diag::{Diagnostic, DiagnosticCode};
use crate::lexer::lex;
use crate::source::{SourceFile, Span};
use crate::syntax::{BinaryOp, CallStyle, Expr, ExprKind, Program, Stmt, StmtKind, UnaryOp};
use crate::token::{Token, TokenKind};

const MAX_EXPR_DEPTH: usize = 128;

const MAX_PARSE_DIAGNOSTICS: usize = 32;

#[derive(Debug)]
pub struct ParseReport {
    pub program: Option<Program>,
    pub diagnostics: Vec<Diagnostic>,
    pub truncated: bool,
}

struct Parser<'a> {
    source: &'a SourceFile,
    tokens: &'a [Token],
    cursor: usize,
}

struct ParsedExpr {
    expr: Expr,
    depth: usize,
}

pub fn parse_expression(source: &SourceFile) -> Result<Expr, Diagnostic> {
    let tokens = lex(source)?;

    let mut parser = Parser {
        source,
        tokens: &tokens,
        cursor: 0,
    };

    parser.skip_newlines()?;

    let parsed = parser.expression(0, 0, false)?;

    parser.skip_newlines()?;

    let next = parser.peek()?;

    if next.kind != TokenKind::Eof {
        return Err(syntax_error("unexpected token after expression", next.span));
    }

    Ok(parsed.expr)
}

impl Parser<'_> {
    fn recover_statement(&mut self) -> Result<(), Diagnostic> {
        while !matches!(
            self.peek()?.kind,
            TokenKind::Newline | TokenKind::Semicolon | TokenKind::Eof
        ) {
            self.advance()?;
        }

        self.skip_separators()
    }

    fn statement_with_boundary(&mut self) -> Result<Stmt, Diagnostic> {
        let statement = self.statement()?;

        let next = self.peek()?;

        if !matches!(
            next.kind,
            TokenKind::Newline | TokenKind::Semicolon | TokenKind::Eof
        ) {
            return Err(syntax_error("expected statement separator", next.span));
        }

        Ok(statement)
    }

    fn recovering_program(&mut self) -> Result<ParseReport, Diagnostic> {
        let mut statements = Vec::new();
        let mut diagnostics = Vec::new();
        let mut truncated = false;

        self.skip_separators()?;

        while self.peek()?.kind != TokenKind::Eof {
            match self.statement_with_boundary() {
                Ok(statement) => {
                    statements.push(statement);
                    self.skip_separators()?;
                }

                Err(error) if error.code == DiagnosticCode::UnexpectedSyntax => {
                    diagnostics.push(error);

                    self.recover_statement()?;

                    if diagnostics.len() >= MAX_PARSE_DIAGNOSTICS {
                        truncated = self.peek()?.kind != TokenKind::Eof;
                        break;
                    }
                }

                Err(error) => return Err(error),
            }
        }

        let program = if diagnostics.is_empty() {
            Some(Program { statements })
        } else {
            None
        };

        Ok(ParseReport {
            program,
            diagnostics,
            truncated,
        })
    }

    fn regular_call(
        &mut self,
        callee_token: Token,
        nesting: usize,
    ) -> Result<ParsedExpr, Diagnostic> {
        let callee = self.token_text(callee_token)?;

        self.advance()?;
        self.skip_newlines()?;

        let mut args = Vec::new();
        let mut depth = 1;

        if self.peek()?.kind != TokenKind::RightParen {
            loop {
                let argument = self.expression(0, nesting + 1, true)?;

                depth = depth.max(argument.depth + 1);

                args.push(argument.expr);

                let next = self.peek()?;

                match next.kind {
                    TokenKind::Comma => {
                        self.advance()?;
                        self.skip_newlines()?;

                        if self.peek()?.kind == TokenKind::RightParen {
                            return Err(syntax_error(
                                "unexpected trailing comma",
                                self.peek()?.span,
                            ));
                        }
                    }

                    TokenKind::RightParen => break,

                    _ => {
                        return Err(syntax_error("expected ',' or ')'", next.span));
                    }
                }
            }
        }

        let closing = self.advance()?;

        let span = self.join_spans(callee_token.span, closing.span)?;

        make_expr(
            ExprKind::Call {
                callee,
                args,
                style: CallStyle::Regular,
            },
            span,
            depth,
        )
    }

    fn peek(&self) -> Result<Token, Diagnostic> {
        self.tokens.get(self.cursor).copied().ok_or_else(|| {
            Diagnostic::error(DiagnosticCode::InternalError, "invalid parser cursor", None)
        })
    }

    fn advance(&mut self) -> Result<Token, Diagnostic> {
        let token = self.peek()?;

        if token.kind != TokenKind::Eof {
            self.cursor += 1;
        }

        Ok(token)
    }

    fn skip_newlines(&mut self) -> Result<(), Diagnostic> {
        while self.peek()?.kind == TokenKind::Newline {
            self.advance()?;
        }

        Ok(())
    }

    fn expression(
        &mut self,
        min_power: u8,
        nesting: usize,
        inside_group: bool,
    ) -> Result<ParsedExpr, Diagnostic> {
        if nesting >= MAX_EXPR_DEPTH {
            return Err(syntax_error(
                "expression nesting limit exceeded",
                self.peek()?.span,
            ));
        }

        if inside_group {
            self.skip_newlines()?;
        }

        let token = self.peek()?;

        if matches!(
            token.kind,
            TokenKind::Newline | TokenKind::Semicolon | TokenKind::Eof
        ) {
            return Err(syntax_error("expected expression", token.span));
        }

        self.advance()?;

        let mut left = match token.kind {
            TokenKind::Identifier => {
                if inside_group {
                    self.skip_newlines()?;
                }

                if self.peek()?.kind == TokenKind::LeftParen {
                    self.regular_call(token, nesting)?
                } else {
                    self.atom(token)?
                }
            }

            kind if is_atom(kind) => self.atom(token)?,

            TokenKind::Minus => {
                let operand = self.expression(9, nesting + 1, inside_group)?;

                let span = self.join_spans(token.span, operand.expr.span)?;

                let depth = operand.depth + 1;

                make_expr(
                    ExprKind::Unary {
                        op: UnaryOp::Negate,
                        operand: Box::new(operand.expr),
                    },
                    span,
                    depth,
                )?
            }

            TokenKind::LeftParen => {
                let inner = self.expression(0, nesting + 1, true)?;

                let close = self.peek()?;

                if close.kind != TokenKind::RightParen {
                    return Err(syntax_error("expected ')'", close.span));
                }

                self.advance()?;

                let span = self.join_spans(token.span, close.span)?;

                let depth = inner.depth + 1;

                make_expr(ExprKind::Group(Box::new(inner.expr)), span, depth)?
            }

            _ => {
                return Err(syntax_error("expected expression", token.span));
            }
        };

        loop {
            if inside_group {
                self.skip_newlines()?;
            }

            let next = self.peek()?;

            let Some((op, left_power, right_power)) = binding_power(next.kind) else {
                break;
            };

            if left_power < min_power {
                break;
            }

            if let ExprKind::Binary { op: previous, .. } = &left.expr.kind
                && let Some(level) = comparison_level(op)
                && comparison_level(*previous) == Some(level)
            {
                return Err(syntax_error(
                    "chained comparisons require explicit grouping",
                    next.span,
                ));
            }

            self.advance()?;

            let right = self.expression(right_power, nesting + 1, inside_group)?;

            let span = self.join_spans(left.expr.span, right.expr.span)?;

            let depth = left.depth.max(right.depth) + 1;

            left = make_expr(
                ExprKind::Binary {
                    op,
                    left: Box::new(left.expr),
                    right: Box::new(right.expr),
                },
                span,
                depth,
            )?;
        }

        Ok(left)
    }

    fn join_spans(&self, first: Span, last: Span) -> Result<Span, Diagnostic> {
        self.source
            .span(first.start_byte(), last.end_byte())
            .ok_or_else(|| {
                Diagnostic::error(
                    DiagnosticCode::InternalError,
                    "invalid expression span",
                    None,
                )
            })
    }

    fn peek_next(&self) -> Option<Token> {
        self.tokens.get(self.cursor + 1).copied()
    }

    fn skip_separators(&mut self) -> Result<(), Diagnostic> {
        while matches!(self.peek()?.kind, TokenKind::Newline | TokenKind::Semicolon) {
            self.advance()?;
        }

        Ok(())
    }

    fn token_text(&self, token: Token) -> Result<String, Diagnostic> {
        self.source
            .slice(token.span)
            .map(str::to_string)
            .ok_or_else(|| {
                Diagnostic::error(
                    DiagnosticCode::InternalError,
                    "invalid token span",
                    Some(token.span),
                )
            })
    }

    fn statement(&mut self) -> Result<Stmt, Diagnostic> {
        let first = self.peek()?;

        if first.kind != TokenKind::Identifier {
            return Err(syntax_error("expected statement", first.span));
        }

        if self
            .peek_next()
            .is_some_and(|token| token.kind == TokenKind::Assign)
        {
            let name_token = self.advance()?;
            let name = self.token_text(name_token)?;

            self.advance()?;

            let value = self.rhs(false)?;

            let span = self.join_spans(name_token.span, value.expr.span)?;

            return Ok(Stmt {
                kind: StmtKind::Binding {
                    name,
                    name_span: name_token.span,
                    value: value.expr,
                },
                span,
            });
        }

        let call = self.rhs(true)?;

        if !matches!(&call.expr.kind, ExprKind::Call { .. }) {
            return Err(syntax_error("expected binding or call", call.expr.span));
        }

        let span = call.expr.span;

        Ok(Stmt {
            kind: StmtKind::Call(call.expr),
            span,
        })
    }

    fn rhs(&mut self, statement_position: bool) -> Result<ParsedExpr, Diagnostic> {
        let first = self.peek()?;

        let starts_command_argument = self.peek_next().is_some_and(|token| {
            let separated = first.span.end_byte() < token.span.start_byte();

            separated
                && (is_atom(token.kind)
                    || token.kind == TokenKind::LeftParen
                    || (statement_position && token.kind == TokenKind::Minus))
        });

        if first.kind == TokenKind::Identifier && starts_command_argument {
            let callee_token = self.advance()?;
            let callee = self.token_text(callee_token)?;

            let argument = self.expression(0, 0, false)?;

            let span = self.join_spans(callee_token.span, argument.expr.span)?;

            let depth = argument.depth + 1;

            return make_expr(
                ExprKind::Call {
                    callee,
                    args: vec![argument.expr],
                    style: CallStyle::Command,
                },
                span,
                depth,
            );
        }

        self.expression(0, 0, false)
    }

    fn atom(&self, token: Token) -> Result<ParsedExpr, Diagnostic> {
        let kind = match token.kind {
            TokenKind::Integer => ExprKind::Integer(self.token_text(token)?),

            TokenKind::Identifier => ExprKind::Name(self.token_text(token)?),

            TokenKind::Text => ExprKind::Text(decode_text(self.source, token.span)?),

            TokenKind::True | TokenKind::False => ExprKind::Bool(token.kind == TokenKind::True),

            _ => {
                return Err(syntax_error("expected atomic argument", token.span));
            }
        };

        make_expr(kind, token.span, 1)
    }
}

fn is_atom(kind: TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Identifier
            | TokenKind::Integer
            | TokenKind::Text
            | TokenKind::True
            | TokenKind::False
    )
}

pub fn parse_program_report(source: &SourceFile) -> ParseReport {
    let result = lex(source).and_then(|tokens| {
        let mut parser = Parser {
            source,
            tokens: &tokens,
            cursor: 0,
        };

        parser.recovering_program()
    });

    match result {
        Ok(report) => report,

        Err(error) => ParseReport {
            program: None,
            diagnostics: vec![error],
            truncated: false,
        },
    }
}

pub fn parse_program(source: &SourceFile) -> Result<Program, Diagnostic> {
    let report = parse_program_report(source);

    if let Some(error) = report.diagnostics.into_iter().next() {
        return Err(error);
    }

    report.program.ok_or_else(|| {
        Diagnostic::error(
            DiagnosticCode::InternalError,
            "missing parsed program",
            None,
        )
    })
}

fn binding_power(kind: TokenKind) -> Option<(BinaryOp, u8, u8)> {
    match kind {
        TokenKind::EqualEqual => Some((BinaryOp::Equal, 1, 2)),
        TokenKind::NotEqual => Some((BinaryOp::NotEqual, 1, 2)),

        TokenKind::Less => Some((BinaryOp::Less, 3, 4)),
        TokenKind::LessEqual => Some((BinaryOp::LessEqual, 3, 4)),
        TokenKind::Greater => Some((BinaryOp::Greater, 3, 4)),
        TokenKind::GreaterEqual => Some((BinaryOp::GreaterEqual, 3, 4)),

        TokenKind::Plus => Some((BinaryOp::Add, 5, 6)),
        TokenKind::Minus => Some((BinaryOp::Subtract, 5, 6)),

        TokenKind::Star => Some((BinaryOp::Multiply, 7, 8)),
        TokenKind::Slash => Some((BinaryOp::Divide, 7, 8)),
        TokenKind::Percent => Some((BinaryOp::Remainder, 7, 8)),

        _ => None,
    }
}

fn comparison_level(op: BinaryOp) -> Option<u8> {
    match op {
        BinaryOp::Equal | BinaryOp::NotEqual => Some(1),

        BinaryOp::Less | BinaryOp::LessEqual | BinaryOp::Greater | BinaryOp::GreaterEqual => {
            Some(3)
        }

        _ => None,
    }
}

fn make_expr(kind: ExprKind, span: Span, depth: usize) -> Result<ParsedExpr, Diagnostic> {
    if depth > MAX_EXPR_DEPTH {
        return Err(syntax_error("expression depth limit exceeded", span));
    }

    Ok(ParsedExpr {
        expr: Expr { kind, span },
        depth,
    })
}

fn syntax_error(message: &str, span: Span) -> Diagnostic {
    Diagnostic::error(DiagnosticCode::UnexpectedSyntax, message, Some(span))
}

fn decode_text(source: &SourceFile, span: Span) -> Result<String, Diagnostic> {
    let invalid = || {
        Diagnostic::error(
            DiagnosticCode::InternalError,
            "invalid text token",
            Some(span),
        )
    };

    let raw = source.slice(span).ok_or_else(&invalid)?;

    let content = raw
        .strip_prefix('"')
        .and_then(|text| text.strip_suffix('"'))
        .ok_or_else(&invalid)?;

    let mut result = String::new();
    let mut chars = content.chars();

    while let Some(character) = chars.next() {
        if character != '\\' {
            result.push(character);
            continue;
        }

        let escaped = chars.next().ok_or_else(&invalid)?;

        let value = match escaped {
            '"' => '"',
            '\\' => '\\',
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            _ => return Err(invalid()),
        };

        result.push(value);
    }

    Ok(result)
}

#[cfg(test)]
mod tests {
    fn command_argument(text: &str) -> Expr {
        let mut program = parse_program_text(text).unwrap();

        assert_eq!(program.statements.len(), 1);

        let statement = program.statements.pop().unwrap();

        let StmtKind::Call(call) = statement.kind else {
            panic!("expected call");
        };

        let ExprKind::Call {
            mut args, style, ..
        } = call.kind
        else {
            panic!("expected call expression");
        };

        assert_eq!(style, CallStyle::Command);
        assert_eq!(args.len(), 1);

        args.pop().unwrap()
    }

    #[test]
    fn accepts_command_expression() {
        let argument = command_argument("show 10 + 10");

        assert!(matches!(
            argument.kind,
            ExprKind::Binary {
                op: BinaryOp::Add,
                ..
            }
        ));
    }

    #[test]
    fn accepts_grouped_command_expression() {
        let argument = command_argument("show (10 + 5) * 2");

        let ExprKind::Binary { op, left, .. } = argument.kind else {
            panic!("expected binary expression");
        };

        assert_eq!(op, BinaryOp::Multiply);

        assert!(matches!(left.kind, ExprKind::Group(_)));
    }

    #[test]
    fn accepts_negative_command_argument() {
        let argument = command_argument("show -10");

        assert!(matches!(
            argument.kind,
            ExprKind::Unary {
                op: UnaryOp::Negate,
                ..
            }
        ));
    }

    #[test]
    fn accepts_nested_regular_call_in_command() {
        let argument = command_argument("show dobro(21)");

        let ExprKind::Call {
            callee,
            args,
            style,
        } = argument.kind
        else {
            panic!("expected nested call");
        };

        assert_eq!(callee, "dobro");
        assert_eq!(style, CallStyle::Regular);
        assert_eq!(args.len(), 1);
    }

    #[test]
    fn preserves_subtraction_in_assignment() {
        let program = parse_program_text("total = total - 10").unwrap();

        let StmtKind::Binding { value, .. } = &program.statements[0].kind else {
            panic!("expected assignment");
        };

        assert!(matches!(
            value.kind,
            ExprKind::Binary {
                op: BinaryOp::Subtract,
                ..
            }
        ));
    }

    fn conformance_source(text: &str) -> SourceFile {
        SourceFile::from_bytes(
            FileId::new(1),
            "conformance.abs".to_string(),
            text.as_bytes().to_vec(),
        )
        .unwrap()
    }

    #[test]
    fn golden_token_stream() {
        let source = conformance_source("x = 1 + 2 * 3\nshow x");

        let tokens = lex(&source).unwrap();

        let actual: Vec<_> = tokens
            .iter()
            .map(|token| (token.kind, token.span.start_byte(), token.span.end_byte()))
            .collect();

        let expected = vec![
            (TokenKind::Identifier, 0, 1),
            (TokenKind::Assign, 2, 3),
            (TokenKind::Integer, 4, 5),
            (TokenKind::Plus, 6, 7),
            (TokenKind::Integer, 8, 9),
            (TokenKind::Star, 10, 11),
            (TokenKind::Integer, 12, 13),
            (TokenKind::Newline, 13, 14),
            (TokenKind::Identifier, 14, 18),
            (TokenKind::Identifier, 19, 20),
            (TokenKind::Eof, 20, 20),
        ];

        assert_eq!(actual, expected);
    }

    #[test]
    fn golden_surface_ast() {
        let source = conformance_source("x = 1 + 2 * 3\nshow x");

        let span = |start, end| source.span(start, end).unwrap();

        let integer = |value: &str, start, end| Expr {
            kind: ExprKind::Integer(value.to_string()),
            span: span(start, end),
        };

        let expected = Program {
            statements: vec![
                Stmt {
                    kind: StmtKind::Binding {
                        name: "x".to_string(),
                        name_span: span(0, 1),
                        value: Expr {
                            kind: ExprKind::Binary {
                                op: BinaryOp::Add,

                                left: Box::new(integer("1", 4, 5)),

                                right: Box::new(Expr {
                                    kind: ExprKind::Binary {
                                        op: BinaryOp::Multiply,
                                        left: Box::new(integer("2", 8, 9)),
                                        right: Box::new(integer("3", 12, 13)),
                                    },
                                    span: span(8, 13),
                                }),
                            },
                            span: span(4, 13),
                        },
                    },
                    span: span(0, 13),
                },
                Stmt {
                    kind: StmtKind::Call(Expr {
                        kind: ExprKind::Call {
                            callee: "show".to_string(),
                            args: vec![Expr {
                                kind: ExprKind::Name("x".to_string()),
                                span: span(19, 20),
                            }],
                            style: CallStyle::Command,
                        },
                        span: span(14, 20),
                    }),
                    span: span(14, 20),
                },
            ],
        };

        assert_eq!(parse_program(&source).unwrap(), expected);

        assert_eq!(parse_program(&source).unwrap(), expected);
    }

    use super::*;
    use crate::source::FileId;

    fn report(text: &str) -> ParseReport {
        let source = SourceFile::from_bytes(
            FileId::new(1),
            "test.abs".to_string(),
            text.as_bytes().to_vec(),
        )
        .unwrap();

        parse_program_report(&source)
    }

    #[test]
    fn bounded_parser_input_matrix() {
        let fragments = [
            "x", "1", "\"a\"", "(", ")", "=", "+", "-", ",", ";", "\n", "@",
        ];

        for first in fragments {
            for second in fragments {
                for third in fragments {
                    let text = format!("{first} {second} {third}");

                    let source = conformance_source(&text);

                    let result = parse_program_report(&source);

                    assert_eq!(
                        result.program.is_some(),
                        result.diagnostics.is_empty(),
                        "inconsistent parse result: {text:?}"
                    );

                    for diagnostic in &result.diagnostics {
                        if let Some(span) = diagnostic.primary_span {
                            assert!(
                                source.slice(span).is_some(),
                                "invalid diagnostic span: {text:?}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn reports_multiple_statement_errors() {
        let result = report("x = 1 +\ny =\nshow(1)");

        assert_eq!(result.diagnostics.len(), 2);
        assert!(result.program.is_none());
        assert!(!result.truncated);

        for diagnostic in &result.diagnostics {
            assert_eq!(diagnostic.code, DiagnosticCode::UnexpectedSyntax);
        }
    }

    #[test]
    fn recovers_at_semicolons() {
        let result = report("x = ; y = ; show(1)");

        assert_eq!(result.diagnostics.len(), 2);
        assert!(result.program.is_none());
    }

    #[test]
    fn returns_program_when_valid() {
        let result = report("x = 10\nshow(x)");

        assert!(result.diagnostics.is_empty());
        assert!(!result.truncated);

        let program = result.program.unwrap();

        assert_eq!(program.statements.len(), 2);
    }

    #[test]
    fn limits_parser_diagnostics() {
        let text = "x =\n".repeat(MAX_PARSE_DIAGNOSTICS + 1);

        let result = report(&text);

        assert_eq!(result.diagnostics.len(), MAX_PARSE_DIAGNOSTICS);

        assert!(result.truncated);
        assert!(result.program.is_none());
    }

    #[test]
    fn handles_exact_diagnostic_limit() {
        let text = "x =\n".repeat(MAX_PARSE_DIAGNOSTICS);

        let result = report(&text);

        assert_eq!(result.diagnostics.len(), MAX_PARSE_DIAGNOSTICS);

        assert!(!result.truncated);
    }

    #[test]
    fn recovers_at_end_of_file() {
        let result = report("show(");

        assert_eq!(result.diagnostics.len(), 1);
        assert!(result.program.is_none());
        assert!(!result.truncated);
    }

    #[test]
    fn reports_lexical_failure() {
        let result = report("@");

        assert_eq!(result.diagnostics.len(), 1);
        assert_eq!(result.diagnostics[0].code, DiagnosticCode::InvalidCharacter);
        assert!(result.program.is_none());
    }

    fn parse(text: &str) -> Result<Expr, Diagnostic> {
        let source = SourceFile::from_bytes(
            FileId::new(1),
            "test.abs".to_string(),
            text.as_bytes().to_vec(),
        )
        .unwrap();

        parse_expression(&source)
    }

    #[test]
    fn respects_arithmetic_precedence() {
        let expr = parse("10 + 5 * 2").unwrap();

        let ExprKind::Binary { op, left, right } = expr.kind else {
            panic!("expected binary expression");
        };

        assert_eq!(op, BinaryOp::Add);

        assert_eq!(left.kind, ExprKind::Integer("10".to_string()));

        assert!(matches!(
            right.kind,
            ExprKind::Binary {
                op: BinaryOp::Multiply,
                ..
            }
        ));
    }

    #[test]
    fn respects_parentheses() {
        let expr = parse("(10 + 5) * 2").unwrap();

        let ExprKind::Binary { op, left, .. } = expr.kind else {
            panic!("expected binary expression");
        };

        assert_eq!(op, BinaryOp::Multiply);

        assert!(matches!(left.kind, ExprKind::Group(_)));
    }

    #[test]
    fn subtraction_is_left_associative() {
        let expr = parse("10 - 3 - 2").unwrap();

        let ExprKind::Binary { op, left, .. } = expr.kind else {
            panic!("expected binary expression");
        };

        assert_eq!(op, BinaryOp::Subtract);

        assert!(matches!(
            left.kind,
            ExprKind::Binary {
                op: BinaryOp::Subtract,
                ..
            }
        ));
    }

    #[test]
    fn recognizes_unary_minus() {
        let expr = parse("-10 * 2").unwrap();

        let ExprKind::Binary { op, left, .. } = expr.kind else {
            panic!("expected binary expression");
        };

        assert_eq!(op, BinaryOp::Multiply);

        assert!(matches!(
            left.kind,
            ExprKind::Unary {
                op: UnaryOp::Negate,
                ..
            }
        ));
    }

    #[test]
    fn accepts_multiline_groups() {
        assert!(parse("(10 +\n5)").is_ok());
    }

    #[test]
    fn rejects_invalid_expressions() {
        for text in ["1 +", "(1 + 2", "1 2"] {
            let error = parse(text).unwrap_err();

            assert_eq!(error.code, DiagnosticCode::UnexpectedSyntax);
        }
    }

    #[test]
    fn enforces_expression_depth() {
        let nested = format!("{}1{}", "(".repeat(200), ")".repeat(200));

        assert!(parse(&nested).is_err());

        let chain = format!("{}1", "1+".repeat(200));

        assert!(parse(&chain).is_err());
    }

    #[test]
    fn decodes_text_escapes() {
        let expr = parse(r#""Oi\n\"G\"\\\t\r""#).unwrap();

        assert_eq!(expr.kind, ExprKind::Text("Oi\n\"G\"\\\t\r".to_string()));
    }

    #[test]
    fn recognizes_boolean_literals() {
        assert_eq!(parse("true").unwrap().kind, ExprKind::Bool(true));

        assert_eq!(parse("false").unwrap().kind, ExprKind::Bool(false));
    }

    #[test]
    fn respects_comparison_precedence() {
        let expr = parse("1 + 2 * 3 >= 7 == true").unwrap();

        let ExprKind::Binary { op, left, right } = expr.kind else {
            panic!("expected binary expression");
        };

        assert_eq!(op, BinaryOp::Equal);
        assert_eq!(right.kind, ExprKind::Bool(true));

        assert!(matches!(
            left.kind,
            ExprKind::Binary {
                op: BinaryOp::GreaterEqual,
                ..
            }
        ));
    }

    #[test]
    fn rejects_chained_comparisons() {
        for text in ["1 < 2 < 3", "1 < 2 >= 3", "true == false != true"] {
            assert!(parse(text).is_err());
        }
    }

    #[test]
    fn accepts_explicit_comparison_groups() {
        assert!(parse("(1 < 2) == true").is_ok());
    }

    #[test]
    fn preserves_large_integer_literal() {
        let expr = parse("-9223372036854775808").unwrap();

        let ExprKind::Unary {
            op: UnaryOp::Negate,
            operand,
        } = expr.kind
        else {
            panic!("expected unary negation");
        };

        assert_eq!(
            operand.kind,
            ExprKind::Integer("9223372036854775808".to_string())
        );
    }

    fn parse_program_text(text: &str) -> Result<Program, Diagnostic> {
        let source = SourceFile::from_bytes(
            FileId::new(1),
            "test.abs".to_string(),
            text.as_bytes().to_vec(),
        )
        .unwrap();

        parse_program(&source)
    }

    #[test]
    fn parses_hello_program() {
        let text = include_str!("../../../examples/core/hello.abs");

        let program = parse_program_text(text).unwrap();

        assert_eq!(program.statements.len(), 4);

        let StmtKind::Binding { name, value, .. } = &program.statements[0].kind else {
            panic!("expected binding");
        };

        assert_eq!(name, "nome");

        assert_eq!(value.kind, ExprKind::Text("Gabriel".to_string()));

        let StmtKind::Call(call) = &program.statements[2].kind else {
            panic!("expected call");
        };

        let ExprKind::Call {
            callee,
            args,
            style,
        } = &call.kind
        else {
            panic!("expected command expression");
        };

        assert_eq!(callee, "show");
        assert_eq!(*style, CallStyle::Command);
        assert_eq!(args.len(), 1);
    }

    #[test]
    fn accepts_generic_command_syntax() {
        assert!(parse_program_text("custom_intent 42").is_ok());
    }

    #[test]
    fn accepts_command_as_binding_value() {
        assert!(parse_program_text("resultado = custom_intent 42").is_ok());
    }

    #[test]
    fn accepts_statement_separators() {
        let program = parse_program_text("x = 1; show x\n\nshow 2").unwrap();

        assert_eq!(program.statements.len(), 3);
    }

    #[test]
    fn accepts_empty_program() {
        let program = parse_program_text("\n# comentário\n").unwrap();

        assert!(program.statements.is_empty());
    }

    #[test]
    fn rejects_invalid_statements() {
        for text in ["show 10 20", "x = 1 y = 2", "nome", "show dobro 21"] {
            assert!(parse_program_text(text).is_err());
        }
    }

    #[test]
    fn parses_regular_call() {
        let program = parse_program_text("show(10 + 5)").unwrap();

        let StmtKind::Call(call) = &program.statements[0].kind else {
            panic!("expected call");
        };

        let ExprKind::Call {
            callee,
            args,
            style,
        } = &call.kind
        else {
            panic!("expected call expression");
        };

        assert_eq!(callee, "show");
        assert_eq!(*style, CallStyle::Regular);
        assert_eq!(args.len(), 1);

        assert!(matches!(
            args[0].kind,
            ExprKind::Binary {
                op: BinaryOp::Add,
                ..
            }
        ));
    }

    #[test]
    fn recognizes_both_call_styles() {
        let program = parse_program_text("show nome\nshow(nome)").unwrap();

        assert_eq!(program.statements.len(), 2);

        let StmtKind::Call(first) = &program.statements[0].kind else {
            panic!("expected call");
        };

        let StmtKind::Call(second) = &program.statements[1].kind else {
            panic!("expected call");
        };

        let ExprKind::Call {
            callee: first_name,
            args: first_args,
            style: first_style,
        } = &first.kind
        else {
            panic!("expected call expression");
        };

        let ExprKind::Call {
            callee: second_name,
            args: second_args,
            style: second_style,
        } = &second.kind
        else {
            panic!("expected call expression");
        };

        assert_eq!(first_name, second_name);
        assert_eq!(first_args[0].kind, second_args[0].kind);

        assert_eq!(*first_style, CallStyle::Command);
        assert_eq!(*second_style, CallStyle::Regular);
    }

    #[test]
    fn accepts_nested_multiline_calls() {
        assert!(parse_program_text("show(\ncustom(1, 2)\n)").is_ok());
    }

    #[test]
    fn recognizes_argument_counts() {
        assert!(parse_program_text("show()").is_ok());
        assert!(parse_program_text("show(1, 2)").is_ok());
    }

    #[test]
    fn rejects_malformed_calls() {
        for text in ["show(1,)", "show(1 2)", "show(", "show(,1)", "show(1"] {
            assert!(parse_program_text(text).is_err());
        }
    }

    #[test]
    fn rejects_excessive_call_nesting() {
        let text = format!("{}1{}", "custom(".repeat(200), ")".repeat(200));

        assert!(parse_program_text(&text).is_err());
    }

    #[test]
    fn accepts_regular_call_as_binding_value() {
        assert!(parse_program_text("resultado = custom(1)").is_ok());
    }
}
