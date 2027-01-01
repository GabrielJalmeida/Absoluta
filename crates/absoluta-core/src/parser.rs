use crate::diag::{Diagnostic, DiagnosticCode};
use crate::lexer::lex;
use crate::model_schema::MAX_MODEL_FIELDS;
use crate::source::{SourceFile, Span};
use crate::syntax::{
    BinaryOp, CallStyle, ColumnDecl, Expr, ExprKind, FieldAnnotation, FunctionDecl, ListActionKind,
    ModelBinding, ModelConstruction, ModelDecl, ModelFieldAccess, ModelFieldDecl, ModelListBinding,
    ModelValueBinding, NamedArgument, NominalWrapperAnnotation, NominalWrapperBinding,
    NominalWrapperInit, Parameter, Program, ScalarType, SignatureAnnotation, Stmt, StmtKind,
    TextPart, TypeAnnotation, UnaryOp, WrapperBinding, WrapperType,
};
use crate::token::{Token, TokenKind};

// AST depth and recursive descent are different resources. A long
// left-associative chain builds a deep AST without keeping every parse
// frame on the native stack. Use a conservative shared descent budget
// for blocks, calls, lists, groups and operators (including debug builds).
const MAX_EXPR_DEPTH: usize = 128;
const MAX_PARSE_NESTING: usize = 32;

// or < and < not < equality < ordering < arithmetic < unary minus
const NOT_POWER: u8 = 5;
const NEGATE_POWER: u8 = 15;

const MAX_PARSE_DIAGNOSTICS: usize = 32;
// A single text token can contain many fields; bound its AST expansion.
const MAX_INTERPOLATION_FIELDS: usize = 4_096;
// Provisional bound for the future signature and frame machinery.
const MAX_FUNCTION_PARAMETERS: usize = 32;
const MAX_COMMAND_OPTIONS: usize = 16;

#[derive(Debug)]
pub struct ParseReport {
    pub program: Option<Program>,
    pub diagnostics: Vec<Diagnostic>,
    pub truncated: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FunctionMode {
    Simple,
    Advanced,
    NominalReturn,
}

struct Parser<'a> {
    source: &'a SourceFile,
    tokens: &'a [Token],
    cursor: usize,
    function_mode: Option<FunctionMode>,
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
        function_mode: None,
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
    fn expect_token(&mut self, kind: TokenKind, message: &str) -> Result<Token, Diagnostic> {
        let token = self.peek()?;

        if token.kind != kind {
            return Err(syntax_error(message, token.span));
        }

        self.advance()
    }

    fn parse_block(&mut self, depth: usize) -> Result<(Vec<Stmt>, Span), Diagnostic> {
        self.expect_token(TokenKind::Colon, "expected ':' after block header")?;

        self.expect_token(TokenKind::Newline, "expected newline after ':'")?;

        self.skip_newlines()?;

        self.expect_token(TokenKind::Indent, "expected indented block")?;

        let mut statements = Vec::new();

        self.skip_separators()?;

        while self.peek()?.kind != TokenKind::Dedent {
            let next = self.peek()?;

            if next.kind == TokenKind::Eof {
                return Err(syntax_error("expected end of block", next.span));
            }

            statements.push(self.statement_with_boundary(depth)?);

            self.skip_separators()?;
        }

        let closing = self.peek()?;

        let Some(last) = statements.last() else {
            return Err(syntax_error("block cannot be empty", closing.span));
        };

        let end_span = last.span;

        self.advance()?;

        Ok((statements, end_span))
    }

    fn if_statement(&mut self, depth: usize) -> Result<Stmt, Diagnostic> {
        let first = self.peek()?;

        if depth >= MAX_PARSE_NESTING - 1 {
            return Err(syntax_error("block nesting limit exceeded", first.span));
        }

        self.expect_token(TokenKind::If, "expected 'if'")?;

        let mut branches = Vec::new();
        let mut else_body = None;

        let last_span = loop {
            let condition = self.expression(0, depth, false)?.expr;

            let (body, end_span) = self.parse_block(depth + 1)?;

            branches.push((condition, body));

            if self.peek()?.kind != TokenKind::Else {
                break end_span;
            }

            self.advance()?;

            if self.peek()?.kind == TokenKind::If {
                self.advance()?;
                continue;
            }

            let (body, end_span) = self.parse_block(depth + 1)?;

            else_body = Some(body);

            break end_span;
        };

        let span = self.join_spans(first.span, last_span)?;

        Ok(Stmt {
            kind: StmtKind::If {
                branches,
                else_body,
            },
            span,
        })
    }

    fn for_statement(&mut self, depth: usize) -> Result<Stmt, Diagnostic> {
        let first = self.peek()?;

        if depth >= MAX_PARSE_NESTING - 1 {
            return Err(syntax_error("block nesting limit exceeded", first.span));
        }

        self.expect_token(TokenKind::For, "expected 'for'")?;
        let name_token = self.expect_token(TokenKind::Identifier, "expected iteration variable")?;
        let name = self.token_text(name_token)?;
        self.expect_token(TokenKind::In, "expected 'in' after iteration variable")?;

        let iterable = self.expression(0, depth, false)?.expr;
        let (body, last_span) = self.parse_block(depth + 1)?;
        let span = self.join_spans(first.span, last_span)?;

        Ok(Stmt {
            kind: StmtKind::For {
                name,
                name_span: name_token.span,
                iterable,
                body,
            },
            span,
        })
    }

    // Contextual type prefix: 'list' remains a normal identifier outside
    // typed declarations. Only existing homogeneous scalar lists enter here.
    fn signature_annotation(&mut self, first: Token) -> Result<TypeAnnotation, Diagnostic> {
        let text = self.token_text(first)?;
        if text == "list" {
            let element = self.expect_token(TokenKind::Identifier, "expected list element type")?;
            let element =
                ScalarType::from_keyword(&self.token_text(element)?).ok_or_else(|| {
                    syntax_error(
                        "expected list element type: int, float, text or bool",
                        element.span,
                    )
                })?;
            Ok(TypeAnnotation::List(element))
        } else {
            ScalarType::from_keyword(&text)
                .map(TypeAnnotation::Scalar)
                .ok_or_else(|| {
                    syntax_error(
                        "expected type: int, float, text, bool or list followed by an element type",
                        first.span,
                    )
                })
        }
    }

    fn function_signature_annotation(
        &mut self,
        first: Token,
    ) -> Result<SignatureAnnotation, Diagnostic> {
        let name = self.token_text(first)?;
        if matches!(name.as_str(), "optional" | "result") {
            return self
                .nominal_wrapper_annotation(name == "optional")
                .map(SignatureAnnotation::Wrapper);
        }
        if name == "list" {
            let element = self.peek()?;
            if element.kind == TokenKind::Identifier {
                let name = self.token_text(element)?;
                if ScalarType::from_keyword(&name).is_none() {
                    self.advance()?;
                    return Ok(SignatureAnnotation::ModelList {
                        name,
                        span: element.span,
                    });
                }
            }
            self.signature_annotation(first)
                .map(SignatureAnnotation::Data)
        } else if ScalarType::from_keyword(&name).is_some() {
            self.signature_annotation(first)
                .map(SignatureAnnotation::Data)
        } else {
            // Model declarations may appear later in the same module.
            // The resolver checks exact nominal identity and rejects unknown names.
            Ok(SignatureAnnotation::Model {
                name,
                span: first.span,
            })
        }
    }

    fn nominal_wrapper_annotation(
        &mut self,
        optional: bool,
    ) -> Result<NominalWrapperAnnotation, Diagnostic> {
        let mut token =
            self.expect_token(TokenKind::Identifier, "expected nominal payload type")?;
        let list = self.token_text(token)? == "list";
        if list {
            token = self.expect_token(TokenKind::Identifier, "expected model list element")?;
        }
        let model = self.token_text(token)?;
        if ScalarType::from_keyword(&model).is_some()
            || matches!(model.as_str(), "optional" | "result" | "list")
        {
            return Err(syntax_error(
                "expected a non-nested nominal model type",
                token.span,
            ));
        }
        let error = if optional {
            None
        } else {
            let failure = self.expect_token(TokenKind::Identifier, "expected result error type")?;
            let failure_name = self.token_text(failure)?;
            if (ScalarType::from_keyword(&failure_name).is_some() && failure_name != "text")
                || matches!(failure_name.as_str(), "optional" | "result" | "list")
            {
                return Err(syntax_error(
                    "nominal result error type must be text or a model type",
                    failure.span,
                ));
            }
            Some((failure_name, failure.span))
        };
        Ok(NominalWrapperAnnotation {
            optional,
            list,
            model,
            span: token.span,
            error,
        })
    }

    fn field_annotation(&mut self, first: Token) -> Result<FieldAnnotation, Diagnostic> {
        let name = self.token_text(first)?;
        if name == "optional" {
            let token = self.expect_token(TokenKind::Identifier, "expected optional field type")?;
            let inner = self.token_text(token)?;
            if let Some(scalar) = ScalarType::from_keyword(&inner) {
                return Ok(FieldAnnotation::OptionalScalar(scalar));
            }
            if inner == "list" {
                let model = self.expect_token(TokenKind::Identifier, "expected model type")?;
                let model_name = self.token_text(model)?;
                if ScalarType::from_keyword(&model_name).is_some()
                    || matches!(model_name.as_str(), "optional" | "result" | "list")
                {
                    return Err(syntax_error(
                        "optional list field requires a model type",
                        model.span,
                    ));
                }
                return Ok(FieldAnnotation::OptionalModelList {
                    name: model_name,
                    span: model.span,
                });
            }
            if matches!(inner.as_str(), "optional" | "result") {
                return Err(syntax_error(
                    "nested optional/result fields are not supported",
                    token.span,
                ));
            }
            return Ok(FieldAnnotation::OptionalModel {
                name: inner,
                span: token.span,
            });
        }
        if name == "result" {
            return Err(syntax_error("result cannot be a model field", first.span));
        }
        if name == "list" {
            let element = self.peek()?;
            if element.kind == TokenKind::Identifier {
                let element_name = self.token_text(element)?;
                if ScalarType::from_keyword(&element_name).is_none() {
                    if matches!(element_name.as_str(), "optional" | "result" | "list") {
                        return Err(syntax_error(
                            "nested list/wrapper fields are not supported",
                            element.span,
                        ));
                    }
                    self.advance()?;
                    return Ok(FieldAnnotation::ModelList {
                        name: element_name,
                        span: element.span,
                    });
                }
            }
            return self.signature_annotation(first).map(FieldAnnotation::Data);
        }
        if ScalarType::from_keyword(&name).is_some() {
            return self.signature_annotation(first).map(FieldAnnotation::Data);
        }
        Ok(FieldAnnotation::Model {
            name,
            span: first.span,
        })
    }

    fn model_declaration(&mut self, depth: usize) -> Result<Stmt, Diagnostic> {
        let first = self.advance()?;
        if depth != 0 || self.function_mode.is_some() {
            return Err(syntax_error(
                "models must be declared at the top level",
                first.span,
            ));
        }
        let name_token = self.expect_token(TokenKind::Identifier, "expected model name")?;
        let name = self.token_text(name_token)?;
        self.expect_token(TokenKind::Colon, "expected ':' after model name")?;
        self.expect_token(TokenKind::Newline, "expected newline after ':'")?;
        self.skip_newlines()?;
        self.expect_token(TokenKind::Indent, "expected indented model fields")?;
        let mut fields = Vec::new();
        self.skip_newlines()?;
        while self.peek()?.kind != TokenKind::Dedent {
            let first_type =
                self.expect_token(TokenKind::Identifier, "expected model field type")?;
            if fields.len() >= MAX_MODEL_FIELDS {
                return Err(syntax_error("model field limit exceeded", first_type.span));
            }
            let annotation = self.field_annotation(first_type)?;
            let field = self.expect_token(TokenKind::Identifier, "expected model field name")?;
            fields.push(ModelFieldDecl {
                name: self.token_text(field)?,
                name_span: field.span,
                annotation,
            });
            if self.peek()?.kind != TokenKind::Dedent {
                self.expect_token(TokenKind::Newline, "expected newline after model field")?;
                self.skip_newlines()?;
            }
        }
        let end = self.advance()?;
        if fields.is_empty() {
            return Err(syntax_error(
                "model requires at least one field",
                name_token.span,
            ));
        }
        Ok(Stmt {
            kind: StmtKind::Model(Box::new(ModelDecl {
                name,
                name_span: name_token.span,
                fields,
            })),
            span: self.join_spans(first.span, end.span)?,
        })
    }

    fn model_fields(
        &mut self,
        depth: usize,
        missing_span: Span,
    ) -> Result<Vec<NamedArgument<Expr>>, Diagnostic> {
        self.expect_token(TokenKind::Colon, "expected ':' before model fields")?;
        self.expect_token(TokenKind::Newline, "expected newline after ':'")?;
        self.skip_newlines()?;
        self.expect_token(TokenKind::Indent, "expected indented model initializers")?;
        self.skip_newlines()?;
        let mut fields = Vec::new();
        while self.peek()?.kind != TokenKind::Dedent {
            let field = self.expect_token(TokenKind::Identifier, "expected model field name")?;
            if fields.len() >= MAX_MODEL_FIELDS {
                return Err(syntax_error("model initializer limit exceeded", field.span));
            }
            self.expect_token(TokenKind::Colon, "expected ':' after field name")?;
            let value = self.rhs(false, depth + 1)?.expr;
            fields.push(NamedArgument {
                name: self.token_text(field)?,
                name_span: field.span,
                value,
            });
            if self.peek()?.kind != TokenKind::Dedent {
                self.expect_token(
                    TokenKind::Newline,
                    "expected newline after model initializer",
                )?;
                self.skip_newlines()?;
            }
        }
        self.advance()?;
        if fields.is_empty() {
            return Err(syntax_error("model instance requires fields", missing_span));
        }
        Ok(fields)
    }

    #[inline(never)]
    fn model_binding(&mut self, depth: usize) -> Result<Stmt, Diagnostic> {
        let model = self.advance()?;
        if depth >= MAX_PARSE_NESTING - 1 {
            return Err(syntax_error(
                "model construction nesting limit exceeded",
                model.span,
            ));
        }
        let name = self.expect_token(TokenKind::Identifier, "expected model instance name")?;
        let fields = self.model_fields(depth, name.span)?;
        let last = fields
            .last()
            .ok_or_else(|| syntax_error("model instance requires fields", name.span))?;
        let span = self.join_spans(model.span, last.value.span)?;
        Ok(Stmt {
            kind: StmtKind::ModelBinding(Box::new(ModelBinding {
                model: self.token_text(model)?,
                model_span: model.span,
                name: self.token_text(name)?,
                name_span: name.span,
                fields,
            })),
            span,
        })
    }

    fn model_construction(&mut self, depth: usize) -> Result<Expr, Diagnostic> {
        let model = self.advance()?;
        if depth >= MAX_PARSE_NESTING - 1 {
            return Err(syntax_error(
                "model construction nesting limit exceeded",
                model.span,
            ));
        }
        let fields = self.model_fields(depth, model.span)?;
        let last = fields
            .last()
            .ok_or_else(|| syntax_error("model instance requires fields", model.span))?;
        let span = self.join_spans(model.span, last.value.span)?;
        Ok(Expr {
            kind: ExprKind::ModelConstruction(Box::new(ModelConstruction {
                model: self.token_text(model)?,
                model_span: model.span,
                fields,
            })),
            span,
        })
    }

    fn model_construction_start(&self) -> bool {
        self.peek()
            .is_ok_and(|token| token.kind == TokenKind::Identifier)
            && self
                .peek_next()
                .is_some_and(|token| token.kind == TokenKind::Colon)
            && self
                .tokens
                .get(self.cursor + 2)
                .is_some_and(|token| token.kind == TokenKind::Newline)
    }

    fn function_declaration(&mut self, depth: usize) -> Result<Stmt, Diagnostic> {
        let first = self.expect_token(TokenKind::Fn, "expected 'fn'")?;
        if depth != 0 || self.function_mode.is_some() {
            return Err(syntax_error(
                "functions must be declared at the top level",
                first.span,
            ));
        }

        let name_token = self.expect_token(TokenKind::Identifier, "expected function name")?;
        let name = self.token_text(name_token)?;
        self.expect_token(TokenKind::LeftParen, "expected '(' after function name")?;
        self.skip_newlines()?;

        let mut parameters = Vec::new();
        if self.peek()?.kind != TokenKind::RightParen {
            loop {
                let first_parameter =
                    self.expect_token(TokenKind::Identifier, "expected parameter name or type")?;
                if parameters.len() >= MAX_FUNCTION_PARAMETERS {
                    return Err(syntax_error(
                        "function parameter limit exceeded",
                        first_parameter.span,
                    ));
                }

                self.skip_newlines()?;
                let (parameter, annotation) = if self.peek()?.kind == TokenKind::Identifier {
                    let annotation = self.function_signature_annotation(first_parameter)?;
                    self.skip_newlines()?;
                    let parameter = self.expect_token(
                        TokenKind::Identifier,
                        "expected parameter name after type",
                    )?;
                    (parameter, Some(annotation))
                } else {
                    (first_parameter, None)
                };

                parameters.push(Parameter {
                    name: self.token_text(parameter)?,
                    name_span: parameter.span,
                    annotation,
                });
                self.skip_newlines()?;

                match self.peek()?.kind {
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
                        return Err(syntax_error(
                            "expected ',' or ')' after parameter",
                            self.peek()?.span,
                        ));
                    }
                }
            }
        }
        self.expect_token(TokenKind::RightParen, "expected ')' after parameters")?;

        let return_type = if self.peek()?.kind == TokenKind::Arrow {
            self.advance()?;
            let token = self.expect_token(TokenKind::Identifier, "expected return type")?;
            Some(self.function_signature_annotation(token)?)
        } else {
            None
        };

        // The two surface forms are deliberately distinct.
        for parameter in &parameters {
            if parameter.annotation.is_some() != return_type.is_some() {
                return Err(syntax_error(
                    "use untyped parameters without '->', or type all parameters and specify the return type",
                    parameter.name_span,
                ));
            }
        }

        // Explicit return is approved for nominal results only. Keep the
        // existing scalar/list advanced-function grammar unchanged.
        let mode = match &return_type {
            Some(
                SignatureAnnotation::Model { .. }
                | SignatureAnnotation::ModelList { .. }
                | SignatureAnnotation::Wrapper(_),
            ) => FunctionMode::NominalReturn,
            Some(SignatureAnnotation::Data(_)) => FunctionMode::Advanced,
            None => FunctionMode::Simple,
        };
        self.function_mode = Some(mode);

        let result = self.parse_block(depth + 1);
        // Always reset the context, including when recovering from errors.
        self.function_mode = None;
        let (mut body, last_span) = result?;

        if mode == FunctionMode::Advanced {
            let last = body
                .pop()
                .ok_or_else(|| syntax_error("expected final expression", last_span))?;
            if let Some(early) = body
                .iter()
                .find(|stmt| matches!(&stmt.kind, StmtKind::ImplicitReturn(_)))
            {
                return Err(syntax_error(
                    "only the final expression of an advanced function may be implicit",
                    early.span,
                ));
            }
            let value = match last.kind {
                StmtKind::Call(expression) => Box::new(expression),
                StmtKind::ImplicitReturn(expression) => expression,
                _ => {
                    return Err(syntax_error(
                        "advanced function must end in a result expression",
                        last.span,
                    ));
                }
            };
            body.push(Stmt {
                kind: StmtKind::ImplicitReturn(value),
                span: last.span,
            });
        }

        let span = self.join_spans(first.span, last_span)?;
        Ok(Stmt {
            kind: StmtKind::Function(Box::new(FunctionDecl {
                name,
                name_span: name_token.span,
                parameters,
                return_type,
                body,
            })),
            span,
        })
    }

    fn ask_statement(&mut self, depth: usize) -> Result<Stmt, Diagnostic> {
        let first = self.expect_token(TokenKind::Ask, "expected 'ask'")?;
        let token = self.expect_token(
            TokenKind::Identifier,
            "expected variable name or type after 'ask'",
        )?;

        // The type prefix is contextual, as in an ordinary binding.
        let (name_token, annotation) = if self.peek()?.kind == TokenKind::Identifier {
            let annotation =
                ScalarType::from_keyword(&self.token_text(token)?).ok_or_else(|| {
                    syntax_error("expected input type: int, float, text or bool", token.span)
                })?;
            (self.advance()?, Some(annotation))
        } else {
            (token, None)
        };

        let name = self.token_text(name_token)?;
        let prompt = if self.peek()?.kind == TokenKind::Assign {
            self.advance()?;
            Some(Box::new(self.expression(0, depth, false)?.expr))
        } else {
            None
        };
        let last = prompt.as_ref().map_or(name_token.span, |value| value.span);
        Ok(Stmt {
            kind: StmtKind::Ask {
                annotation,
                name,
                name_span: name_token.span,
                prompt,
            },
            span: self.join_spans(first.span, last)?,
        })
    }

    fn return_statement(&mut self, depth: usize) -> Result<Stmt, Diagnostic> {
        let first = self.expect_token(TokenKind::Return, "expected 'return'")?;
        match self.function_mode {
            None => {
                return Err(syntax_error(
                    "'return' is only allowed inside a function",
                    first.span,
                ));
            }
            Some(FunctionMode::Advanced) => {
                return Err(syntax_error(
                    "advanced functions use a final expression instead of 'return'",
                    first.span,
                ));
            }
            Some(FunctionMode::Simple | FunctionMode::NominalReturn) => {}
        };

        if matches!(
            self.peek()?.kind,
            TokenKind::Newline | TokenKind::Semicolon | TokenKind::Dedent | TokenKind::Eof
        ) {
            return Ok(Stmt {
                kind: StmtKind::Return(None),
                span: first.span,
            });
        }

        if self.model_construction_start() {
            let value = self.model_construction(depth)?;
            let span = self.join_spans(first.span, value.span)?;
            return Ok(Stmt {
                kind: StmtKind::Return(Some(Box::new(value))),
                span,
            });
        }

        let value = self.rhs(false, depth)?;
        let span = self.join_spans(first.span, value.expr.span)?;
        Ok(Stmt {
            kind: StmtKind::Return(Some(Box::new(value.expr))),
            span,
        })
    }

    fn recover_statement(&mut self) -> Result<(), Diagnostic> {
        while !matches!(
            self.peek()?.kind,
            TokenKind::Newline | TokenKind::Semicolon | TokenKind::Eof
        ) {
            self.advance()?;
        }

        self.skip_separators()
    }

    fn statement_with_boundary(&mut self, depth: usize) -> Result<Stmt, Diagnostic> {
        let statement = self.statement(depth)?;

        let block_construction = match &statement.kind {
            StmtKind::Return(Some(value)) => {
                matches!(value.kind, ExprKind::ModelConstruction(_))
            }
            StmtKind::ListAction { argument, .. } => {
                matches!(argument.kind, ExprKind::ModelConstruction(_))
            }
            _ => false,
        };
        if block_construction
            || matches!(
                &statement.kind,
                StmtKind::If { .. }
                    | StmtKind::For { .. }
                    | StmtKind::Function(_)
                    | StmtKind::PublicFunction(_)
                    | StmtKind::Model(_)
                    | StmtKind::ModelBinding(_)
                    | StmtKind::ReadTable { .. }
                    | StmtKind::ReadTableXlsx { .. }
            )
        {
            return Ok(statement);
        }

        let next = self.peek()?;

        let valid_boundary = matches!(
            next.kind,
            TokenKind::Newline | TokenKind::Semicolon | TokenKind::Eof
        ) || (depth > 0 && next.kind == TokenKind::Dedent);

        if !valid_boundary {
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
            match self.statement_with_boundary(0) {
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
        self.regular_call_named(callee_token.span, callee, nesting)
    }

    fn regular_call_named(
        &mut self,
        callee_span: Span,
        callee: String,
        nesting: usize,
    ) -> Result<ParsedExpr, Diagnostic> {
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

        let span = self.join_spans(callee_span, closing.span)?;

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

    fn list_literal(&mut self, opening: Token, nesting: usize) -> Result<ParsedExpr, Diagnostic> {
        self.skip_newlines()?;

        let mut items = Vec::new();
        let mut depth = 1;

        if self.peek()?.kind != TokenKind::RightBracket {
            loop {
                let item = self.expression(0, nesting + 1, true)?;
                depth = depth.max(item.depth + 1);
                items.push(item.expr);

                let next = self.peek()?;
                match next.kind {
                    TokenKind::Comma => {
                        self.advance()?;
                        self.skip_newlines()?;
                        if self.peek()?.kind == TokenKind::RightBracket {
                            return Err(syntax_error(
                                "unexpected trailing comma",
                                self.peek()?.span,
                            ));
                        }
                    }
                    TokenKind::RightBracket => break,
                    _ => return Err(syntax_error("expected ',' or ']'", next.span)),
                }
            }
        }

        let closing = self.advance()?;
        let span = self.join_spans(opening.span, closing.span)?;
        make_expr(ExprKind::List(items), span, depth)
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
        if nesting >= MAX_PARSE_NESTING {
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
                } else if self.peek()?.kind == TokenKind::Dot {
                    self.model_field(token, nesting)?
                } else {
                    self.atom(token)?
                }
            }

            kind if is_atom(kind) => self.atom(token)?,

            TokenKind::Minus => {
                let operand = self.expression(NEGATE_POWER, nesting + 1, inside_group)?;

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

            TokenKind::Not => {
                // 'not' binds less tightly than comparisons. When it is
                // used as a higher-precedence operand, grouping is explicit.
                if min_power > NOT_POWER {
                    return Err(syntax_error(
                        "parenthesize 'not' in a higher-precedence operand",
                        token.span,
                    ));
                }

                let operand = self.expression(NOT_POWER, nesting + 1, inside_group)?;
                let span = self.join_spans(token.span, operand.expr.span)?;
                let depth = operand.depth + 1;

                make_expr(
                    ExprKind::Unary {
                        op: UnaryOp::Not,
                        operand: Box::new(operand.expr),
                    },
                    span,
                    depth,
                )?
            }

            TokenKind::LeftBracket => self.list_literal(token, nesting)?,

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

            if next.kind == TokenKind::LeftBracket
                && left.expr.span.end_byte() == next.span.start_byte()
            {
                self.advance()?;
                let index = self.expression(0, nesting + 1, true)?;
                let close =
                    self.expect_token(TokenKind::RightBracket, "expected ']' after index")?;
                let span = self.join_spans(left.expr.span, close.span)?;
                let depth = left.depth.max(index.depth) + 1;
                left = make_expr(
                    ExprKind::Index {
                        target: Box::new(left.expr),
                        index: Box::new(index.expr),
                    },
                    span,
                    depth,
                )?;
                continue;
            }

            if next.kind == TokenKind::Dot
                && left.expr.span.end_byte() == next.span.start_byte()
                && matches!(
                    left.expr.kind,
                    ExprKind::ModelField(_) | ExprKind::Index { .. } | ExprKind::Call { .. }
                )
            {
                self.advance()?;
                let field =
                    self.expect_token(TokenKind::Identifier, "expected model field name")?;
                if next.span.end_byte() != field.span.start_byte() {
                    return Err(syntax_error(
                        "model field access requires contiguous names",
                        next.span,
                    ));
                }
                let span = self.join_spans(left.expr.span, field.span)?;
                let depth = left.depth + 1;
                left = make_expr(
                    ExprKind::ModelField(Box::new(ModelFieldAccess {
                        target: Box::new(left.expr),
                        field: self.token_text(field)?,
                        field_span: field.span,
                    })),
                    span,
                    depth,
                )?;
                continue;
            }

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

        // Include any enclosing block and expression levels in the tree
        // depth budget, so downstream recursive passes also stay bounded.
        if nesting + left.depth > MAX_EXPR_DEPTH {
            return Err(syntax_error(
                "expression depth limit exceeded",
                left.expr.span,
            ));
        }

        Ok(left)
    }

    #[inline(never)]
    fn model_field(&mut self, target: Token, nesting: usize) -> Result<ParsedExpr, Diagnostic> {
        let dot = self.expect_token(TokenKind::Dot, "expected '.'")?;
        let field = self.expect_token(TokenKind::Identifier, "expected model field name")?;
        if target.span.end_byte() != dot.span.start_byte()
            || dot.span.end_byte() != field.span.start_byte()
        {
            return Err(syntax_error(
                "model field access requires contiguous names",
                dot.span,
            ));
        }
        let span = self.join_spans(target.span, field.span)?;
        let target_name = self.token_text(target)?;
        let next = self.peek()?;
        if target_name != "ai"
            && next.kind == TokenKind::LeftParen
            && field.span.end_byte() == next.span.start_byte()
        {
            let callee = format!("{}.{}", target_name, self.token_text(field)?);
            return self.regular_call_named(span, callee, nesting);
        }
        make_expr(
            ExprKind::ModelField(Box::new(ModelFieldAccess {
                target: Box::new(Expr {
                    kind: ExprKind::Name(target_name),
                    span: target.span,
                }),
                field: self.token_text(field)?,
                field_span: field.span,
            })),
            span,
            1,
        )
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

    /// The new words remain ordinary identifiers outside their contextual
    /// grammar positions, preserving S1/S2 variable and function names.
    fn contextual_at(&self, offset: usize, word: &str) -> bool {
        self.tokens.get(self.cursor + offset).is_some_and(|token| {
            token.kind == TokenKind::Identifier && self.source.slice(token.span) == Some(word)
        })
    }

    fn option_at(&self, word: &str) -> bool {
        self.contextual_at(0, word)
            && self
                .peek_next()
                .is_some_and(|token| token.kind == TokenKind::Colon)
    }

    fn file_binding_start(&self, command: &str) -> bool {
        self.contextual_at(0, command)
            && self
                .peek_next()
                .is_some_and(|token| token.kind == TokenKind::Identifier)
            && self.contextual_at(2, "from")
            && self
                .tokens
                .get(self.cursor + 3)
                .is_some_and(|token| token.kind == TokenKind::Colon)
    }

    fn read_binding(&mut self, depth: usize, inspect: bool) -> Result<Stmt, Diagnostic> {
        let first = self.advance()?;
        let name_token = self.expect_token(TokenKind::Identifier, "expected read binding name")?;
        let name = self.token_text(name_token)?;
        let from = self.advance()?;
        if name_token.span.end_byte() >= from.span.start_byte() {
            return Err(syntax_error("expected space before from:", from.span));
        }
        self.expect_token(TokenKind::Colon, "expected ':' after from")?;
        // Same expression grammar and nesting accounting as named commands.
        let path = self.expression(0, depth + 1, false)?.expr;
        let mut end = path.span;
        let separator = if self.option_at("separator") {
            let label = self.advance()?;
            if end.end_byte() >= label.span.start_byte() {
                return Err(syntax_error("expected space before separator:", label.span));
            }
            self.advance()?; // colon
            let expr = self.expression(0, depth + 1, false)?.expr;
            end = expr.span;
            Some(Box::new(expr))
        } else {
            None
        };

        let sheet = if self.option_at("sheet") {
            let label = self.advance()?;
            if separator.is_some() {
                return Err(syntax_error(
                    "sheet: and separator: cannot be combined",
                    label.span,
                ));
            }
            if end.end_byte() >= label.span.start_byte() {
                return Err(syntax_error("expected space before sheet:", label.span));
            }
            self.advance()?; // colon
            let expr = self.expression(0, depth + 1, false)?.expr;
            end = expr.span;
            Some(Box::new(expr))
        } else {
            None
        };
        if sheet.is_some() && self.option_at("separator") {
            return Err(syntax_error(
                "sheet: and separator: cannot be combined",
                self.peek()?.span,
            ));
        }
        if inspect {
            if self.option_at("columns") {
                return Err(syntax_error(
                    "inspect does not accept columns:; use read for typed tables",
                    self.peek()?.span,
                ));
            }
            return Ok(Stmt {
                kind: StmtKind::Inspect {
                    name,
                    name_span: name_token.span,
                    path: Box::new(path),
                    separator,
                    sheet,
                },
                span: self.join_spans(first.span, end)?,
            });
        }
        if !self.option_at("columns") {
            if sheet.is_some() {
                return Err(syntax_error(
                    "sheet: requires a columns: table declaration",
                    end,
                ));
            }
            if separator.is_some() {
                return Err(syntax_error(
                    "separator: requires a columns: table declaration",
                    end,
                ));
            }
            return Ok(Stmt {
                kind: StmtKind::Read {
                    name,
                    name_span: name_token.span,
                    from_span: from.span,
                    path: Box::new(path),
                },
                span: self.join_spans(first.span, end)?,
            });
        }

        let label = self.advance()?;
        if end.end_byte() >= label.span.start_byte() {
            return Err(syntax_error("expected space before columns:", label.span));
        }
        if depth >= MAX_PARSE_NESTING - 1 {
            return Err(syntax_error("block nesting limit exceeded", label.span));
        }
        self.expect_token(TokenKind::Colon, "expected ':' after columns")?;
        self.expect_token(TokenKind::Newline, "expected newline after columns:")?;
        self.skip_newlines()?;
        self.expect_token(TokenKind::Indent, "expected indented column declarations")?;

        let mut columns = Vec::new();
        self.skip_newlines()?;
        while self.peek()?.kind != TokenKind::Dedent {
            let token = self.peek()?;
            if columns.len() >= crate::table::MAX_COLUMNS {
                return Err(syntax_error(
                    "column declaration limit exceeded",
                    token.span,
                ));
            }
            let type_token = self.expect_token(TokenKind::Identifier, "expected column type")?;
            let kind =
                ScalarType::from_keyword(&self.token_text(type_token)?).ok_or_else(|| {
                    syntax_error(
                        "expected int, float, text or bool column type",
                        type_token.span,
                    )
                })?;
            let column = self.expect_token(TokenKind::Identifier, "expected column name")?;
            let column_name = self.token_text(column)?;
            columns.push(ColumnDecl {
                kind,
                type_span: type_token.span,
                name: column_name,
                name_span: column.span,
            });
            end = column.span;
            let next = self.peek()?;
            if !matches!(next.kind, TokenKind::Newline | TokenKind::Dedent) {
                return Err(syntax_error(
                    "expected one column declaration per line",
                    next.span,
                ));
            }
            self.skip_newlines()?;
        }
        if columns.is_empty() {
            return Err(syntax_error("columns: cannot be empty", label.span));
        }
        self.advance()?; // dedent: same boundary convention as if/for/fn
        Ok(Stmt {
            kind: if let Some(sheet) = sheet {
                StmtKind::ReadTableXlsx {
                    name,
                    name_span: name_token.span,
                    from_span: from.span,
                    path: Box::new(path),
                    sheet,
                    columns,
                }
            } else {
                StmtKind::ReadTable {
                    name,
                    name_span: name_token.span,
                    from_span: from.span,
                    path: Box::new(path),
                    separator,
                    columns,
                }
            },
            span: self.join_spans(first.span, end)?,
        })
    }

    #[inline(never)]
    fn wrapper_binding(&mut self, depth: usize, optional: bool) -> Result<Stmt, Diagnostic> {
        let first = self.advance()?;
        let kind_token = self.expect_token(TokenKind::Identifier, "expected payload type")?;
        let success = ScalarType::from_keyword(&self.token_text(kind_token)?)
            .ok_or_else(|| syntax_error("expected a scalar payload type", kind_token.span))?;
        let kind = if optional {
            WrapperType::Optional(success)
        } else {
            let token = self.expect_token(TokenKind::Identifier, "expected error type")?;
            let failure = ScalarType::from_keyword(&self.token_text(token)?)
                .ok_or_else(|| syntax_error("expected a scalar error type", token.span))?;
            WrapperType::Result { success, failure }
        };
        let name = self.expect_token(TokenKind::Identifier, "expected binding name")?;
        self.expect_token(TokenKind::Assign, "expected '='")?;
        let value = self.rhs(false, depth)?.expr;
        let span = self.join_spans(first.span, value.span)?;
        let (active, payload) = if optional {
            if matches!(&value.kind, ExprKind::Name(name) if name == "none") {
                (false, None)
            } else {
                (true, Some(value))
            }
        } else {
            let ExprKind::Call {
                callee,
                mut args,
                style: CallStyle::Regular,
            } = value.kind
            else {
                return Err(syntax_error(
                    "result requires ok(value) or fail(value)",
                    value.span,
                ));
            };
            if !matches!(callee.as_str(), "ok" | "fail") || args.len() != 1 {
                return Err(syntax_error(
                    "result requires exactly one ok or fail payload",
                    value.span,
                ));
            }
            (callee == "ok", args.pop())
        };
        Ok(Stmt {
            kind: StmtKind::WrapperBinding(Box::new(WrapperBinding {
                kind,
                name: self.token_text(name)?,
                name_span: name.span,
                active,
                payload,
            })),
            span,
        })
    }

    fn nominal_wrapper_binding(
        &mut self,
        depth: usize,
        optional: bool,
    ) -> Result<Stmt, Diagnostic> {
        let first = self.advance()?;
        let kind = self.nominal_wrapper_annotation(optional)?;
        let name = self.expect_token(TokenKind::Identifier, "expected binding name")?;
        self.expect_token(TokenKind::Assign, "expected '='")?;
        let value = self.rhs(false, depth)?.expr;
        let span = self.join_spans(first.span, value.span)?;
        let init = if optional {
            if matches!(&value.kind, ExprKind::Name(name) if name == "none") {
                NominalWrapperInit::None
            } else {
                NominalWrapperInit::PresentOrReturned(value)
            }
        } else if let ExprKind::Call {
            callee,
            mut args,
            style: CallStyle::Regular,
        } = value.kind
        {
            if matches!(callee.as_str(), "ok" | "fail") {
                if args.len() != 1 {
                    return Err(syntax_error(
                        "result requires exactly one payload",
                        value.span,
                    ));
                }
                let payload = args
                    .pop()
                    .ok_or_else(|| syntax_error("missing result payload", value.span))?;
                if callee == "ok" {
                    NominalWrapperInit::Success(payload)
                } else {
                    NominalWrapperInit::Failure(payload)
                }
            } else {
                NominalWrapperInit::Returned(Expr {
                    kind: ExprKind::Call {
                        callee,
                        args,
                        style: CallStyle::Regular,
                    },
                    span: value.span,
                })
            }
        } else {
            return Err(syntax_error(
                "result requires ok(value), fail(value) or a regular function call",
                value.span,
            ));
        };
        Ok(Stmt {
            kind: StmtKind::NominalWrapperBinding(Box::new(NominalWrapperBinding {
                kind,
                name: self.token_text(name)?,
                name_span: name.span,
                init,
            })),
            span,
        })
    }

    fn list_action_start(&self) -> bool {
        let Some(receiver) = self.tokens.get(self.cursor) else {
            return false;
        };
        let Some(dot) = self.tokens.get(self.cursor + 1) else {
            return false;
        };
        let Some(action) = self.tokens.get(self.cursor + 2) else {
            return false;
        };
        let Some(next) = self.tokens.get(self.cursor + 3) else {
            return false;
        };
        if receiver.kind != TokenKind::Identifier
            || dot.kind != TokenKind::Dot
            || action.kind != TokenKind::Identifier
            || receiver.span.end_byte() != dot.span.start_byte()
            || dot.span.end_byte() != action.span.start_byte()
        {
            return false;
        }
        match self.source.slice(action.span) {
            Some("add" | "remove") if next.kind == TokenKind::LeftParen => {
                action.span.end_byte() == next.span.start_byte()
            }
            Some("add") => {
                next.kind == TokenKind::Identifier
                    && action.span.end_byte() < next.span.start_byte()
                    && self
                        .tokens
                        .get(self.cursor + 4)
                        .is_some_and(|token| token.kind == TokenKind::Colon)
                    && self
                        .tokens
                        .get(self.cursor + 5)
                        .is_some_and(|token| token.kind == TokenKind::Newline)
            }
            _ => false,
        }
    }

    fn list_action_statement(&mut self, depth: usize) -> Result<Stmt, Diagnostic> {
        let receiver = self.advance()?;
        self.advance()?; // dot
        let action_token = self.advance()?;
        let action_name = self.token_text(action_token)?;
        let action = match action_name.as_str() {
            "add" => ListActionKind::Add,
            "remove" => ListActionKind::Remove,
            _ => {
                return Err(syntax_error(
                    "expected list action 'add' or 'remove'",
                    action_token.span,
                ));
            }
        };
        if action == ListActionKind::Add && self.model_construction_start() {
            let argument = self.model_construction(depth)?;
            let span = self.join_spans(receiver.span, argument.span)?;
            return Ok(Stmt {
                kind: StmtKind::ListAction {
                    name: self.token_text(receiver)?,
                    name_span: receiver.span,
                    action,
                    action_span: action_token.span,
                    argument,
                },
                span,
            });
        }
        self.advance()?; // left parenthesis
        self.skip_newlines()?;
        if self.peek()?.kind == TokenKind::RightParen {
            return Err(syntax_error(
                "list action expects exactly one argument",
                self.peek()?.span,
            ));
        }
        let argument = self.expression(0, depth + 1, true)?.expr;
        self.skip_newlines()?;
        if self.peek()?.kind == TokenKind::Comma {
            return Err(syntax_error(
                "list action expects exactly one argument",
                self.peek()?.span,
            ));
        }
        let closing = self.expect_token(TokenKind::RightParen, "expected ')'")?;
        Ok(Stmt {
            kind: StmtKind::ListAction {
                name: self.token_text(receiver)?,
                name_span: receiver.span,
                action,
                action_span: action_token.span,
                argument,
            },
            span: self.join_spans(receiver.span, closing.span)?,
        })
    }

    fn statement(&mut self, depth: usize) -> Result<Stmt, Diagnostic> {
        let first = self.peek()?;

        if first.kind == TokenKind::If {
            return self.if_statement(depth);
        }

        if first.kind == TokenKind::For {
            return self.for_statement(depth);
        }

        if first.kind == TokenKind::Fn {
            return self.function_declaration(depth);
        }
        if self.contextual_at(0, "pub")
            && self
                .peek_next()
                .is_some_and(|token| token.kind == TokenKind::Fn)
        {
            self.advance()?;
            let statement = self.function_declaration(depth)?;
            let StmtKind::Function(function) = statement.kind else {
                return Err(syntax_error("expected function declaration", first.span));
            };
            return Ok(Stmt {
                kind: StmtKind::PublicFunction(function),
                span: self.join_spans(first.span, statement.span)?,
            });
        }
        if first.kind == TokenKind::Return {
            return self.return_statement(depth);
        }
        if first.kind == TokenKind::Ask {
            return self.ask_statement(depth);
        }

        let allow_implicit = depth == 1 && self.function_mode == Some(FunctionMode::Advanced);
        if first.kind != TokenKind::Identifier {
            if allow_implicit {
                let value = self.expression(0, depth, false)?;
                return Ok(Stmt {
                    span: value.expr.span,
                    kind: StmtKind::ImplicitReturn(Box::new(value.expr)),
                });
            }
            return Err(syntax_error("expected statement", first.span));
        }

        if self.list_action_start() {
            return self.list_action_statement(depth);
        }

        let optional = self.contextual_at(0, "optional");
        let result = self.contextual_at(0, "result");
        if (optional || result)
            && self
                .tokens
                .get(self.cursor + 1)
                .is_some_and(|token| token.kind == TokenKind::Identifier)
        {
            let payload_token = self.tokens[self.cursor + 1];
            let nominal = ScalarType::from_keyword(&self.token_text(payload_token)?).is_none();
            let binding_count =
                (if optional { 2 } else { 3 }) + usize::from(self.contextual_at(1, "list"));
            if nominal
                && (1..=binding_count).all(|offset| {
                    self.tokens
                        .get(self.cursor + offset)
                        .is_some_and(|token| token.kind == TokenKind::Identifier)
                })
                && self
                    .tokens
                    .get(self.cursor + binding_count + 1)
                    .is_some_and(|token| token.kind == TokenKind::Assign)
            {
                return self.nominal_wrapper_binding(depth, optional);
            }
        }
        let wrapper_count = if self.contextual_at(0, "optional") {
            2
        } else if self.contextual_at(0, "result") {
            3
        } else {
            0
        };
        if wrapper_count != 0
            && (1..=wrapper_count).all(|offset| {
                self.tokens
                    .get(self.cursor + offset)
                    .is_some_and(|token| token.kind == TokenKind::Identifier)
            })
            && self
                .tokens
                .get(self.cursor + wrapper_count + 1)
                .is_some_and(|token| token.kind == TokenKind::Assign)
        {
            return self.wrapper_binding(depth, wrapper_count == 2);
        }

        if self.contextual_at(0, "use")
            && self
                .peek_next()
                .is_some_and(|token| token.kind == TokenKind::Identifier)
        {
            if depth != 0 || self.function_mode.is_some() {
                return Err(syntax_error(
                    "use must be declared at the top level",
                    first.span,
                ));
            }
            self.advance()?;
            let name = self.expect_token(TokenKind::Identifier, "expected module name")?;
            return Ok(Stmt {
                kind: StmtKind::Use(self.token_text(name)?),
                span: self.join_spans(first.span, name.span)?,
            });
        }

        if self.contextual_at(0, "model")
            && self
                .peek_next()
                .is_some_and(|token| token.kind == TokenKind::Identifier)
            && self
                .tokens
                .get(self.cursor + 2)
                .is_some_and(|token| token.kind == TokenKind::Colon)
        {
            return self.model_declaration(depth);
        }

        // The block header, unlike a named command, ends immediately in a newline.
        if self
            .peek_next()
            .is_some_and(|token| token.kind == TokenKind::Identifier)
            && self
                .tokens
                .get(self.cursor + 2)
                .is_some_and(|token| token.kind == TokenKind::Colon)
            && self
                .tokens
                .get(self.cursor + 3)
                .is_some_and(|token| token.kind == TokenKind::Newline)
        {
            return self.model_binding(depth);
        }

        if self.file_binding_start("read") {
            return self.read_binding(depth, false);
        }
        if self.file_binding_start("inspect") {
            return self.read_binding(depth, true);
        }
        // Contextual suffixes, not new keywords or additional arguments.
        if self.contextual_at(0, "show")
            && self
                .peek_next()
                .is_some_and(|token| token.kind == TokenKind::Identifier)
            && (self.contextual_at(2, "columns") || self.contextual_at(2, "sheets"))
        {
            let view = if self.contextual_at(2, "columns") {
                crate::syntax::DocumentView::Columns
            } else {
                crate::syntax::DocumentView::Sheets
            };
            let first = self.advance()?;
            let name_token = self.advance()?;
            let suffix = self.advance()?;
            return Ok(Stmt {
                kind: StmtKind::ShowDocument {
                    name: self.token_text(name_token)?,
                    name_span: name_token.span,
                    view,
                },
                span: self.join_spans(first.span, suffix.span)?,
            });
        }

        // Type prefixes are contextual: a scalar followed by NAME =, or
        // list ELEMENT NAME =. No change to the legacy NAME = grammar.
        let explicit_list = self.contextual_at(0, "list")
            && self
                .tokens
                .get(self.cursor + 1)
                .is_some_and(|token| token.kind == TokenKind::Identifier)
            && self
                .tokens
                .get(self.cursor + 2)
                .is_some_and(|token| token.kind == TokenKind::Identifier)
            && self
                .tokens
                .get(self.cursor + 3)
                .is_some_and(|token| token.kind == TokenKind::Assign);
        let annotation = if explicit_list {
            self.advance()?;
            let element = self.peek()?;
            if ScalarType::from_keyword(&self.token_text(element)?).is_none() {
                self.advance()?;
                let name = self.expect_token(TokenKind::Identifier, "expected model list name")?;
                self.expect_token(TokenKind::Assign, "expected '=' after model list name")?;
                let value = self.rhs(false, depth)?.expr;
                let span = self.join_spans(first.span, value.span)?;
                if matches!(
                    &value.kind,
                    ExprKind::Call {
                        style: CallStyle::Regular,
                        ..
                    } | ExprKind::Name(_)
                        | ExprKind::ModelField(_)
                        | ExprKind::Index { .. }
                ) {
                    return Ok(Stmt {
                        kind: StmtKind::ModelValueBinding(Box::new(ModelValueBinding {
                            list: true,
                            model: self.token_text(element)?,
                            model_span: element.span,
                            name: self.token_text(name)?,
                            name_span: name.span,
                            value,
                        })),
                        span,
                    });
                }
                let ExprKind::List(items) = value.kind else {
                    return Err(syntax_error(
                        "model list requires a list literal, a function call or an existing list",
                        value.span,
                    ));
                };
                return Ok(Stmt {
                    kind: StmtKind::ModelListBinding(Box::new(ModelListBinding {
                        model: self.token_text(element)?,
                        model_span: element.span,
                        name: self.token_text(name)?,
                        name_span: name.span,
                        items,
                    })),
                    span,
                });
            }
            Some(self.signature_annotation(first)?)
        } else if self
            .peek_next()
            .is_some_and(|token| token.kind == TokenKind::Identifier)
            && self
                .tokens
                .get(self.cursor + 2)
                .is_some_and(|token| token.kind == TokenKind::Assign)
        {
            let annotation =
                ScalarType::from_keyword(&self.token_text(first)?).map(TypeAnnotation::Scalar);
            if annotation.is_some() {
                self.advance()?;
            } else {
                // The approved assignment form receives an existing model
                // returned by a function. The indented constructor is unchanged.
                self.advance()?;
                let name =
                    self.expect_token(TokenKind::Identifier, "expected model binding name")?;
                self.expect_token(TokenKind::Assign, "expected '=' after model binding name")?;
                let value = self.rhs(false, depth)?.expr;
                if !matches!(
                    &value.kind,
                    ExprKind::Call {
                        style: CallStyle::Regular,
                        ..
                    } | ExprKind::Name(_)
                        | ExprKind::ModelField(_)
                        | ExprKind::Index { .. }
                ) {
                    return Err(syntax_error(
                        "expected a model-returning function call or an existing model",
                        value.span,
                    ));
                }
                let span = self.join_spans(first.span, value.span)?;
                return Ok(Stmt {
                    kind: StmtKind::ModelValueBinding(Box::new(ModelValueBinding {
                        list: false,
                        model: self.token_text(first)?,
                        model_span: first.span,
                        name: self.token_text(name)?,
                        name_span: name.span,
                        value,
                    })),
                    span,
                });
            }
            annotation
        } else {
            None
        };

        if self
            .peek_next()
            .is_some_and(|token| token.kind == TokenKind::Assign)
        {
            let name_token = self.advance()?;
            let name = self.token_text(name_token)?;

            self.advance()?;

            let value = self.rhs(false, depth)?;

            let span = self.join_spans(first.span, value.expr.span)?;

            return Ok(Stmt {
                kind: StmtKind::Binding {
                    annotation,
                    name,
                    name_span: name_token.span,
                    value: value.expr,
                },
                span,
            });
        }

        // In a result expression, 'a - b' is subtraction, not a command
        // with a negative argument. Use f(-b) for such calls.
        let call = self.rhs(!allow_implicit, depth)?;

        // The read/from surface is a binding instruction, analogous to
        // ask. Reuse the generic command grammar, but only at statement
        // position. Its first argument must name a variable, not read it.
        if let ExprKind::NamedCommand {
            callee, options, ..
        } = &call.expr.kind
            && callee == "read"
            && options.iter().any(|option| option.name == "from")
        {
            let span = call.expr.span;
            let ExprKind::NamedCommand {
                first, mut options, ..
            } = call.expr.kind
            else {
                return Err(syntax_error("expected read binding", span));
            };
            let ExprKind::Name(name) = first.kind else {
                return Err(syntax_error(
                    "read requires a variable name before from:",
                    first.span,
                ));
            };
            if options.len() != 1 || options[0].name != "from" {
                return Err(syntax_error(
                    "read binding expects exactly one from: option",
                    span,
                ));
            }
            let option = options
                .pop()
                .ok_or_else(|| syntax_error("missing from: path", span))?;
            return Ok(Stmt {
                kind: StmtKind::Read {
                    name,
                    name_span: first.span,
                    from_span: option.name_span,
                    path: Box::new(option.value),
                },
                span,
            });
        }

        if self.peek()?.kind == TokenKind::Assign {
            let ExprKind::Index { target, index } = call.expr.kind else {
                return Err(syntax_error(
                    "expected indexed variable before '='",
                    call.expr.span,
                ));
            };
            let ExprKind::Name(name) = target.kind else {
                return Err(syntax_error(
                    "indexed assignment requires a variable",
                    target.span,
                ));
            };

            self.advance()?;
            let value = self.rhs(false, depth)?;
            let span = self.join_spans(first.span, value.expr.span)?;
            return Ok(Stmt {
                kind: StmtKind::IndexAssignment {
                    name,
                    name_span: target.span,
                    index,
                    value: value.expr,
                },
                span,
            });
        }

        if !matches!(
            &call.expr.kind,
            ExprKind::Call { .. } | ExprKind::NamedCommand { .. }
        ) {
            if allow_implicit {
                return Ok(Stmt {
                    span: call.expr.span,
                    kind: StmtKind::ImplicitReturn(Box::new(call.expr)),
                });
            }
            return Err(syntax_error("expected binding or call", call.expr.span));
        }

        let span = call.expr.span;

        Ok(Stmt {
            kind: StmtKind::Call(call.expr),
            span,
        })
    }

    fn rhs(&mut self, statement_position: bool, nesting: usize) -> Result<ParsedExpr, Diagnostic> {
        let first = self.peek()?;

        // filter NAME where EXPR is a contextual command form, not a
        // globally reserved keyword or a new expression language.
        if self.contextual_at(0, "filter")
            && self
                .peek_next()
                .is_some_and(|token| token.kind == TokenKind::Identifier)
            && self.contextual_at(2, "where")
        {
            self.advance()?; // filter
            let table = self.advance()?;
            let where_token = self.advance()?;
            if first.span.end_byte() >= table.span.start_byte()
                || table.span.end_byte() >= where_token.span.start_byte()
            {
                return Err(syntax_error(
                    "expected space around where",
                    where_token.span,
                ));
            }
            let predicate = self.expression(0, nesting + 1, false)?;
            let span = self.join_spans(first.span, predicate.expr.span)?;
            let depth = predicate.depth + 1;
            if nesting + depth > MAX_EXPR_DEPTH {
                return Err(syntax_error("expression depth limit exceeded", span));
            }
            return make_expr(
                ExprKind::Filter {
                    table: self.token_text(table)?,
                    table_span: table.span,
                    predicate: Box::new(predicate.expr),
                },
                span,
                depth,
            );
        }

        // Preserve the qualified AI command when a separated argument follows.
        // A bare ai.field is now a model field read, resolved like any other.
        let qualified_ai = self.contextual_at(0, "ai")
            && self
                .peek_next()
                .is_some_and(|token| token.kind == TokenKind::Dot)
            && self
                .tokens
                .get(self.cursor + 2)
                .zip(self.tokens.get(self.cursor + 3))
                .is_some_and(|(name, argument)| {
                    name.kind == TokenKind::Identifier
                        && name.span.end_byte() < argument.span.start_byte()
                        && (is_atom(argument.kind)
                            || matches!(
                                argument.kind,
                                TokenKind::LeftParen
                                    | TokenKind::LeftBracket
                                    | TokenKind::Not
                                    | TokenKind::Minus
                            ))
                });
        let starts_command_argument = self.peek_next().is_some_and(|token| {
            let separated = first.span.end_byte() < token.span.start_byte();

            separated
                && (is_atom(token.kind)
                    || matches!(
                        token.kind,
                        TokenKind::LeftParen | TokenKind::LeftBracket | TokenKind::Not
                    )
                    || (statement_position && token.kind == TokenKind::Minus))
        });

        if first.kind == TokenKind::Identifier && (starts_command_argument || qualified_ai) {
            let callee_token = self.advance()?;
            let callee = if qualified_ai {
                self.ai_command_name(callee_token)?
            } else {
                self.token_text(callee_token)?
            };

            let argument = self.expression(0, nesting + 1, false)?;

            let mut last_span = argument.expr.span;
            let mut depth = argument.depth + 1;
            let mut options = Vec::new();

            // Generic command suffix: NAME followed by a colon and a full
            // expression. Neither the option name nor the callee is a
            // keyword; only the semantic catalog decides which labels exist.
            while self.peek()?.kind == TokenKind::Identifier
                && self
                    .peek_next()
                    .is_some_and(|token| token.kind == TokenKind::Colon)
            {
                let label = self.peek()?;
                if last_span.end_byte() >= label.span.start_byte() {
                    return Err(syntax_error(
                        "expected space before command option",
                        label.span,
                    ));
                }
                if options.len() >= MAX_COMMAND_OPTIONS {
                    return Err(syntax_error("command option limit exceeded", label.span));
                }
                self.advance()?;
                self.advance()?; // colon
                let value = self.expression(0, nesting + 1, false)?;
                depth = depth.max(value.depth + 1);
                last_span = value.expr.span;
                options.push(NamedArgument {
                    name: self.token_text(label)?,
                    name_span: label.span,
                    value: value.expr,
                });
            }

            let span = self.join_spans(callee_token.span, last_span)?;
            let kind = if options.is_empty() && !qualified_ai {
                ExprKind::Call {
                    callee,
                    args: vec![argument.expr],
                    style: CallStyle::Command,
                }
            } else {
                ExprKind::NamedCommand {
                    callee,
                    first: Box::new(argument.expr),
                    options,
                }
            };

            return make_expr(kind, span, depth);
        }

        self.expression(0, nesting, false)
    }

    #[inline(never)]
    fn ai_command_name(&mut self, namespace: Token) -> Result<String, Diagnostic> {
        let dot = self.expect_token(TokenKind::Dot, "expected '.' after ai")?;
        let operation = self.expect_token(TokenKind::Identifier, "expected AI operation name")?;
        if namespace.span.end_byte() != dot.span.start_byte()
            || dot.span.end_byte() != operation.span.start_byte()
            || operation.span.end_byte() >= self.peek()?.span.start_byte()
        {
            return Err(syntax_error(
                "expected ai.operation followed by a space and argument",
                operation.span,
            ));
        }
        Ok(format!("ai.{}", self.token_text(operation)?))
    }

    fn atom(&self, token: Token) -> Result<ParsedExpr, Diagnostic> {
        let kind = match token.kind {
            TokenKind::Integer => ExprKind::Integer(self.token_text(token)?),
            TokenKind::Float => ExprKind::Float(self.token_text(token)?),

            TokenKind::Identifier => ExprKind::Name(self.token_text(token)?),

            TokenKind::Text => decode_text(self.source, token.span)?,

            TokenKind::True | TokenKind::False => ExprKind::Bool(token.kind == TokenKind::True),

            _ => {
                return Err(syntax_error("expected atomic argument", token.span));
            }
        };

        let depth = if matches!(&kind, ExprKind::Interpolated(_)) {
            2
        } else {
            1
        };
        make_expr(kind, token.span, depth)
    }
}

fn is_atom(kind: TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Identifier
            | TokenKind::Integer
            | TokenKind::Float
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
            function_mode: None,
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
        TokenKind::Or => Some((BinaryOp::Or, 1, 2)),
        TokenKind::And => Some((BinaryOp::And, 3, 4)),

        TokenKind::EqualEqual => Some((BinaryOp::Equal, 7, 8)),
        TokenKind::NotEqual => Some((BinaryOp::NotEqual, 7, 8)),

        TokenKind::Less => Some((BinaryOp::Less, 9, 10)),
        TokenKind::LessEqual => Some((BinaryOp::LessEqual, 9, 10)),
        TokenKind::Greater => Some((BinaryOp::Greater, 9, 10)),
        TokenKind::GreaterEqual => Some((BinaryOp::GreaterEqual, 9, 10)),

        TokenKind::Plus => Some((BinaryOp::Add, 11, 12)),
        TokenKind::Minus => Some((BinaryOp::Subtract, 11, 12)),

        TokenKind::Star => Some((BinaryOp::Multiply, 13, 14)),
        TokenKind::Slash => Some((BinaryOp::Divide, 13, 14)),
        TokenKind::Percent => Some((BinaryOp::Remainder, 13, 14)),

        _ => None,
    }
}

fn comparison_level(op: BinaryOp) -> Option<u8> {
    match op {
        BinaryOp::Equal | BinaryOp::NotEqual => Some(7),

        BinaryOp::Less | BinaryOp::LessEqual | BinaryOp::Greater | BinaryOp::GreaterEqual => {
            Some(9)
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

fn decode_text(source: &SourceFile, span: Span) -> Result<ExprKind, Diagnostic> {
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
    let content_start = span.start_byte() + 1;
    let part_span = |start, end| {
        source
            .span(content_start + start, content_start + end)
            .ok_or_else(&invalid)
    };

    let mut literal = String::new();
    let mut parts = Vec::new();
    let mut fields = 0;
    let mut cursor = 0;

    while cursor < content.len() {
        let start = cursor;
        let character = content[cursor..].chars().next().ok_or_else(&invalid)?;
        cursor += character.len_utf8();

        match character {
            '\\' => {
                let escaped = content[cursor..].chars().next().ok_or_else(&invalid)?;
                cursor += escaped.len_utf8();
                let value = match escaped {
                    '"' => '"',
                    '\\' => '\\',
                    'n' => '\n',
                    'r' => '\r',
                    't' => '\t',
                    _ => return Err(invalid()),
                };
                literal.push(value);
            }

            '{' if content.as_bytes().get(cursor) == Some(&b'{') => {
                cursor += 1;
                literal.push('{');
            }

            '}' if content.as_bytes().get(cursor) == Some(&b'}') => {
                cursor += 1;
                literal.push('}');
            }

            '{' => {
                let Some(relative_end) = content[cursor..].find('}') else {
                    return Err(syntax_error(
                        "unclosed interpolation field",
                        part_span(start, content.len())?,
                    ));
                };
                let end = cursor + relative_end;
                let field_span = part_span(start, end + 1)?;
                let name = &content[cursor..end];
                let mut bytes = name.bytes();
                let valid_name = bytes
                    .next()
                    .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
                    && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');

                if !valid_name
                    || matches!(
                        name,
                        "true"
                            | "false"
                            | "if"
                            | "else"
                            | "for"
                            | "in"
                            | "and"
                            | "or"
                            | "not"
                            | "fn"
                            | "return"
                            | "ask"
                    )
                {
                    return Err(syntax_error(
                        "expected variable name in interpolation",
                        field_span,
                    ));
                }
                if fields >= MAX_INTERPOLATION_FIELDS {
                    return Err(syntax_error(
                        "interpolation field limit exceeded",
                        field_span,
                    ));
                }
                fields += 1;

                if !literal.is_empty() {
                    parts.push(TextPart::Literal(std::mem::take(&mut literal)));
                }
                parts.push(TextPart::Value(Expr {
                    kind: ExprKind::Name(name.to_string()),
                    span: part_span(cursor, end)?,
                }));
                cursor = end + 1;
            }

            '}' => {
                return Err(syntax_error(
                    "unmatched '}' in text; use '}}' for a literal brace",
                    part_span(start, cursor)?,
                ));
            }

            _ => literal.push(character),
        }
    }

    if fields == 0 {
        return Ok(ExprKind::Text(literal));
    }

    if !literal.is_empty() {
        parts.push(TextPart::Literal(literal));
    }

    Ok(ExprKind::Interpolated(parts))
}

#[cfg(test)]
mod tests {
    #[test]
    fn parses_if_without_else() {
        let program = parse_program_text("if true:\n    show 1\nshow 2").unwrap();

        assert_eq!(program.statements.len(), 2);

        let StmtKind::If {
            branches,
            else_body,
        } = &program.statements[0].kind
        else {
            panic!("expected conditional");
        };

        assert_eq!(branches.len(), 1);
        assert_eq!(branches[0].1.len(), 1);
        assert!(else_body.is_none());
    }

    #[test]
    fn parses_else_if_chain() {
        let program = parse_program_text(
            "if false:\n    show 1\nelse if true:\n    show 2\nelse:\n    show 3",
        )
        .unwrap();

        let StmtKind::If {
            branches,
            else_body,
        } = &program.statements[0].kind
        else {
            panic!("expected conditional");
        };

        assert_eq!(branches.len(), 2);
        assert_eq!(branches[0].1.len(), 1);
        assert_eq!(branches[1].1.len(), 1);
        assert_eq!(else_body.as_ref().unwrap().len(), 1);
    }

    #[test]
    fn parses_nested_conditions() {
        let program = parse_program_text(
            "if true:\n    if false:\n        show 1\n    else:\n        show 2",
        )
        .unwrap();

        let StmtKind::If { branches, .. } = &program.statements[0].kind else {
            panic!("expected conditional");
        };

        assert!(matches!(&branches[0].1[0].kind, StmtKind::If { .. }));
    }

    #[test]
    fn accepts_conditional_with_comments_and_eof() {
        assert!(parse_program_text("if true:\n    # comentario\n\n    show 1").is_ok());
    }

    #[test]
    fn rejects_malformed_conditional_blocks() {
        for text in [
            "if true",
            "if true:",
            "if true:\nshow 1",
            "if:\n    show 1",
            "if true: show 1",
            "if true:\n    # comentario",
        ] {
            assert!(
                parse_program_text(text).is_err(),
                "unexpected valid program: {text:?}"
            );
        }
    }

    #[test]
    fn rejects_orphan_else_and_unexpected_indent() {
        for text in [
            "else:\n    show 1",
            "else if true:\n    show 1",
            "    show 1",
            "if true:\n    show 1\nelse:\n    show 2\nelse:\n    show 3",
        ] {
            assert!(parse_program_text(text).is_err());
        }
    }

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
                        annotation: None,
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

    #[test]
    fn respects_logical_operator_precedence() {
        let expr = parse("true or false and not 1 == 2").unwrap();

        let ExprKind::Binary {
            op: BinaryOp::Or,
            right,
            ..
        } = expr.kind
        else {
            panic!("expected or");
        };

        let ExprKind::Binary {
            op: BinaryOp::And,
            right,
            ..
        } = right.kind
        else {
            panic!("expected and");
        };

        let ExprKind::Unary {
            op: UnaryOp::Not,
            operand,
        } = right.kind
        else {
            panic!("expected not");
        };

        assert!(matches!(
            operand.kind,
            ExprKind::Binary {
                op: BinaryOp::Equal,
                ..
            }
        ));

        let expr = parse("not true and false").unwrap();
        let ExprKind::Binary {
            op: BinaryOp::And,
            left,
            ..
        } = expr.kind
        else {
            panic!("expected and");
        };
        assert!(matches!(
            left.kind,
            ExprKind::Unary {
                op: UnaryOp::Not,
                ..
            }
        ));
    }

    #[test]
    fn accepts_logical_command_regular_calls_and_bindings() {
        let argument = command_argument("show not false");
        assert!(matches!(
            argument.kind,
            ExprKind::Unary {
                op: UnaryOp::Not,
                ..
            }
        ));
        assert!(parse_program_text("show(not false)").is_ok());

        let program = parse_program_text("resultado = a and b or not c").unwrap();
        let StmtKind::Binding { value, .. } = &program.statements[0].kind else {
            panic!("expected binding");
        };
        assert!(matches!(
            &value.kind,
            ExprKind::Binary {
                op: BinaryOp::Or,
                ..
            }
        ));
    }

    #[test]
    fn accepts_logical_conditions_and_multiline_groups() {
        assert!(parse_program_text("if true and (not false):\n    show 1").is_ok());
        assert!(parse("(true and\n    not false)").is_ok());
        assert!(parse("not not true").is_ok());
        assert!(parse("true == (not false)").is_ok());
    }

    #[test]
    fn rejects_malformed_logical_expressions_and_reserved_names() {
        for text in [
            "not",
            "and true",
            "true or",
            "true and or false",
            "true == not false",
            "1 < 2 < 3 and true",
        ] {
            let error = parse(text).unwrap_err();
            assert_eq!(error.code, DiagnosticCode::UnexpectedSyntax, "{text}");
        }

        for text in ["and = true", "or = false", "not = true"] {
            assert_eq!(
                parse_program_text(text).unwrap_err().code,
                DiagnosticCode::UnexpectedSyntax
            );
        }
    }

    #[test]
    fn enforces_depth_limit_for_logical_operators() {
        let unary = format!("{}true", "not ".repeat(200));
        let binary = format!("{}true", "true and ".repeat(200));
        for text in [unary, binary] {
            assert_eq!(
                parse(&text).unwrap_err().code,
                DiagnosticCode::UnexpectedSyntax
            );
        }
    }

    #[test]
    fn parses_list_literals_with_spans() {
        let expr = parse("[1, 2 + 3]").unwrap();
        assert_eq!(expr.span.start_byte(), 0);
        assert_eq!(expr.span.end_byte(), 10);
        let ExprKind::List(items) = expr.kind else {
            panic!("expected list");
        };
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].kind, ExprKind::Integer("1".to_string()));
        assert!(matches!(
            items[1].kind,
            ExprKind::Binary {
                op: BinaryOp::Add,
                ..
            }
        ));
        assert!(matches!(parse("[]").unwrap().kind, ExprKind::List(items) if items.is_empty()));
    }

    #[test]
    fn parses_multiline_lists_without_structural_indentation() {
        let program = parse_program_text(
            "if true:\n    x = [\n        1,\n      2\n    ]\n    show x == [1, 2]",
        )
        .unwrap();
        assert_eq!(program.statements.len(), 1);
    }

    #[test]
    fn rejects_malformed_list_literals() {
        for text in ["[1,]", "[1 2]", "[,1]", "[1", "[1)", "[1] [0]"] {
            assert!(parse(text).is_err(), "{text}");
        }
        let nested = format!("{}1{}", "[".repeat(200), "]".repeat(200));
        assert!(parse(&nested).is_err());
    }

    #[test]
    fn recognizes_contextual_type_prefixes() {
        for (keyword, expected) in [
            ("int", ScalarType::Int),
            ("float", ScalarType::Float),
            ("text", ScalarType::Text),
            ("bool", ScalarType::Bool),
        ] {
            let program = parse_program_text(&format!("{keyword} valores = []")).unwrap();
            let StmtKind::Binding {
                annotation,
                name,
                name_span,
                ..
            } = &program.statements[0].kind
            else {
                panic!("expected binding");
            };
            assert_eq!(*annotation, Some(TypeAnnotation::Scalar(expected)));
            assert_eq!(name, "valores");
            assert_eq!(name_span.start_byte(), keyword.len() + 1);
            assert_eq!(program.statements[0].span.start_byte(), 0);
        }
        for keyword in ["string", "str"] {
            assert!(parse_program_text(&format!("{keyword} nomes = []")).is_err());
        }
        assert!(parse_program_text("text = 1\nshow text").is_ok());
    }

    #[test]
    fn enforces_recursive_descent_boundary_for_calls_groups_and_lists() {
        for (opening, closing) in [("custom(", ")"), ("(", ")"), ("[", "]")] {
            let accepted = format!(
                "{}1{}",
                opening.repeat(MAX_PARSE_NESTING - 1),
                closing.repeat(MAX_PARSE_NESTING - 1)
            );
            assert!(parse(&accepted).is_ok(), "{accepted}");

            let rejected = format!(
                "{}1{}",
                opening.repeat(MAX_PARSE_NESTING),
                closing.repeat(MAX_PARSE_NESTING)
            );
            let error = parse(&rejected).unwrap_err();
            assert_eq!(error.code, DiagnosticCode::UnexpectedSyntax);
            assert!(error.message.contains("nesting limit exceeded"));
        }
    }

    #[test]
    fn shares_recursion_budget_between_blocks_and_expressions() {
        fn nested_program(blocks: usize, groups: usize) -> String {
            let mut text = String::new();
            for level in 0..blocks {
                text.push_str(&"    ".repeat(level));
                text.push_str("if true:\n");
            }
            text.push_str(&"    ".repeat(blocks));
            text.push_str(&format!(
                "x = {}1{}",
                "(".repeat(groups),
                ")".repeat(groups)
            ));
            text
        }

        let blocks = MAX_PARSE_NESTING / 2;
        let groups = MAX_PARSE_NESTING - blocks;
        assert!(parse_program_text(&nested_program(blocks, groups - 1)).is_ok());

        let error = parse_program_text(&nested_program(blocks, groups)).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::UnexpectedSyntax);
        assert!(error.message.contains("nesting limit exceeded"));

        assert!(parse_program_text(&nested_program(MAX_PARSE_NESTING - 1, 0)).is_ok());

        let error = parse_program_text(&nested_program(MAX_PARSE_NESTING, 0)).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::UnexpectedSyntax);
        assert!(error.message.contains("block nesting limit exceeded"));
    }

    #[test]
    fn preserves_iterative_arithmetic_chain_depth() {
        let accepted = format!("{}1", "1+".repeat(MAX_EXPR_DEPTH - 1));
        assert!(parse(&accepted).is_ok());

        let rejected = format!("{}1", "1+".repeat(MAX_EXPR_DEPTH));
        let error = parse(&rejected).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::UnexpectedSyntax);
        assert!(error.message.contains("depth limit exceeded"));
    }

    #[test]
    fn executes_near_depth_boundaries() {
        #[derive(Default)]
        struct OutputHost {
            output: String,
        }

        impl crate::RuntimeHost for OutputHost {
            fn emit_output(&mut self, text: &str) -> Result<(), String> {
                self.output.push_str(text);
                Ok(())
            }
        }

        fn execute(case: &str, text: &str) -> String {
            // These are breadcrumbs for diagnosing a native stack overflow.
            // They are captured normally and visible under --nocapture.
            eprintln!("depth regression [{case}]: parse");
            let program = parse_program_text(text).unwrap();
            eprintln!("depth regression [{case}]: lower");
            let lowered = crate::lower_program(program);
            eprintln!("depth regression [{case}]: resolve");
            let resolved = crate::resolve_program(lowered).unwrap();
            eprintln!("depth regression [{case}]: check");
            let checked = crate::check_program(resolved).unwrap();
            let mut host = OutputHost::default();
            eprintln!("depth regression [{case}]: execute");
            crate::run_program(&checked, &mut host, crate::RuntimeLimits::default()).unwrap();
            eprintln!("depth regression [{case}]: completed");
            host.output
        }

        let chain = format!("total = {}1\nshow total", "1+".repeat(MAX_EXPR_DEPTH - 1));
        assert_eq!(
            execute("arithmetic chain", &chain),
            format!("{MAX_EXPR_DEPTH}\n")
        );

        let mut nested = String::from("total = 0\n");
        let blocks = MAX_PARSE_NESTING / 2;
        for level in 0..blocks {
            nested.push_str(&"    ".repeat(level));
            nested.push_str("if true:\n");
        }
        let groups = MAX_PARSE_NESTING - blocks - 1;
        nested.push_str(&"    ".repeat(blocks));
        nested.push_str(&format!(
            "total = {}1{}\n",
            "(".repeat(groups),
            ")".repeat(groups)
        ));
        nested.push_str("show total");
        assert_eq!(execute("nested groups and blocks", &nested), "1\n");
    }

    #[test]
    fn parses_for_blocks_and_following_statements() {
        let program = parse_program_text("for n in [1, 2]:\n    show n\nshow 3").unwrap();
        assert_eq!(program.statements.len(), 2);
        let StmtKind::For {
            name,
            name_span,
            iterable,
            body,
        } = &program.statements[0].kind
        else {
            panic!("expected for");
        };
        assert_eq!(name, "n");
        assert_eq!(name_span.start_byte(), 4);
        assert!(matches!(&iterable.kind, ExprKind::List(items) if items.len() == 2));
        assert_eq!(body.len(), 1);
    }

    #[test]
    fn parses_nested_iteration_and_conditional_blocks() {
        assert!(parse_program_text(
            "for n in [1, 2]:\n    if n > 1:\n        for m in [3, 4]:\n            show n * m\nshow 0"
        ).is_ok());
    }

    #[test]
    fn rejects_invalid_for_headers_and_blocks() {
        for text in [
            "for n [1]:\n    show n",
            "for 1 in [1]:\n    show 1",
            "for n in :\n    show n",
            "for n in [1]\n    show n",
            "for n in [1]: show n",
            "for n in [1]:\nshow n",
            "for = 1",
            "in = 1",
        ] {
            let error = parse_program_text(text).unwrap_err();
            assert_eq!(error.code, DiagnosticCode::UnexpectedSyntax, "{text}");
        }
    }

    #[test]
    fn enforces_shared_nesting_limit_for_iteration() {
        fn loops(depth: usize, groups: usize) -> String {
            let mut text = String::new();
            for level in 0..depth {
                text.push_str(&"    ".repeat(level));
                text.push_str(&format!("for n{level} in [1]:\n"));
            }
            text.push_str(&"    ".repeat(depth));
            text.push_str(&format!(
                "x = {}1{}",
                "(".repeat(groups),
                ")".repeat(groups)
            ));
            text
        }
        let depth = MAX_PARSE_NESTING / 2;
        assert!(parse_program_text(&loops(depth, MAX_PARSE_NESTING - depth - 1)).is_ok());
        assert!(parse_program_text(&loops(depth, MAX_PARSE_NESTING - depth)).is_err());
        assert!(parse_program_text(&loops(MAX_PARSE_NESTING, 0)).is_err());
    }

    #[test]
    fn parses_interpolation_parts_and_utf8_spans() {
        let expr = parse("\"Olá {nome}! {idade}\"").unwrap();
        let ExprKind::Interpolated(parts) = expr.kind else {
            panic!("expected interpolated text");
        };
        assert_eq!(parts.len(), 4);
        assert_eq!(parts[0], TextPart::Literal("Olá ".to_string()));
        let TextPart::Value(name) = &parts[1] else {
            panic!("expected interpolation value");
        };
        assert_eq!(name.kind, ExprKind::Name("nome".to_string()));
        assert_eq!(name.span.start_byte(), 7);
        assert_eq!(name.span.end_byte(), 11);
        assert_eq!(parts[2], TextPart::Literal("! ".to_string()));
        let TextPart::Value(age) = &parts[3] else {
            panic!("expected interpolation value");
        };
        assert_eq!(age.kind, ExprKind::Name("idade".to_string()));
        assert_eq!(age.span.start_byte(), 15);
        assert_eq!(age.span.end_byte(), 20);
    }

    #[test]
    fn decodes_literal_braces_without_creating_interpolation() {
        assert_eq!(
            parse("\"{{nome}} {{}}\"").unwrap().kind,
            ExprKind::Text("{nome} {}".to_string())
        );
    }

    #[test]
    fn rejects_malformed_interpolation_fields() {
        for text in [
            "{",
            "}",
            "{}",
            "{1}",
            "{nome + 1}",
            "{ nome }",
            "{a{b}",
            "{nome",
            "{true}",
            "{if}",
        ] {
            let error = parse(&format!("\"{text}\"")).unwrap_err();
            assert_eq!(error.code, DiagnosticCode::UnexpectedSyntax, "{text}");
            assert!(error.primary_span.is_some());
        }
    }

    #[test]
    fn limits_interpolation_fields() {
        let accepted = format!("\"{}\"", "{x}".repeat(MAX_INTERPOLATION_FIELDS));
        assert!(parse(&accepted).is_ok());
        let rejected = format!("\"{}\"", "{x}".repeat(MAX_INTERPOLATION_FIELDS + 1));
        let error = parse(&rejected).unwrap_err();
        assert_eq!(error.code, DiagnosticCode::UnexpectedSyntax);
    }

    #[test]
    fn parses_indexing_with_precedence_and_spans() {
        let expr = parse("-numeros[1 + 2] * 3").unwrap();
        let ExprKind::Binary {
            op: BinaryOp::Multiply,
            left,
            ..
        } = expr.kind
        else {
            panic!("expected multiplication");
        };
        let ExprKind::Unary {
            op: UnaryOp::Negate,
            operand,
        } = left.kind
        else {
            panic!("expected negation");
        };
        let ExprKind::Index { target, index } = operand.kind else {
            panic!("expected indexed operand");
        };
        assert_eq!(target.kind, ExprKind::Name("numeros".to_string()));
        assert_eq!(target.span.start_byte(), 1);
        assert_eq!(target.span.end_byte(), 8);
        assert_eq!(index.span.start_byte(), 9);
        assert_eq!(index.span.end_byte(), 14);
        assert!(matches!(
            index.kind,
            ExprKind::Binary {
                op: BinaryOp::Add,
                ..
            }
        ));
    }

    #[test]
    fn distinguishes_list_command_arguments_and_indexing() {
        let program =
            parse_program_text("show [1, 2]\nshow [1, 2][0]\nshow numeros[0]\nshow(numeros[0])")
                .unwrap();
        assert_eq!(program.statements.len(), 4);
        for (position, statement) in program.statements.iter().enumerate() {
            let StmtKind::Call(call) = &statement.kind else {
                panic!("expected call");
            };
            let ExprKind::Call { args, .. } = &call.kind else {
                panic!("expected call expression");
            };
            assert_eq!(args.len(), 1);
            if position == 0 {
                assert!(matches!(args[0].kind, ExprKind::List(_)));
            } else {
                assert!(matches!(args[0].kind, ExprKind::Index { .. }));
            }
        }
    }

    #[test]
    fn parses_indexed_assignment_and_multiline_index() {
        let program = parse_program_text("nomes[\n    1\n] = \"Ana\"\nshow nomes[1]").unwrap();
        let StmtKind::IndexAssignment {
            name,
            name_span,
            index,
            value,
        } = &program.statements[0].kind
        else {
            panic!("expected indexed assignment");
        };
        assert_eq!(name, "nomes");
        assert_eq!(name_span.start_byte(), 0);
        assert_eq!(name_span.end_byte(), 5);
        assert_eq!(index.kind, ExprKind::Integer("1".to_string()));
        assert_eq!(value.kind, ExprKind::Text("Ana".to_string()));
        assert_eq!(program.statements.len(), 2);
    }

    #[test]
    fn rejects_malformed_indexing_and_invalid_assignment_targets() {
        for source in [
            "show numeros[]",
            "show numeros[0",
            "show numeros[0, 1]",
            "numeros[0] =",
            "numeros[0][0] = 2",
            "show(numeros[0]) = 1",
            "numeros [0] = 2",
        ] {
            let error = parse_program_text(source).unwrap_err();
            assert_eq!(error.code, DiagnosticCode::UnexpectedSyntax, "{source}");
        }
    }

    #[test]
    fn bounds_indexing_expression_depth() {
        let chain = format!("numeros{}", "[0]".repeat(200));
        assert!(parse(&chain).is_err());
        let nested = format!("{}0{}", "numeros[".repeat(200), "]".repeat(200));
        assert!(parse(&nested).is_err());
    }

    #[test]
    fn parses_simple_functions_with_explicit_return() {
        let program =
            parse_program_text("fn multiplicar(a, b):\n    return a * b\nshow multiplicar(3, 4)")
                .unwrap();
        assert_eq!(program.statements.len(), 2);
        let StmtKind::Function(function) = &program.statements[0].kind else {
            panic!("expected function");
        };
        assert_eq!(function.name, "multiplicar");
        assert_eq!(function.name_span.start_byte(), 3);
        assert_eq!(function.name_span.end_byte(), 14);
        assert_eq!(function.parameters.len(), 2);
        assert_eq!(function.parameters[0].name, "a");
        assert_eq!(function.parameters[1].name, "b");
        assert!(function.parameters.iter().all(|p| p.annotation.is_none()));
        assert_eq!(function.return_type, None);
        let StmtKind::Return(Some(value)) = &function.body[0].kind else {
            panic!("expected explicit return");
        };
        assert!(matches!(
            &value.kind,
            ExprKind::Binary {
                op: BinaryOp::Multiply,
                ..
            }
        ));
    }

    #[test]
    fn parses_advanced_functions_with_prefix_types_and_implicit_return() {
        let program = parse_program_text(
            "fn multiplicar(int a, int b) -> int:\n    a * b\nshow multiplicar(3, 4)",
        )
        .unwrap();
        assert_eq!(program.statements.len(), 2);
        let StmtKind::Function(function) = &program.statements[0].kind else {
            panic!("expected function");
        };
        assert_eq!(
            function.return_type,
            Some(SignatureAnnotation::Data(TypeAnnotation::Scalar(
                ScalarType::Int
            )))
        );
        assert_eq!(
            function.parameters[0].annotation,
            Some(SignatureAnnotation::Data(TypeAnnotation::Scalar(
                ScalarType::Int
            )))
        );
        assert_eq!(
            function.parameters[1].annotation,
            Some(SignatureAnnotation::Data(TypeAnnotation::Scalar(
                ScalarType::Int
            )))
        );
        assert_eq!(function.parameters[0].name, "a");
        let StmtKind::ImplicitReturn(value) = &function.body[0].kind else {
            panic!("expected implicit return");
        };
        assert!(matches!(
            &value.kind,
            ExprKind::Binary {
                op: BinaryOp::Multiply,
                ..
            }
        ));
    }

    #[test]
    fn preserves_subtraction_in_advanced_final_expression() {
        let program = parse_program_text(
            "fn diferenca(int a, int b) -> int:\n    valor = a + 1\n    valor - b",
        )
        .unwrap();
        let StmtKind::Function(function) = &program.statements[0].kind else {
            panic!("expected function");
        };
        assert!(matches!(&function.body[0].kind, StmtKind::Binding { .. }));
        let StmtKind::ImplicitReturn(value) = &function.body[1].kind else {
            panic!("expected implicit return");
        };
        assert!(matches!(
            &value.kind,
            ExprKind::Binary {
                op: BinaryOp::Subtract,
                ..
            }
        ));
    }

    #[test]
    fn parses_final_call_and_literal_in_advanced_functions() {
        for (source, expected_call) in [
            ("fn f(int a) -> int:\n    dobro(a)", true),
            ("fn f(int a) -> int:\n    dobro a", true),
            ("fn f() -> int:\n    -1", false),
        ] {
            let program = parse_program_text(source).unwrap();
            let StmtKind::Function(function) = &program.statements[0].kind else {
                panic!("expected function");
            };
            let StmtKind::ImplicitReturn(value) = &function.body[0].kind else {
                panic!("expected implicit return");
            };
            assert_eq!(matches!(&value.kind, ExprKind::Call { .. }), expected_call);
        }
    }

    #[test]
    fn accepts_typed_multiline_parameters_and_zero_parameter_functions() {
        let program = parse_program_text("fn mensagem(\n    text nome,\n    bool ativo\n) -> text:\n    \"{nome}: {ativo}\"\nfn oi():\n    show \"Oi\"").unwrap();
        assert_eq!(program.statements.len(), 2);
        let StmtKind::Function(function) = &program.statements[0].kind else {
            panic!("expected function");
        };
        assert_eq!(
            function.parameters[0].annotation,
            Some(SignatureAnnotation::Data(TypeAnnotation::Scalar(
                ScalarType::Text
            )))
        );
        assert_eq!(
            function.parameters[1].annotation,
            Some(SignatureAnnotation::Data(TypeAnnotation::Scalar(
                ScalarType::Bool
            )))
        );
        assert_eq!(
            function.return_type,
            Some(SignatureAnnotation::Data(TypeAnnotation::Scalar(
                ScalarType::Text
            )))
        );
        let StmtKind::Function(oi) = &program.statements[1].kind else {
            panic!("expected function");
        };
        assert!(oi.parameters.is_empty());
        assert_eq!(oi.return_type, None);
        assert!(matches!(&oi.body[0].kind, StmtKind::Call(_)));
    }

    #[test]
    fn accepts_explicit_early_returns_and_unit_return_in_simple_functions() {
        let program = parse_program_text(
            "fn f(n):\n    if n >= 0:\n        return n\n    return -n\nfn parar():\n    return",
        )
        .unwrap();
        let StmtKind::Function(function) = &program.statements[0].kind else {
            panic!("expected function");
        };
        let StmtKind::If { branches, .. } = &function.body[0].kind else {
            panic!("expected conditional");
        };
        assert!(matches!(&branches[0].1[0].kind, StmtKind::Return(Some(_))));
        assert!(matches!(&function.body[1].kind, StmtKind::Return(Some(_))));
        let StmtKind::Function(unit) = &program.statements[1].kind else {
            panic!("expected function");
        };
        assert!(matches!(&unit.body[0].kind, StmtKind::Return(None)));
    }

    #[test]
    fn rejects_mixed_annotations_and_unapproved_parameter_syntax() {
        for source in [
            "fn f(int a, b) -> int:\n    a",
            "fn f(a) -> int:\n    a",
            "fn f(int a):\n    return a",
            "fn f(int: a) -> int:\n    a",
            "fn f(a: int) -> int:\n    a",
            "fn f(a,):\n    return a",
            "fn (a):\n    return a",
        ] {
            assert_eq!(
                parse_program_text(source).unwrap_err().code,
                DiagnosticCode::UnexpectedSyntax,
                "{source}"
            );
        }
    }

    #[test]
    fn rejects_returns_and_nested_functions_outside_allowed_contexts() {
        for source in [
            "return 1",
            "if true:\n    return 1",
            "if true:\n    fn f():\n        return 1",
            "fn outer():\n    fn inner():\n        return 1\n    return 1",
            "fn f(int a) -> int:\n    return a",
            "fn f(int a) -> int:\n    if true:\n        return a\n    a",
            "fn f(a):\n    a",
            "if true:\n    pub fn f():\n        return 1",
        ] {
            assert_eq!(
                parse_program_text(source).unwrap_err().code,
                DiagnosticCode::UnexpectedSyntax,
                "{source}"
            );
        }
    }

    #[test]
    fn rejects_nonfinal_implicit_expressions_and_missing_tail() {
        for source in [
            "fn f(int a) -> int:\n    a + 1\n    a",
            "fn f(int a) -> int:\n    a = 1",
            "fn f(int a) -> int:\n    if true:\n        show a",
            "fn f(int a) -> int:\n    if true:\n        a\n    a",
        ] {
            assert_eq!(
                parse_program_text(source).unwrap_err().code,
                DiagnosticCode::UnexpectedSyntax,
                "{source}"
            );
        }
    }

    #[test]
    fn resets_function_context_after_failed_body() {
        let result = report("fn f(int a) -> int:\n    return a\nreturn 1\nreturn 2\n");
        assert!(result.program.is_none());
        assert!(
            result
                .diagnostics
                .iter()
                .any(|d| d.message.contains("advanced functions"))
        );
        assert!(
            result
                .diagnostics
                .iter()
                .any(|d| d.message.contains("only allowed inside a function"))
        );
    }

    #[test]
    fn limits_function_parameter_count() {
        let parameters = (0..MAX_FUNCTION_PARAMETERS)
            .map(|n| format!("p{n}"))
            .collect::<Vec<_>>()
            .join(", ");
        let accepted = format!("fn f({parameters}):\n    return p0");
        assert!(parse_program_text(&accepted).is_ok());
        let rejected = format!("fn f({parameters}, extra):\n    return p0");
        let error = parse_program_text(&rejected).unwrap_err();
        assert!(error.message.contains("parameter limit exceeded"));
    }

    #[test]
    fn parses_float_literals_calls_and_explicit_type_prefixes() {
        let program = parse_program_text(
            "float temperatura = -1.25\nfloat medidas = [1.0, 2.50]\nshow 2.5 + 3.0",
        )
        .unwrap();
        let StmtKind::Binding {
            annotation, value, ..
        } = &program.statements[0].kind
        else {
            panic!("expected binding");
        };
        assert_eq!(*annotation, Some(TypeAnnotation::Scalar(ScalarType::Float)));
        let ExprKind::Unary { op, operand } = &value.kind else {
            panic!("expected negation");
        };
        assert_eq!(*op, UnaryOp::Negate);
        assert_eq!(operand.kind, ExprKind::Float("1.25".into()));
        let StmtKind::Binding {
            annotation, value, ..
        } = &program.statements[1].kind
        else {
            panic!("expected binding");
        };
        assert_eq!(*annotation, Some(TypeAnnotation::Scalar(ScalarType::Float)));
        let ExprKind::List(items) = &value.kind else {
            panic!("expected list");
        };
        assert_eq!(items[1].kind, ExprKind::Float("2.50".into()));
        assert!(matches!(&program.statements[2].kind, StmtKind::Call(_)));
        assert!(parse_program_text("fn dobro(float x) -> float:\n    x * 2.0").is_ok());
    }

    #[test]
    fn rejects_exponents_and_separators_in_float_literals() {
        for source in [
            "show 1.2e3",
            "show 1e3",
            "show 1.2E-3",
            "show 1_000.5",
            "show 1.2_5",
            "show 1,5",
        ] {
            assert!(parse_program_text(source).is_err(), "{source}");
        }
    }

    #[test]
    fn parses_all_four_ask_forms_and_preserves_spans() {
        let program = parse_program_text(
            "ask nome\nask int idade\nask float altura = \"Altura: \"\nask ativo = \"Ativo: \"",
        )
        .unwrap();
        assert_eq!(program.statements.len(), 4);
        let expected = [
            ("nome", None, false),
            ("idade", Some(ScalarType::Int), false),
            ("altura", Some(ScalarType::Float), true),
            ("ativo", None, true),
        ];
        for (statement, (expected_name, expected_type, has_prompt)) in
            program.statements.iter().zip(expected)
        {
            let StmtKind::Ask {
                annotation,
                name,
                name_span,
                prompt,
            } = &statement.kind
            else {
                panic!("expected input statement");
            };
            assert_eq!(name, expected_name);
            assert_eq!(*annotation, expected_type);
            assert_eq!(prompt.is_some(), has_prompt);
            assert_eq!(name_span.end_byte() - name_span.start_byte(), name.len());
        }
        assert_eq!(program.statements[0].span.start_byte(), 0);
        assert_eq!(program.statements[0].span.end_byte(), 8);
    }

    #[test]
    fn rejects_invalid_ask_forms_and_reserved_uses() {
        for source in [
            "ask",
            "ask 1",
            "ask nome = ",
            "ask string nome",
            "ask nome \"Pergunta\"",
            "ask nome[0]",
            "ask(nome)",
            "nome = ask \"Nome\"",
            "show ask nome",
            "ask = 1",
            "fn ask():\n    return 1",
            "show \"{ask}\"",
        ] {
            assert!(parse_program_text(source).is_err(), "{source}");
        }
        assert!(parse_program_text("ask int\nask int = \"Pergunta: \"").is_ok());
        assert!(parse_program_text("ask nome = (\"Qual \" + \"nome? \")").is_ok());
    }

    #[test]
    fn accepts_ask_in_blocks_and_functions_but_not_as_an_implicit_return() {
        assert!(parse_program_text("if true:\n    ask nome\nfor n in [1]:\n    ask int value\nfn ler() -> int:\n    ask int n\n    n").is_ok());
        assert!(parse_program_text("fn ler() -> int:\n    ask int n").is_err());
    }
}
