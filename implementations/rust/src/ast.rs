use std::rc::Rc;

use crate::{Diagnostic, Span, number::Integer};

pub(crate) type Name = Rc<str>;

#[derive(Debug)]
pub struct Program(pub(crate) Vec<Item>);

#[derive(Debug)]
pub(crate) enum Item {
    Expression(Expr),
    Title(Name),
    Invalid(Diagnostic),
}

#[derive(Clone, Debug)]
pub(crate) struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

impl Expr {
    pub fn new(kind: ExprKind, span: Span) -> Self {
        Self { kind, span }
    }
}

#[derive(Clone, Debug)]
pub(crate) enum ExprKind {
    Empty,
    Integer(Integer),
    Decimal(f64),
    Text(Vec<Fragment>),
    Name(Name),
    List(Vec<ListItem>),
    Blueprint(Vec<ListItem>),
    Construct(Box<Expr>, Vec<ListItem>),
    VariantGroup {
        name: Name,
        variants: Vec<(Name, Option<Expr>)>,
        extend: bool,
    },
    Function(Rc<Function>),
    Call(Box<Expr>, Vec<Argument>),
    Access(Box<Expr>, Key),
    Reference(Box<Expr>),
    Force(Box<Expr>),
    Unary(Unary, Box<Expr>),
    Binary(Binary, Box<Expr>, Box<Expr>),
    Bind {
        target: Box<Expr>,
        value: Box<Expr>,
        update: bool,
    },
    Return(Box<Expr>),
    Pipeline(Box<Expr>, Box<Expr>),
    Conditional {
        subject: Option<Box<Expr>>,
        branches: Vec<(Expr, Rc<Function>)>,
        fallback: Option<Rc<Function>>,
        exclusive: bool,
    },
    Loop(Loop, Rc<Function>),
    LoopControl {
        restart: bool,
    },
    Invalid(Name),
    Destructure {
        source: Box<Expr>,
        names: Vec<(Name, Name)>,
        reference: bool,
    },
    Restructure {
        target: Box<Expr>,
        entries: Vec<ListItem>,
    },
}

#[derive(Clone, Debug)]
pub(crate) enum Fragment {
    Text(Name),
    Expressions(Vec<Expr>),
    Invalid,
}

#[derive(Clone, Debug)]
pub(crate) enum ListItem {
    Entry(Option<Name>, Expr),
    Spread(Expr),
    Rename(Expr, Name),
}

#[derive(Clone, Debug)]
pub(crate) enum Key {
    Name(Name),
    Index(usize),
    Computed(Box<Expr>),
}

#[derive(Debug)]
pub(crate) struct Function {
    pub params: Vec<Parameter>,
    pub body: Vec<Expr>,
    pub multiline: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct Argument {
    pub name: Option<Name>,
    pub value: Expr,
}

#[derive(Debug)]
pub(crate) struct Parameter {
    pub name: Name,
    pub value: ParameterValue,
}

#[derive(Debug)]
pub(crate) enum ParameterValue {
    Required,
    Typed(Name),
    Default(Expr),
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Unary {
    Negate,
    Not,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Binary {
    Add,
    Subtract,
    Multiply,
    Divide,
    Modulo,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    Equal,
    Unequal,
    And,
    Or,
    Contains,
}

#[derive(Clone, Debug)]
pub(crate) enum Loop {
    Forever,
    While {
        condition: Box<Expr>,
        until: bool,
    },
    For {
        name: Name,
        source: Box<Expr>,
        reference: bool,
    },
}
