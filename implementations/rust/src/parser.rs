use std::{
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

use crate::{
    Diagnostic, DiagnosticExcerpt, Span,
    ast::{
        Argument, Binary, Expr, ExprKind as E, Fragment, Function, Item, Key, ListItem, Loop,
        Parameter, ParameterValue, Program, Unary,
    },
    lexer::{Kind as K, Token, lex},
};

pub fn parse(source: &str) -> Program {
    static NEXT_SOURCE: AtomicU64 = AtomicU64::new(0);
    let source_id = NEXT_SOURCE.fetch_add(1, Ordering::Relaxed);
    let mut parser = Parser::new(source, 0, source_id);
    let mut items = Vec::new();
    parser.separators(true);
    while !parser.at(K::Eof) {
        let start = parser.peek().span.start;
        if parser.at(K::Title) {
            items.push(Item::Title(parser.advance().text.trim_end().into()));
        } else if parser.at(K::Include) {
            let include = parser.advance();
            items.push(Item::Invalid(
                Diagnostic::parse(
                    include.span,
                    format!(
                        "included file not found: {}",
                        include.text["@include".len()..].trim()
                    ),
                )
                .excerpt(DiagnosticExcerpt::Line),
            ));
        } else {
            match parser.statement() {
                Ok(expr) => items.push(Item::Expression(expr)),
                Err(mut error) => {
                    while !matches!(parser.peek().kind, K::Eof | K::Title | K::Newline) {
                        parser.advance();
                    }
                    if error.excerpt != DiagnosticExcerpt::CodeLine {
                        error.context = Span::new(
                            source_id,
                            start,
                            error.context.end.max(parser.peek().span.start),
                        );
                    }
                    items.push(Item::Invalid(error));
                }
            }
        }
        parser.separators(true);
    }
    Program(items)
}

type Result<T> = std::result::Result<T, Diagnostic>;

struct Parser<'s> {
    tokens: Vec<Token<'s>>,
    source: &'s str,
    offset: usize,
    errors: Vec<Diagnostic>,
    cursor: usize,
    depth: usize,
    spread_end: Option<usize>,
}

impl<'s> Parser<'s> {
    fn new(source: &'s str, offset: usize, source_id: u64) -> Self {
        let (tokens, errors) = lex(source, offset, source_id);
        Self {
            tokens,
            source,
            offset,
            errors,
            cursor: 0,
            depth: 0,
            spread_end: None,
        }
    }

    fn peek(&self) -> Token<'s> {
        self.tokens[self.cursor]
    }
    fn at(&self, kind: K) -> bool {
        self.peek().kind == kind
    }
    fn word(&self, text: &str) -> bool {
        self.at(K::Name) && self.peek().text == text
    }
    fn ahead(&self, n: usize) -> Token<'s> {
        self.tokens[(self.cursor + n).min(self.tokens.len() - 1)]
    }
    fn advance(&mut self) -> Token<'s> {
        let token = self.peek();
        if token.kind != K::Eof {
            self.cursor += 1;
        }
        token
    }
    fn consume(&mut self, kind: K) -> bool {
        if self.at(kind) {
            self.advance();
            true
        } else {
            false
        }
    }
    fn consume_word(&mut self, word: &str) -> bool {
        if self.word(word) {
            self.advance();
            true
        } else {
            false
        }
    }
    fn separators(&mut self, commas: bool) {
        while matches!(self.peek().kind, K::Semi | K::Newline) || (commas && self.at(K::Comma)) {
            self.advance();
        }
    }
    fn newlines(&mut self) {
        while self.consume(K::Newline) {}
    }
    fn expect(&mut self, kind: K, message: &str) -> Result<Token<'s>> {
        if self.at(kind) {
            Ok(self.advance())
        } else {
            Err(self.error(message))
        }
    }
    fn first_line(&self, span: Span) -> Span {
        let start = span.start - self.offset;
        let end = self.source[start..]
            .find('\n')
            .map_or(self.source.len(), |i| start + i);
        let line = &self.source[start..end];
        Span::new(
            span.source,
            span.start,
            span.start + line.find("//").unwrap_or(line.len()),
        )
    }

    fn error(&self, message: impl Into<String>) -> Diagnostic {
        Diagnostic::parse(self.peek().span, message).incomplete(self.at(K::Eof))
    }

    fn statement(&mut self) -> Result<Expr> {
        let checkpoint = self.cursor;
        let mut expr = None;
        if self.at(K::Name) && matches!(self.ahead(1).kind, K::Comma | K::Arrow) {
            let start = self.peek().span;
            if let Ok(names) = self.destructure_names()
                && self.consume(K::Colon)
            {
                let source = self.expression(4)?;
                let span = start.through(source.span);
                let Some((source, reference)) = destructure_source(source) else {
                    return Err(Diagnostic::parse(span, "expected a List followed by []"));
                };
                expr = Some(Expr::new(
                    E::Destructure {
                        source,
                        names,
                        reference,
                    },
                    span,
                ));
            } else {
                self.cursor = checkpoint;
            }
        }
        let expr = match expr {
            Some(expr) => expr,
            None => self.expression(0)?,
        };
        if !self.consume(K::Semi) {
            return Ok(expr);
        }
        let checkpoint = self.cursor;
        self.newlines();
        if self.word("then") {
            self.infix(expr, 0)
        } else {
            self.cursor = checkpoint;
            Ok(expr)
        }
    }

    fn expression(&mut self, minimum: u8) -> Result<Expr> {
        if self.depth == 96 {
            return Err(self.error("expression nesting limit exceeded"));
        }
        self.depth += 1;
        self.newlines();
        let result = self.prefix().and_then(|expr| self.infix(expr, minimum));
        self.depth -= 1;
        result
    }

    fn prefix(&mut self) -> Result<Expr> {
        if self.at(K::Eof) || self.at(K::Title) {
            return Err(self.error("expected an expression"));
        }
        let token = self.advance();
        let kind = match token.kind {
            K::Error => {
                return Err(self
                    .errors
                    .iter()
                    .find(|e| e.span == token.span)
                    .cloned()
                    .unwrap_or_else(|| self.error("invalid token")));
            }
            K::Number if token.text.contains('.') => E::Decimal(
                token
                    .text
                    .parse()
                    .map_err(|_| self.error("invalid number"))?,
            ),
            K::Number => E::Integer(
                token
                    .text
                    .parse()
                    .map_err(|_| Diagnostic::parse(token.span, "invalid integer"))?,
            ),
            K::Text => E::Text(text_fragments(token)),
            K::Name if token.text == "If" => return self.conditional(token),
            K::Name if token.text == "Loop" => return self.loop_expression(token),
            K::Name if matches!(token.text, "end-loop" | "restart-loop") => E::LoopControl {
                restart: token.text == "restart-loop",
            },
            K::Name if matches!(token.text, "Else" | "or") => {
                let name = if token.text == "Else" && self.consume_word("if") {
                    "Else if"
                } else {
                    token.text
                };
                while !matches!(self.peek().kind, K::Comma | K::Newline | K::Eof | K::Title) {
                    self.advance();
                }
                if self.consume(K::Comma) {
                    self.newlines();
                    self.block()?;
                }
                return Ok(Expr::new(
                    E::Invalid(format!("`{name}` without preceding `If`").into()),
                    token.span,
                ));
            }
            K::Name if token.text == "return" => {
                self.expect(K::Paren, "expected '(' after return")?;
                let value = self.expression(0)?;
                self.separators(false);
                let end = self.expect(K::CloseParen, "unmatched parenthesis")?.span;
                return Ok(Expr::new(
                    E::Return(Box::new(value)),
                    token.span.through(end),
                ));
            }
            K::Name if token.text == "not" => {
                let value = self.expression(10)?;
                let span = token.span.through(value.span);
                return Ok(Expr::new(E::Unary(Unary::Not, Box::new(value)), span));
            }
            K::Name if self.word("variants") => return self.variant_group(token),
            K::Name => E::Name(token.text.into()),
            K::Minus | K::At | K::Bang => {
                if token.kind == K::Minus && self.at(K::Minus) {
                    return Err(self.error("double minus not allowed"));
                }
                // A reference or force may include a property path. A subsequent call belongs to the outer expression.
                let parsed = self.expression(if token.kind == K::Minus { 31 } else { 41 });
                let value = parsed.map_err(|mut error| {
                    if matches!(token.kind, K::At | K::Bang)
                        && self
                            .tokens
                            .iter()
                            .any(|t| t.kind == K::CloseParen && t.span == error.span)
                    {
                        error.message = "parse error in Function atom body".into();
                    }
                    error
                })?;
                let span = token.span.through(value.span);
                let kind = match token.kind {
                    K::Bang if !matches!(value.kind, E::Function(_)) => E::Invalid("The `!` sigil for immediate invocation must be followed by a Function atom `(...)`.".into()),
                    K::Minus => E::Unary(Unary::Negate, Box::new(value)),
                    K::At => E::Reference(Box::new(value)),
                    _ => E::Force(Box::new(value)),
                };
                return Ok(Expr::new(kind, span));
            }
            K::Paren => return self.function(token),
            K::Bracket => return self.list(token, false),
            K::Blueprint => return self.list(token, true),
            K::Invalid => {
                return Err(Diagnostic::parse(
                    token.span,
                    format!("unexpected character {:?}", token.text),
                ));
            }
            K::CloseParen => return Err(Diagnostic::parse(token.span, "unmatched parenthesis")),
            K::CloseBracket => return Err(Diagnostic::parse(token.span, "unmatched bracket")),
            _ => return Err(Diagnostic::parse(token.span, "parse error")),
        };
        Ok(Expr::new(kind, token.span))
    }

    fn infix(&mut self, mut left: Expr, minimum: u8) -> Result<Expr> {
        loop {
            let checkpoint = self.cursor;
            self.newlines();
            let token = self.peek();
            let across_newline = self.cursor != checkpoint;
            let precedence = match token.kind {
                K::Dot => 42,
                K::Paren => 40,
                K::Bracket if !across_newline => 40,
                K::Star | K::Slash | K::Mod => 30,
                K::Plus | K::Minus => 20,
                K::Gt if self.spread_end == Some(self.cursor) => 0,
                K::Lt | K::Le | K::Gt | K::Ge | K::Equal | K::Unequal => 10,
                K::Name => match token.text {
                    "and" => 8,
                    "or" => 7,
                    "is" | "less" | "greater" | "at" | "contains" => 10,
                    "then" => 5,
                    _ => 0,
                },
                K::Colon | K::LeftBind | K::RightBind => 3,
                _ => 0,
            };
            if precedence == 0 || precedence < minimum {
                self.cursor = checkpoint;
                return Ok(left);
            }
            self.advance();
            let start = left.span;
            let kind = match token.kind {
                K::Dot => E::Access(Box::new(left), self.access_key()?),
                K::Bracket => {
                    let list = self.list(token, false)?;
                    let E::List(entries) = list.kind else {
                        unreachable!("parsed list")
                    };
                    E::Construct(Box::new(left), entries)
                }
                K::Paren => match self.arguments() {
                    Ok(args) => E::Call(Box::new(left), args),
                    Err(error)
                        if across_newline && error.message == "expected ',' between arguments" =>
                    {
                        self.cursor = checkpoint;
                        return Ok(left);
                    }
                    Err(error) => return Err(error),
                },
                K::Colon | K::LeftBind => {
                    let value = if matches!(
                        self.peek().kind,
                        K::Semi | K::Comma | K::Eof | K::CloseParen | K::Title
                    ) || (self.at(K::Newline) && self.ahead(1).kind == K::Title)
                    {
                        Expr::new(E::Empty, token.span)
                    } else {
                        self.expression(precedence + 1)?
                    };
                    match (left.kind, value.kind) {
                        (E::Construct(target, selectors), E::List(entries))
                            if selectors.is_empty() && token.kind == K::LeftBind =>
                        {
                            E::Restructure { target, entries }
                        }
                        (E::Name(ref name), E::Function(ref function))
                            if !name.starts_with('$')
                                && function.body.iter().any(uses_pipeline_input) =>
                        {
                            return Err(Diagnostic::parse(
                                self.first_line(start),
                                "can't use reserved $this keyname in named function declaration",
                            )
                            .excerpt(DiagnosticExcerpt::CodeLine));
                        }
                        (left_kind, value_kind) => E::Bind {
                            target: Box::new(Expr::new(left_kind, left.span)),
                            value: Box::new(Expr::new(value_kind, value.span)),
                            update: token.kind == K::LeftBind,
                        },
                    }
                }
                K::RightBind => {
                    self.newlines();
                    if self.at(K::Name) && destructure_projection(&left) {
                        let (source, reference) =
                            destructure_source(left).expect("destructure projection");
                        E::Destructure {
                            source,
                            names: self.destructure_names()?,
                            reference,
                        }
                    } else {
                        let target = self.expression(precedence + 1)?;
                        match (target.kind, left.kind) {
                            (E::Construct(target, selectors), E::List(entries))
                                if selectors.is_empty() =>
                            {
                                E::Restructure { target, entries }
                            }
                            (target_kind, left_kind) => E::Bind {
                                target: Box::new(Expr::new(target_kind, target.span)),
                                value: Box::new(Expr::new(left_kind, left.span)),
                                update: true,
                            },
                        }
                    }
                }
                K::Name if token.text == "then" => {
                    E::Pipeline(Box::new(left), Box::new(self.expression(precedence + 1)?))
                }
                _ => {
                    let op = self.binary(token)?;
                    let right = if matches!(op, Binary::And | Binary::Or)
                        && matches!(
                            self.peek().text,
                            "at" | "less" | "greater" | "contains" | "is"
                        )
                        && let E::Binary(_, subject, _) = &left.kind
                    {
                        self.relative_condition((**subject).clone(), precedence + 1)?
                    } else {
                        self.expression(precedence + 1)?
                    };
                    E::Binary(op, Box::new(left), Box::new(right))
                }
            };
            left = Expr::new(kind, start.through(self.tokens[self.cursor - 1].span));
        }
    }

    fn binary(&mut self, token: Token<'_>) -> Result<Binary> {
        use Binary::*;
        Ok(match token.kind {
            K::Plus => Add,
            K::Minus => Subtract,
            K::Star => Multiply,
            K::Slash => Divide,
            K::Mod => Modulo,
            K::Lt => Less,
            K::Le => LessEqual,
            K::Gt => Greater,
            K::Ge => GreaterEqual,
            K::Equal => Equal,
            K::Unequal => Unequal,
            _ => match token.text {
                "and" => And,
                "or" => Or,
                "contains" => Contains,
                "is" if self.consume_word("not") => Unequal,
                "is" if matches!(self.peek().text, "less" | "greater" | "at") => {
                    let op = self.advance();
                    return self.binary(op);
                }
                "is" => Equal,
                "less" | "greater" if self.consume_word("than") => {
                    if token.text == "less" {
                        Less
                    } else {
                        Greater
                    }
                }
                "at" if self.consume_word("most") => LessEqual,
                "at" if self.consume_word("least") => GreaterEqual,
                _ => return Err(self.error("expected comparison operator")),
            },
        })
    }

    fn destructure_names(&mut self) -> Result<Vec<(Rc<str>, Rc<str>)>> {
        let mut names = Vec::new();
        loop {
            self.newlines();
            let name = self.expect(K::Name, "expected destructuring keyname")?;
            if !name.text.starts_with('$') {
                return Err(Diagnostic::parse(
                    name.span,
                    "expected destructuring keyname",
                ));
            }
            let target = if self.consume(K::Arrow) {
                self.expect(K::Name, "expected renamed keyname")?.text
            } else {
                name.text
            };
            names.push((name.text.into(), target.into()));
            if !(self.at(K::Comma) && self.ahead(1).text.starts_with('$')) {
                break;
            }
            self.advance();
        }
        Ok(names)
    }

    fn access_key(&mut self) -> Result<Key> {
        let token = self.advance();
        match token.kind {
            K::Name if token.text.starts_with('$') => Ok(Key::Computed(Box::new(Expr::new(
                E::Name(token.text.into()),
                token.span,
            )))),
            K::Name => Ok(Key::Name(token.text.into())),
            K::Number => token
                .text
                .parse()
                .map(Key::Index)
                .map_err(|_| self.error("invalid list index")),
            K::Paren => self.function(token).map(Box::new).map(Key::Computed),
            K::Minus if self.at(K::Number) => {
                self.advance();
                Ok(Key::Index(0))
            }
            K::Text => Err(Diagnostic::parse(token.span, "can't use text as index")),
            _ => Err(Diagnostic::parse(
                token.span,
                "expected a property or index",
            )),
        }
    }

    fn variant_group(&mut self, name: Token<'s>) -> Result<Expr> {
        self.advance();
        let extend = self.consume_word("include");
        if !extend {
            self.expect(K::Colon, "expected ':' after variants")?;
        }
        let mut variants = Vec::new();
        loop {
            self.newlines();
            let variant = self.expect(K::Name, "expected variant name")?;
            let definition = if self.consume(K::Colon) {
                self.newlines();
                let opening = self.expect(K::Blueprint, "expected blueprint definition")?;
                Some(self.list(opening, true)?)
            } else {
                None
            };
            variants.push((variant.text.into(), definition));
            let checkpoint = self.cursor;
            self.newlines();
            self.consume(K::Comma);
            self.newlines();
            if !(self.consume_word("or") || self.consume_word("and")) {
                self.cursor = checkpoint;
                break;
            }
        }
        Ok(Expr::new(
            E::VariantGroup {
                name: name.text.into(),
                variants,
                extend,
            },
            name.span.through(self.tokens[self.cursor - 1].span),
        ))
    }

    fn block(&mut self) -> Result<Rc<Function>> {
        let open = self.expect(K::Paren, "expected a function atom")?;
        let expr = self.function(open)?;
        let E::Function(mut function) = expr.kind else {
            unreachable!("parsed function")
        };
        let function_body = &function.body;
        let multiline =
            function_body
                .first()
                .zip(function_body.last())
                .is_some_and(|(first, last)| {
                    self.source[first.span.start - self.offset..last.span.start - self.offset]
                        .contains('\n')
                });
        Rc::get_mut(&mut function).expect("new branch").multiline = multiline;
        Ok(function)
    }

    fn conditional(&mut self, open: Token<'s>) -> Result<Expr> {
        let first = self.expression(4)?;
        let either = self.consume_word("either");
        let shared = if either {
            Some(Expr::new(E::Name("$@subject".into()), first.span))
        } else {
            match &first.kind {
                E::Binary(_, left, _) => Some((**left).clone()),
                _ => None,
            }
        };
        let test = if either {
            self.relative_condition(shared.clone().expect("either subject"), 7)?
        } else {
            first.clone()
        };
        self.newlines();
        self.expect(K::Comma, "expected ',' before conditional branch")?;
        self.newlines();
        let mut branches = vec![(test, self.block()?)];
        let mut fallback = None;
        let mut exclusive = true;
        loop {
            let checkpoint = self.cursor;
            self.newlines();
            self.consume(K::Comma);
            self.newlines();
            if self.consume_word("Else") {
                if self.consume_word("if") {
                    let condition = self.expression(4)?;
                    self.expect(K::Comma, "expected ',' before conditional branch")?;
                    self.newlines();
                    branches.push((condition, self.block()?));
                    continue;
                }
                self.consume(K::Comma);
                self.newlines();
                fallback = Some(self.block()?);
            } else if self.consume_word("Otherwise") {
                self.consume(K::Comma);
                self.newlines();
                fallback = Some(self.block()?);
            } else if self.consume_word("or") {
                exclusive = either;
                let condition = if let Some(subject) = &shared {
                    self.relative_condition(subject.clone(), 7)?
                } else {
                    self.expression(4)?
                };
                self.expect(K::Comma, "expected ',' before conditional branch")?;
                self.newlines();
                branches.push((condition, self.block()?));
                continue;
            } else {
                self.cursor = checkpoint;
            }
            break;
        }
        let end = self.tokens[self.cursor - 1].span;
        Ok(Expr::new(
            E::Conditional {
                subject: either.then_some(Box::new(first)),
                branches,
                fallback,
                exclusive,
            },
            open.span.through(end),
        ))
    }

    fn relative_condition(&mut self, subject: Expr, minimum: u8) -> Result<Expr> {
        self.newlines();
        let token = self.advance();
        let operator = self.binary(token)?;
        let right = self.expression(11)?;
        let span = subject.span.through(right.span);
        let mut test = Expr::new(
            E::Binary(operator, Box::new(subject.clone()), Box::new(right)),
            span,
        );
        while matches!(self.peek().text, "and" | "or") {
            let operator = if self.word("and") {
                Binary::And
            } else {
                Binary::Or
            };
            let precedence = if matches!(operator, Binary::And) {
                8
            } else {
                7
            };
            if precedence < minimum {
                break;
            }
            self.advance();
            let right = if matches!(
                self.peek().text,
                "is" | "at" | "less" | "greater" | "contains"
            ) {
                self.relative_condition(subject.clone(), precedence + 1)?
            } else {
                self.expression(precedence + 1)?
            };
            let span = test.span.through(right.span);
            test = Expr::new(E::Binary(operator, Box::new(test), Box::new(right)), span);
        }
        Ok(test)
    }

    fn loop_expression(&mut self, open: Token<'s>) -> Result<Expr> {
        let kind = if self.consume_word("for") {
            let reference = self.consume(K::At);
            let name = self.expect(K::Name, "expected loop variable")?;
            if !self.consume_word("in") {
                return Err(self.error("expected 'in' after loop variable"));
            }
            Loop::For {
                name: name.text.into(),
                source: Box::new(self.expression(4)?),
                reference,
            }
        } else if self.word("while") || self.word("until") {
            let until = self.advance().text == "until";
            Loop::While {
                condition: Box::new(self.expression(4)?),
                until,
            }
        } else {
            Loop::Forever
        };
        self.newlines();
        self.expect(K::Comma, "expected ',' before loop body")?;
        self.newlines();
        let body = self.block()?;
        Ok(Expr::new(
            E::Loop(kind, body),
            open.span.through(self.tokens[self.cursor - 1].span),
        ))
    }

    fn end_of_group(&self) -> bool {
        matches!(self.peek().kind, K::Eof | K::Title)
    }

    fn function(&mut self, open: Token<'s>) -> Result<Expr> {
        let start = self.cursor;
        let mut params: Vec<Parameter> = Vec::new();
        let mut duplicate = None;
        let mut body = Vec::new();
        self.separators(true);
        while !self.at(K::CloseParen) {
            if self.end_of_group() {
                return Err(self.error("unmatched parenthesis"));
            }
            if self.consume_word("param") {
                let name = self.expect(K::Name, "expected parameter name")?;
                self.expect(K::Colon, "expected ':' after parameter name")?;
                let value = self.parameter_value()?;
                if params.iter().any(|other| &*other.name == name.text) && duplicate.is_none() {
                    duplicate = Some(
                        Diagnostic::parse(
                            self.first_line(name.span),
                            format!(
                                "duplicate parameter name '{}' in function definition",
                                name.text
                            ),
                        )
                        .excerpt(DiagnosticExcerpt::CodeLine),
                    );
                }
                params.push(Parameter {
                    name: name.text.into(),
                    value,
                });
            } else {
                body.push(self.statement()?);
            }
            self.separators(true);
        }
        let multiline = self.tokens[start..self.cursor]
            .iter()
            .any(|token| token.kind == K::Newline);
        let end = self.advance().span;
        if let Some(error) = duplicate {
            return Err(error);
        }
        Ok(Expr::new(
            E::Function(Rc::new(Function {
                params,
                body,
                multiline,
            })),
            open.span.through(end),
        ))
    }

    fn parameter_value(&mut self) -> Result<ParameterValue> {
        if matches!(self.peek().kind, K::Semi | K::Comma | K::CloseParen) {
            return Ok(ParameterValue::Required);
        }
        let value = self.expression(4)?;
        if let E::Name(name) = &value.kind
            && !name.starts_with('$')
            && self.consume(K::Colon)
        {
            if !matches!(
                self.peek().kind,
                K::Semi | K::Comma | K::Newline | K::CloseParen | K::Eof | K::Title
            ) {
                return Err(self.error("expected a separator after the parameter type"));
            }
            return Ok(ParameterValue::Typed(name.clone()));
        }
        Ok(ParameterValue::Default(value))
    }

    fn arguments(&mut self) -> Result<Vec<Argument>> {
        let mut args = Vec::new();
        self.newlines();
        while !self.consume(K::CloseParen) {
            if self.end_of_group() {
                return Err(self.error("unmatched parenthesis"));
            }
            let name = if self.at(K::Name)
                && self.peek().text.starts_with('$')
                && self.ahead(1).kind == K::LeftBind
            {
                let name = self.advance().text;
                self.advance();
                Some(name.into())
            } else {
                None
            };
            args.push(Argument {
                name,
                value: self.expression(4)?,
            });
            self.newlines();
            let comma = self.consume(K::Comma);
            self.separators(false);
            if !comma && !self.at(K::CloseParen) {
                return Err(self.error(if self.end_of_group() {
                    "unmatched parenthesis"
                } else {
                    "expected ',' between arguments"
                }));
            }
        }
        Ok(args)
    }

    fn spread_closing_token(&self) -> Option<usize> {
        let mut depth = 0;
        for (i, token) in self.tokens.iter().enumerate().skip(self.cursor) {
            match token.kind {
                K::Paren | K::Bracket | K::Blueprint => depth += 1,
                K::CloseParen | K::CloseBracket | K::CloseBlueprint if depth == 0 => return None,
                K::CloseParen | K::CloseBracket | K::CloseBlueprint => depth -= 1,
                K::Gt if depth == 0 => return Some(i),
                K::Eof | K::Title => return None,
                _ => (),
            }
        }
        None
    }

    fn list(&mut self, open: Token<'s>, blueprint: bool) -> Result<Expr> {
        let mut items = Vec::new();
        let close = if blueprint {
            K::CloseBlueprint
        } else {
            K::CloseBracket
        };
        self.newlines();
        while !self.at(close) {
            if self.at(K::Comma) {
                let message = if items.is_empty() {
                    if self.ahead(1).kind == close {
                        "empty List with just a comma"
                    } else {
                        "excess leading comma"
                    }
                } else if items
                    .iter()
                    .any(|item| matches!(item, ListItem::Entry(Some(_), _)))
                {
                    "extra comma in List"
                } else {
                    "double comma in List"
                };
                return Err(self.error(message));
            }
            if self.end_of_group() || self.at(K::Semi) {
                return Err(self.error("unmatched bracket"));
            }
            if self.consume(K::Lt) {
                let end = self
                    .spread_closing_token()
                    .ok_or_else(|| self.error("unmatched list interpolation"))?;
                let old_end = self.spread_end.replace(end);
                let expr = self.expression(0);
                self.spread_end = old_end;
                let expr = expr?;
                self.expect(K::Gt, "unmatched list interpolation")?;
                items.push(ListItem::Spread(expr));
            } else {
                let name = if self.at(K::Name) && self.ahead(1).kind == K::Colon {
                    let name = self.advance().text;
                    self.advance();
                    Some(Rc::from(name))
                } else {
                    None
                };
                let value = self.expression(4)?;
                if name.is_none() && self.consume(K::Arrow) {
                    let key = self.expect(K::Name, "expected renamed keyname")?;
                    items.push(ListItem::Rename(value, key.text.into()));
                } else {
                    items.push(ListItem::Entry(name, value));
                }
            }
            self.newlines();
            if self.consume(K::Comma) {
                self.newlines();
            } else if self.end_of_group() || self.at(K::Semi) {
                return Err(self.error("unmatched bracket"));
            } else if !self.at(close) {
                return Err(self.error("expected ',' between list entries"));
            }
        }
        Ok(Expr::new(
            if blueprint {
                E::Blueprint(items)
            } else {
                E::List(items)
            },
            open.span.through(self.advance().span),
        ))
    }
}

fn text_fragments(token: Token<'_>) -> Vec<Fragment> {
    let text = &token.text[1..token.text.len() - 1];
    let mut literal = String::new();
    let mut fragments = Vec::new();
    let mut chars = text.char_indices().peekable();
    while let Some((offset, ch)) = chars.next() {
        match ch {
            '\\' => {
                literal.push('\\');
                if let Some((_, escaped)) = chars.next() {
                    literal.push(escaped);
                }
            }
            '<' => {
                if !literal.is_empty() {
                    fragments.push(Fragment::Text(std::mem::take(&mut literal).into()));
                }
                let Some((end, _)) = chars.find(|&(_, ch)| ch == '>') else {
                    fragments.push(Fragment::Invalid);
                    break;
                };
                let code = &text[offset + 1..end];
                let mut parser =
                    Parser::new(code, token.span.start + offset + 2, token.span.source);
                let mut expressions = Vec::new();
                parser.separators(false);
                while !parser.at(K::Eof) {
                    match parser.statement() {
                        Ok(expr) => expressions.push(expr),
                        Err(_) => {
                            expressions.clear();
                            break;
                        }
                    }
                    parser.separators(false);
                }
                if expressions.is_empty() || code.contains('<') {
                    fragments.push(Fragment::Invalid);
                } else {
                    fragments.push(Fragment::Expressions(expressions));
                }
            }
            _ => literal.push(ch),
        }
    }
    if !literal.is_empty() {
        fragments.push(Fragment::Text(literal.into()));
    }
    fragments
}

fn destructure_projection(expr: &Expr) -> bool {
    match &expr.kind {
        E::Construct(_, items) => items.is_empty(),
        E::Reference(target) => destructure_projection(target),
        _ => false,
    }
}

fn destructure_source(expr: Expr) -> Option<(Box<Expr>, bool)> {
    match expr.kind {
        E::Construct(source, items) if items.is_empty() => match source.kind {
            E::Reference(target) => Some((target, true)),
            _ => Some((source, false)),
        },
        E::Reference(target) => destructure_source(*target).map(|(source, _)| (source, true)),
        _ => None,
    }
}

fn uses_pipeline_input(expr: &Expr) -> bool {
    match &expr.kind {
        E::Name(name) => &**name == "$this",
        E::Access(base, key) => uses_pipeline_input(base)
            || matches!(key, Key::Computed(index) if uses_pipeline_input(index)),
        E::Force(value) | E::Return(value) | E::Reference(value) | E::Unary(_, value) => uses_pipeline_input(value),
        E::Bind { target, value, .. } | E::Binary(_, target, value) => uses_pipeline_input(target) || uses_pipeline_input(value),
        E::Call(callee, args) => {
            uses_pipeline_input(callee) || args.iter().any(|arg| uses_pipeline_input(&arg.value))
        }
        E::Pipeline(input, _) => uses_pipeline_input(input),
        E::Conditional { subject, branches, fallback, .. } => subject.as_ref().is_some_and(|expr| uses_pipeline_input(expr))
            || branches.iter().any(|(condition, function)| uses_pipeline_input(condition) || function.body.iter().any(uses_pipeline_input))
            || fallback.as_ref().is_some_and(|function| function.body.iter().any(uses_pipeline_input)),
        E::Text(fragments) => fragments.iter().any(|fragment| matches!(fragment, Fragment::Expressions(items) if items.iter().any(uses_pipeline_input))),
        E::List(items) => items.iter().any(|item| match item {
            ListItem::Entry(_, expr) | ListItem::Spread(expr) | ListItem::Rename(expr, _) => uses_pipeline_input(expr),
        }),
        _ => false,
    }
}
