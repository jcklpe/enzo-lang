use crate::{Diagnostic, DiagnosticExcerpt, Span};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Kind {
    Eof,
    Error,
    Title,
    Include,
    Newline,
    Name,
    Number,
    Text,
    Paren,
    CloseParen,
    Bracket,
    CloseBracket,
    Blueprint,
    CloseBlueprint,
    Comma,
    Semi,
    Colon,
    LeftBind,
    RightBind,
    Arrow,
    Dot,
    Plus,
    Minus,
    Star,
    Slash,
    Mod,
    Bang,
    At,
    Lt,
    Le,
    Gt,
    Ge,
    Equal,
    Unequal,
    Invalid,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Token<'s> {
    pub kind: Kind,
    pub span: Span,
    pub text: &'s str,
}

pub(crate) fn lex(
    source: &str,
    offset: usize,
    source_id: u64,
) -> (Vec<Token<'_>>, Vec<Diagnostic>) {
    use Kind::*;
    let mut tokens = Vec::new();
    let mut diagnostics = Vec::new();
    let mut i = 0;
    let bytes = source.as_bytes();
    while i < bytes.len() {
        let start = i;
        let rest = &source[start..];
        let kind = match bytes[i] {
            b' ' | b'\t' | b'\r' => {
                i += 1;
                continue;
            }
            b'\n' => {
                i += 1;
                Newline
            }
            b'@' if rest
                .strip_prefix("@include")
                .is_some_and(|tail| tail.starts_with([' ', '\t']))
                && source[..start]
                    .rsplit('\n')
                    .next()
                    .is_none_or(|line| line.trim().is_empty()) =>
            {
                i += rest.find('\n').unwrap_or(rest.len());
                Include
            }
            b'/' if rest.starts_with("//") => {
                i += rest.find('\n').unwrap_or(rest.len());
                if rest.starts_with("//=")
                    && source[..start]
                        .rsplit('\n')
                        .next()
                        .is_none_or(|line| line.trim().is_empty())
                {
                    Title
                } else {
                    continue;
                }
            }
            b'/' if rest.starts_with("/'") => {
                if let Some(end) = rest[2..].find("'/") {
                    i += 4 + end;
                    continue;
                }
                i += rest.find("\n//=").map_or(rest.len(), |end| end + 1);
                diagnostics.push(
                    Diagnostic::parse(
                        Span::new(source_id, start + offset, i + offset),
                        "unclosed block comment",
                    )
                    .excerpt(DiagnosticExcerpt::Line)
                    .incomplete(i == source.len()),
                );
                Error
            }
            b'"' | b'\'' => {
                let quote = bytes[i];
                i += 1;
                let mut closed = false;
                while i < bytes.len() {
                    if bytes[i] == quote {
                        i += 1;
                        closed = true;
                        break;
                    }
                    if bytes[i] == b'\\' {
                        i += 1;
                    }
                    if i < bytes.len() {
                        i += source[i..].chars().next().unwrap().len_utf8();
                    }
                }
                if closed {
                    Text
                } else {
                    diagnostics.push(
                        Diagnostic::parse(
                            Span::new(source_id, start + offset, i + offset),
                            "unclosed text",
                        )
                        .incomplete(true),
                    );
                    Error
                }
            }
            b'0'..=b'9' => {
                i += 1;
                while bytes.get(i).is_some_and(u8::is_ascii_digit) {
                    i += 1;
                }
                if tokens.last().is_none_or(|t: &Token<'_>| t.kind != Dot)
                    && bytes.get(i) == Some(&b'.')
                    && bytes.get(i + 1).is_some_and(u8::is_ascii_digit)
                {
                    i += 2;
                    while bytes.get(i).is_some_and(u8::is_ascii_digit) {
                        i += 1;
                    }
                }
                Number
            }
            b'$' | b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                i += 1;
                while bytes
                    .get(i)
                    .is_some_and(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
                {
                    if source[i..].starts_with("->") {
                        break;
                    }
                    i += 1;
                }
                Name
            }
            _ => {
                let (width, kind) = match rest.as_bytes() {
                    [b'<', b':', ..] => (2, LeftBind),
                    [b':', b'>', ..] => (2, RightBind),
                    [b'-', b'>', ..] => (2, Arrow),
                    [b'<', b'[', ..] => (2, Blueprint),
                    [b']', b'>', ..] => (2, CloseBlueprint),
                    [b'<', b'=', ..] => (2, Le),
                    [b'>', b'=', ..] => (2, Ge),
                    [b'=', b'=', ..] => (2, Equal),
                    [b'!', b'=', ..] => (2, Unequal),
                    [b'(', ..] => (1, Paren),
                    [b')', ..] => (1, CloseParen),
                    [b'[', ..] => (1, Bracket),
                    [b']', ..] => (1, CloseBracket),
                    [b',', ..] => (1, Comma),
                    [b';', ..] => (1, Semi),
                    [b':', ..] => (1, Colon),
                    [b'.', ..] => (1, Dot),
                    [b'+', ..] => (1, Plus),
                    [b'-', ..] => (1, Minus),
                    [b'*', ..] => (1, Star),
                    [b'/', ..] => (1, Slash),
                    [b'%', ..] => (1, Mod),
                    [b'!', ..] => (1, Bang),
                    [b'@', ..] => (1, At),
                    [b'<', ..] => (1, Lt),
                    [b'>', ..] => (1, Gt),
                    [b'=', ..] => (1, Equal),
                    _ => (rest.chars().next().unwrap().len_utf8(), Invalid),
                };
                i += width;
                kind
            }
        };
        tokens.push(Token {
            kind,
            span: Span::new(source_id, start + offset, i + offset),
            text: &source[start..i],
        });
    }
    tokens.push(Token {
        kind: Eof,
        span: Span::new(source_id, i + offset, i + offset),
        text: "",
    });
    (tokens, diagnostics)
}
