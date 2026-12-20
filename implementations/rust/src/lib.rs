#![forbid(unsafe_code)]

mod ast;
mod lexer;
mod number;
mod parser;
mod runtime;

pub use ast::Program;
pub use parser::parse;
pub use runtime::{Event, Session, Value};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    source: u64,
}

impl Span {
    pub(crate) fn new(source: u64, start: usize, end: usize) -> Self {
        Self { start, end, source }
    }
    pub(crate) fn through(self, other: Self) -> Self {
        Self::new(self.source, self.start, other.end)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DiagnosticKind {
    Syntax,
    Runtime,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DiagnosticExcerpt {
    Statement,
    Line,
    CodeLine,
    CodeStatement,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Diagnostic {
    pub kind: DiagnosticKind,
    pub span: Span,
    pub context: Span,
    pub message: String,
    pub excerpt: DiagnosticExcerpt,
    incomplete: bool,
}

impl Diagnostic {
    pub(crate) fn parse(span: Span, message: impl Into<String>) -> Self {
        Self {
            kind: DiagnosticKind::Syntax,
            span,
            context: span,
            message: message.into(),
            excerpt: DiagnosticExcerpt::Statement,
            incomplete: false,
        }
    }
    pub(crate) fn runtime(span: Span, message: impl Into<String>) -> Self {
        Self {
            kind: DiagnosticKind::Runtime,
            span,
            context: span,
            message: message.into(),
            excerpt: DiagnosticExcerpt::Statement,
            incomplete: false,
        }
    }
    pub(crate) fn excerpt(mut self, excerpt: DiagnosticExcerpt) -> Self {
        self.excerpt = excerpt;
        self
    }

    pub(crate) fn incomplete(mut self, incomplete: bool) -> Self {
        self.incomplete = incomplete;
        self
    }
}

impl Program {
    pub fn needs_more_input(&self) -> bool {
        matches!(self.0.last(), Some(ast::Item::Invalid(error)) if error.incomplete)
    }
}

/// Report standalone file directives outside comments and Text atoms.
pub fn file_includes(source: &str) -> impl Iterator<Item = (Span, &str)> {
    let tokens = if source.contains("@include") {
        lexer::lex(source, 0, 0).0
    } else {
        Vec::new()
    };
    tokens
        .into_iter()
        .filter(|token| token.kind == lexer::Kind::Include)
        .map(|token| (token.span, token.text["@include".len()..].trim()))
}
