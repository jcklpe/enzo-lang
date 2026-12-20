use std::{borrow::Cow, cmp::Ordering, collections::HashMap, fmt, ops::ControlFlow, rc::Rc};

use crate::{
    Diagnostic, DiagnosticExcerpt, Span,
    ast::{
        Binary, Expr, ExprKind as E, Fragment, Function, Item, Key, ListItem, Loop, Name,
        Parameter, ParameterValue, Program, Unary,
    },
    number::{Integer, Operation, format_decimal},
};

#[derive(Clone, Debug)]
pub struct Value(Data);

#[derive(Clone, Debug)]
enum Data {
    Void,
    Empty(Option<Rc<FieldType>>),
    Integer(Integer),
    Decimal(f64),
    Text(Name),
    List(Rc<Vec<Entry>>),
    Boolean(bool),
    Function(Rc<Closure>),
    Method(Rc<Closure>, Box<Data>),
    Blueprint(Name, Rc<Vec<ListItem>>),
    Instance(Name, Rc<Vec<Entry>>),
    Group(Rc<Group>),
    Variant(Rc<Group>, Name),
    Reference(Location),
    Type(&'static str),
}

#[derive(Clone, Debug)]
struct Entry {
    name: Option<Name>,
    value: Data,
    declaration: Option<Rc<FieldType>>,
}

#[derive(Clone, Debug, PartialEq)]
enum FieldType {
    Atom(&'static str),
    Blueprint(Name),
    VariantGroup(Name),
    Shape(Vec<(Option<Name>, Rc<FieldType>)>),
}

#[derive(Debug)]
struct Closure {
    function: Rc<Function>,
    scope: usize,
}

struct CallArgument<'name> {
    name: Option<&'name str>,
    value: Data,
}

#[derive(Debug)]
struct Group {
    name: Name,
    variants: HashMap<Name, Option<Rc<Vec<ListItem>>>>,
    common: Option<Rc<Vec<ListItem>>>,
}

#[derive(Clone, Debug, PartialEq)]
enum Field {
    Position(usize),
    Named(Name),
}

#[derive(Clone, Debug)]
struct Location {
    scope: usize,
    name: Name,
    path: Vec<Field>,
}

#[derive(Default)]
struct Scope {
    values: HashMap<Name, Data>,
    parent: Option<usize>,
    captured: bool,
}

#[derive(Debug)]
pub enum Event {
    Value(Value),
    Output(Value),
    Title(String),
    Diagnostic(Diagnostic),
}

pub struct Session {
    scopes: Vec<Option<Scope>>,
    free_scopes: Vec<(usize, Scope)>,
    calls: usize,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            scopes: vec![Some(Scope::default())],
            free_scopes: Vec::new(),
            calls: 0,
        }
    }
}

enum Signal {
    Error(Diagnostic),
    Return(Data),
    Stop,
    Loop { span: Span, restart: bool },
}

impl From<Diagnostic> for Signal {
    fn from(error: Diagnostic) -> Self {
        Self::Error(error)
    }
}

type Emit<'a> = dyn FnMut(Event) -> ControlFlow<()> + 'a;

type Eval = Result<Data, Signal>;

impl Session {
    pub fn new() -> Self {
        Self::default()
    }

    /// Run a program in this session, recovering from errors at the next top-level item.
    pub fn execute(&mut self, program: &Program, mut emit: impl FnMut(Event)) {
        self.execute_controlled(program, &mut |event| {
            emit(event);
            ControlFlow::Continue(())
        });
    }

    /// Stop execution if the host cannot accept another event.
    pub fn try_execute<E>(
        &mut self,
        program: &Program,
        mut emit: impl FnMut(Event) -> Result<(), E>,
    ) -> Result<(), E> {
        let mut result = Ok(());
        self.execute_controlled(program, &mut |event| {
            result = emit(event);
            if result.is_ok() {
                ControlFlow::Continue(())
            } else {
                ControlFlow::Break(())
            }
        });
        result
    }

    fn execute_controlled(&mut self, program: &Program, emit: &mut Emit<'_>) {
        for item in &program.0 {
            let event = match item {
                Item::Title(title) => Event::Title(title.to_string()),
                Item::Invalid(error) => Event::Diagnostic(error.clone()),
                Item::Expression(expr) => match self.eval(expr, 0, true, emit) {
                    Ok(value) if value.is_empty() => continue,
                    Ok(value) => Event::Value(Value(value)),
                    Err(Signal::Error(mut error)) => {
                        if error.span.source != expr.span.source {
                            error.span = expr.span;
                            error.context = expr.span;
                        } else if error.excerpt == DiagnosticExcerpt::CodeStatement
                            || (error.excerpt == DiagnosticExcerpt::Statement
                                && !matches!(expr.kind, E::Loop(_, _) | E::Conditional { .. }))
                        {
                            error.context = expr.span;
                        }
                        Event::Diagnostic(error)
                    }
                    Err(Signal::Loop { span, restart }) => {
                        Event::Diagnostic(loop_error(span, restart))
                    }
                    Err(Signal::Return(_)) => Event::Diagnostic(Diagnostic::runtime(
                        expr.span,
                        "return outside a function atom",
                    )),
                    Err(Signal::Stop) => break,
                },
            };
            if emit(event).is_break() {
                break;
            }
        }
        self.collect();
    }

    fn scope(&self, id: usize) -> &Scope {
        self.scopes[id].as_ref().expect("live scope")
    }
    fn scope_mut(&mut self, id: usize) -> &mut Scope {
        self.scopes[id].as_mut().expect("live scope")
    }

    fn child(&mut self, parent: usize) -> usize {
        if let Some((id, mut scope)) = self.free_scopes.pop() {
            scope.parent = Some(parent);
            self.scopes[id] = Some(scope);
            id
        } else {
            let id = self.scopes.len();
            self.scopes.push(Some(Scope {
                parent: Some(parent),
                ..Scope::default()
            }));
            id
        }
    }

    fn capture(&mut self, mut scope: usize) {
        while !self.scope(scope).captured {
            let frame = self.scope_mut(scope);
            frame.captured = true;
            let Some(parent) = frame.parent else {
                break;
            };
            scope = parent;
        }
    }

    fn finish_scope(&mut self, scope: usize) {
        if !self.scope(scope).captured {
            self.recycle_scope(scope);
        }
    }

    fn recycle_scope(&mut self, id: usize) {
        if let Some(mut scope) = self.scopes[id].take() {
            scope.values.clear();
            scope.captured = false;
            self.free_scopes.push((id, scope));
        }
    }

    fn collect(&mut self) {
        fn trace(value: &Data, pending: &mut Vec<usize>) {
            match value {
                Data::Function(function) => pending.push(function.scope),
                Data::Reference(reference) => pending.push(reference.scope),
                Data::Method(closure, receiver) => {
                    pending.push(closure.scope);
                    trace(receiver, pending);
                }
                Data::List(entries) | Data::Instance(_, entries) => {
                    for entry in entries.iter() {
                        trace(&entry.value, pending);
                    }
                }
                _ => (),
            }
        }
        let mut pending = vec![0];
        let mut marked = vec![false; self.scopes.len()];
        while let Some(id) = pending.pop() {
            if std::mem::replace(&mut marked[id], true) {
                continue;
            }
            let scope = self.scope(id);
            pending.extend(scope.parent);
            for value in scope.values.values() {
                trace(value, &mut pending);
            }
        }
        for (id, marked) in marked.into_iter().enumerate() {
            if !marked {
                self.recycle_scope(id);
            }
        }
    }

    fn binding(&self, mut scope: usize, name: &str) -> Option<(usize, &Name, &Data)> {
        let name = qualified(name);
        loop {
            let frame = self.scope(scope);
            if let Some((key, value)) = frame.values.get_key_value(name.as_ref()) {
                return Some((scope, key, value));
            }
            scope = frame.parent?;
        }
    }

    fn eval(&mut self, expr: &Expr, scope: usize, demand: bool, emit: &mut Emit<'_>) -> Eval {
        let span = expr.span;
        let error = |message| Diagnostic::runtime(span, message);
        let result = match &expr.kind {
            E::Empty => Data::Empty(None),
            E::Integer(value) => Data::Integer(value.clone()),
            E::Decimal(value) => Data::Decimal(*value),
            E::Name(name) => {
                let value = self
                    .lookup(scope, name)
                    .ok_or_else(|| error("undefined variable"))?;
                if matches!(value, Data::Function(_) | Data::Method(..)) && !name.starts_with('$') {
                    return Err(error(
                        "expected function reference (@) or function invocation ($)",
                    )
                    .into());
                }
                if matches!(&**name, "$self" | "$this") {
                    self.deref(value, span)?
                } else {
                    value
                }
            }
            E::Text(fragments) => {
                if let [Fragment::Text(text)] = fragments.as_slice() {
                    Data::Text(text.clone())
                } else {
                    let mut text = String::new();
                    for fragment in fragments {
                        match fragment {
                            Fragment::Text(literal) => text.push_str(literal),
                            Fragment::Invalid => {
                                return Err(error("parse error in interpolation").into());
                            }
                            Fragment::Expressions(expressions) => {
                                for item in expressions {
                                    let value =
                                        self.eval(item, scope, true, emit).map_err(|signal| {
                                            match signal {
                                                Signal::Error(_) => Signal::Error(error(
                                                    "parse error in interpolation",
                                                )),
                                                other => other,
                                            }
                                        })?;
                                    match value {
                                        Data::Text(value) => text.push_str(&value),
                                        value if value.is_empty() => (),
                                        other => text.push_str(&Value(other).to_string()),
                                    }
                                }
                            }
                        }
                    }
                    Data::Text(text.into())
                }
            }
            E::Function(function) => {
                self.capture(scope);
                Data::Function(Rc::new(Closure {
                    scope,
                    function: function.clone(),
                }))
            }
            E::Blueprint(fields) => Data::Blueprint("".into(), Rc::new(fields.clone())),
            E::Construct(base, supplied) => {
                let blueprint = self.eval(base, scope, false, emit)?;
                return self.construct(blueprint, supplied, scope, span, emit);
            }
            E::VariantGroup {
                name,
                variants,
                extend,
            } => {
                let mut group = if *extend {
                    let Some(Data::Group(group)) = self.lookup(scope, name) else {
                        return Err(error("cannot extend undefined variant group").into());
                    };
                    Group {
                        name: group.name.clone(),
                        variants: group.variants.clone(),
                        common: group.common.clone(),
                    }
                } else {
                    Group {
                        name: name.clone(),
                        variants: HashMap::new(),
                        common: None,
                    }
                };
                for (variant, definition) in variants {
                    let blueprint = if let Some(Expr {
                        kind: E::Blueprint(fields),
                        ..
                    }) = definition
                    {
                        Some(Rc::new(fields.clone()))
                    } else if let Some(Data::Blueprint(_, fields)) = self.lookup(scope, variant) {
                        Some(fields)
                    } else {
                        None
                    };
                    if variant == name {
                        group.common = blueprint.clone();
                    }
                    group.variants.insert(variant.clone(), blueprint);
                }
                self.scope_mut(scope)
                    .values
                    .insert(canonical(name), Data::Group(Rc::new(group)));
                return Ok(Data::Void);
            }
            E::List(items) => {
                let mut entries = Vec::with_capacity(items.len());
                for item in items {
                    match item {
                        ListItem::Entry(name, value) => {
                            let value = self.eval(value, scope, false, emit)?;
                            if name.as_ref().is_some_and(|name| {
                                entries
                                    .iter()
                                    .any(|entry: &Entry| entry.name.as_ref() == Some(name))
                            }) {
                                return Err(Diagnostic::runtime(
                                    span,
                                    format!("duplicate keyname '${}'", name.as_deref().unwrap()),
                                )
                                .into());
                            }
                            entries.push(Entry {
                                name: name.clone(),
                                value,
                                declaration: None,
                            });
                        }
                        ListItem::Rename(expr, _) => {
                            return Err(Diagnostic::runtime(
                                expr.span,
                                "renaming requires restructuring",
                            )
                            .into());
                        }
                        ListItem::Spread(expr) => {
                            let value = self.eval(expr, scope, true, emit)?;
                            if matches!(expr.kind, E::Integer(_) | E::Decimal(_) | E::Text(_)) {
                                entries.push(Entry {
                                    name: None,
                                    value,
                                    declaration: None,
                                });
                                continue;
                            }
                            let Data::List(spread) = value else {
                                return Err(error("cannot interpolate non-List into a List").into());
                            };
                            entries.extend(spread.iter().cloned());
                        }
                    }
                }
                Data::List(Rc::new(entries))
            }
            E::Reference(target) => {
                if matches!(target.kind, E::Function(_)) {
                    return self.eval(target, scope, false, emit);
                }
                let location = self.location(target, scope, emit)?;
                let value = self.read(&location, span)?.clone();
                if let Data::Function(closure) = value {
                    if location.path.is_empty() {
                        return Ok(Data::Function(closure));
                    }
                    let mut receiver = location;
                    receiver.path.pop();
                    self.capture(receiver.scope);
                    return Ok(Data::Method(closure, Box::new(Data::Reference(receiver))));
                }
                self.capture(location.scope);
                return Ok(Data::Reference(location));
            }
            E::Force(target) => return self.eval(target, scope, true, emit),
            E::Access(base, key) => {
                let value = self.eval(base, scope, false, emit)?;
                let value = self.deref(value, span)?;
                let field = self.field(key, scope, span, emit)?;
                if let (Data::Group(group), Field::Named(name)) = (&value, &field) {
                    if !group.variants.contains_key(&**name) {
                        return Err(Diagnostic::runtime(
                            span,
                            format!("'{name}' not a valid {}", group.name),
                        )
                        .into());
                    }
                    return Ok(Data::Variant(group.clone(), name.clone()));
                }
                let member = if matches!(base.kind, E::Access(..))
                    && matches!(field, Field::Position(_))
                    && !matches!(value, Data::List(_) | Data::Instance(..))
                {
                    return Err(error("List index out of range").into());
                } else {
                    get_field(&value, &field, span)?.clone()
                };
                if let Data::Function(function) = member {
                    let location = self.location(base, scope, emit).ok();
                    let receiver = location.map_or(value, Data::Reference);
                    if let Data::Reference(location) = &receiver {
                        self.capture(location.scope);
                    }
                    Data::Method(function, Box::new(receiver))
                } else {
                    member
                }
            }
            E::Call(callee, args) => {
                if matches!(&callee.kind, E::Name(name) if &**name == "print") {
                    if let Some(name) = args.iter().find_map(|arg| arg.name.as_deref()) {
                        return Err(unknown_named_argument(span, name).into());
                    }
                    for arg in args {
                        let value = self.eval(&arg.value, scope, true, emit)?;
                        emit_output(emit, value)?;
                    }
                    return Ok(Data::Void);
                }
                let callee = self.callee(callee, scope, emit)?;
                let values = args
                    .iter()
                    .map(|arg| {
                        self.eval(
                            &arg.value,
                            scope,
                            matches!(arg.value.kind, E::Function(_)),
                            emit,
                        )
                        .map(|value| CallArgument {
                            name: arg.name.as_deref(),
                            value,
                        })
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                return self.call(callee, values, None, span, emit);
            }
            E::Bind {
                target,
                value,
                update,
            } => {
                let mut value = self.eval(value, scope, false, emit)?;
                if let (E::Name(name), Data::Blueprint(blueprint, fields)) = (&target.kind, &value)
                    && blueprint.is_empty()
                {
                    value = Data::Blueprint(name.clone(), fields.clone());
                }
                if matches!(value, Data::Void) {
                    value = Data::Empty(None);
                }
                self.store(target, value, scope, *update, emit)?;
                return Ok(Data::Void);
            }
            E::Return(value) => return Err(Signal::Return(self.eval(value, scope, true, emit)?)),
            E::Unary(Unary::Not, value) => {
                Data::Boolean(!self.eval(value, scope, true, emit)?.truthy())
            }
            E::Unary(Unary::Negate, value) => match self.eval(value, scope, true, emit)? {
                Data::Integer(number) => Data::Integer(number.negate()),
                Data::Decimal(number) => Data::Decimal(-number),
                _ => return Err(error("arithmetic requires Number atoms").into()),
            },
            E::Binary(op, left, right) => {
                let type_match = matches!(op, Binary::Equal | Binary::Unequal)
                    && matches!(&right.kind, E::Name(name) if &**name == "Function");
                let left = self.eval(left, scope, !type_match, emit)?;
                let left = self.deref(left, span)?;
                if *op == Binary::And && matches!(left, Data::Blueprint(..)) {
                    let right = self.eval(right, scope, false, emit)?;
                    return compose(left, right, span).map_err(Into::into);
                }
                if matches!(op, Binary::And) && !left.truthy() {
                    return Ok(Data::Boolean(false));
                }
                if matches!(op, Binary::Or) && left.truthy() {
                    return Ok(Data::Boolean(true));
                }
                let right = self.eval(right, scope, true, emit)?;
                return binary(*op, left, right, span).map_err(Into::into);
            }
            E::Destructure {
                source,
                names,
                reference,
            } => {
                self.destructure(source, names, *reference, scope, emit)?;
                return Ok(Data::Void);
            }
            E::Restructure { target, entries } => {
                self.restructure(target, entries, scope, emit)?;
                return Ok(Data::Void);
            }
            E::Invalid(message) => return Err(Diagnostic::runtime(span, message.as_ref()).into()),
            E::LoopControl { restart } => {
                return Err(Signal::Loop {
                    span,
                    restart: *restart,
                });
            }
            E::Loop(kind, body) => return self.execute_loop(kind, body, scope, span, emit),
            E::Conditional {
                subject,
                branches,
                fallback,
                exclusive,
            } => {
                let frame = if let Some(subject) = subject {
                    let subject = self.test_value(subject, scope, emit)?;
                    let frame = self.child(scope);
                    self.scope_mut(frame)
                        .values
                        .insert("$@subject".into(), subject);
                    frame
                } else {
                    scope
                };
                let result =
                    self.conditional(branches, fallback.as_deref(), *exclusive, frame, emit);
                if frame != scope {
                    self.finish_scope(frame);
                }
                return result;
            }
            E::Pipeline(input, stage) => return self.pipeline(input, stage, scope, span, emit),
        };
        if demand {
            let result = self.deref(result, span)?;
            if matches!(result, Data::Function(_) | Data::Method(..)) {
                self.call(result, Vec::new(), None, span, emit)
            } else {
                Ok(result)
            }
        } else {
            Ok(result)
        }
    }

    fn lookup(&self, scope: usize, name: &str) -> Option<Data> {
        if let Some((_, _, value)) = self.binding(scope, name) {
            return Some(value.clone());
        }
        Some(match name {
            "Status" => Data::Group(Rc::new(Group {
                name: "Status".into(),
                variants: [("True".into(), None), ("False".into(), None)].into(),
                common: None,
            })),
            "True" => Data::Boolean(true),
            "False" => Data::Boolean(false),
            "Number" => Data::Type("Number"),
            "Text" => Data::Type("Text"),
            "List" => Data::Type("List"),
            "Function" => Data::Type("Function"),
            "Empty" => Data::Empty(None),
            "Typeless" => Data::Type("Typeless"),
            _ => return None,
        })
    }

    fn callee(&mut self, expr: &Expr, scope: usize, emit: &mut Emit<'_>) -> Eval {
        let value = if let E::Name(name) = &expr.kind {
            self.lookup(scope, name)
                .ok_or_else(|| Diagnostic::runtime(expr.span, "undefined variable"))?
        } else {
            self.eval(expr, scope, false, emit)?
        };
        Ok(self.deref(value, expr.span)?)
    }

    fn pipeline(
        &mut self,
        input: &Expr,
        stage: &Expr,
        scope: usize,
        span: Span,
        emit: &mut Emit<'_>,
    ) -> Eval {
        let value = self.eval(input, scope, true, emit)?;
        if let E::Function(function) = &stage.kind {
            if function.body.iter().any(|expr| {
                matches!(
                    expr.kind,
                    E::Binary(
                        Binary::Contains
                            | Binary::Equal
                            | Binary::Unequal
                            | Binary::Less
                            | Binary::LessEqual
                            | Binary::Greater
                            | Binary::GreaterEqual,
                        ..
                    )
                )
            }) {
                return Err(Diagnostic::runtime(span, "comparison word in pipeline")
                    .excerpt(DiagnosticExcerpt::CodeStatement)
                    .into());
            }
            let closure = Rc::new(Closure {
                function: function.clone(),
                scope,
            });
            return self.call(Data::Function(closure), Vec::new(), Some(value), span, emit);
        }

        if !matches!(
            stage.kind,
            E::Name(_)
                | E::Access(..)
                | E::Call(..)
                | E::Conditional { .. }
                | E::Binary(..)
                | E::Reference(_)
                | E::Text(_)
        ) {
            return Err(
                Diagnostic::runtime(span, "pipeline expects function atom after `then`").into(),
            );
        }

        let value = if matches!(value, Data::List(_) | Data::Instance(..))
            && matches!(input.kind, E::Name(_))
        {
            self.location(input, scope, emit)
                .map_or(value, Data::Reference)
        } else {
            value
        };
        let frame = self.child(scope);
        self.scope_mut(frame).values.insert("$this".into(), value);
        let result = self.eval(stage, frame, true, emit);
        self.finish_scope(frame);
        result
    }

    fn construct(
        &mut self,
        blueprint: Data,
        supplied: &[ListItem],
        scope: usize,
        span: Span,
        emit: &mut Emit<'_>,
    ) -> Eval {
        let (name, fields) = match blueprint {
            Data::Blueprint(name, fields) => (name, fields),
            Data::Variant(group, name) => {
                let mut fields = group.common.as_deref().cloned().unwrap_or_default();
                if let Some(Some(extension)) = group.variants.get(&name) {
                    for field in extension.iter() {
                        let ListItem::Entry(Some(name), _) = field else {
                            continue;
                        };
                        if let Some(index) = fields.iter().position(
                            |item| matches!(item, ListItem::Entry(Some(key), _) if key == name),
                        ) {
                            fields[index] = field.clone();
                        } else {
                            fields.push(field.clone());
                        }
                    }
                }
                (format!("{}.{name}", group.name).into(), Rc::new(fields))
            }
            Data::List(_) | Data::Instance(..) if supplied.is_empty() => return Ok(blueprint),
            _ => return Err(Diagnostic::runtime(span, "expected a blueprint").into()),
        };
        let mut entries = Vec::with_capacity(fields.len());
        for field in fields.iter() {
            let ListItem::Entry(Some(name), default) = field else {
                continue;
            };
            let supplied = supplied.iter().find_map(|field| match field {
                ListItem::Entry(Some(key), value)
                    if key.trim_start_matches('$') == name.trim_start_matches('$') =>
                {
                    Some(value)
                }
                _ => None,
            });
            let declaration = self.field_declaration(default, scope);
            let value = match (supplied, &declaration) {
                (None, Some(declaration)) => Data::Empty(Some(declaration.clone())),
                (supplied, declaration) => {
                    let value =
                        self.eval(supplied.unwrap_or(default), scope, supplied.is_some(), emit)?;
                    if let Some(declaration) = declaration {
                        let actual = self.deref(value.clone(), span)?;
                        if actual.is_empty() && !matches!(value, Data::Reference(_)) {
                            Data::Empty(Some(declaration.clone()))
                        } else if declaration.accepts(self, &actual, span)? {
                            value
                        } else {
                            let name = canonical(name);
                            return Err(Diagnostic::runtime(
                                span,
                                format!(
                                    "field '{name}' expects {declaration}, got {}",
                                    declaration.actual_type(&actual)
                                ),
                            )
                            .into());
                        }
                    } else {
                        value
                    }
                }
            };
            entries.push(Entry {
                name: Some(canonical(name)),
                value,
                declaration,
            });
        }
        Ok(Data::Instance(name, Rc::new(entries)))
    }

    fn field_declaration(&self, expr: &Expr, scope: usize) -> Option<Rc<FieldType>> {
        let declaration = match &expr.kind {
            E::Name(name) if !name.starts_with('$') => match self.lookup(scope, name)? {
                Data::Type(name) if name != "Typeless" => FieldType::Atom(name),
                Data::Blueprint(name, _) => FieldType::Blueprint(name),
                Data::Group(group) => FieldType::VariantGroup(group.name.clone()),
                _ => return None,
            },
            E::List(items) if !items.is_empty() => {
                let entries = items
                    .iter()
                    .map(|item| match item {
                        ListItem::Entry(name, expr) => {
                            Some((name.clone(), self.field_declaration(expr, scope)?))
                        }
                        _ => None,
                    })
                    .collect::<Option<Vec<_>>>()?;
                FieldType::Shape(entries)
            }
            _ => return None,
        };
        Some(Rc::new(declaration))
    }

    fn call(
        &mut self,
        callee: Data,
        args: Vec<CallArgument<'_>>,
        input: Option<Data>,
        span: Span,
        emit: &mut Emit<'_>,
    ) -> Eval {
        let (closure, receiver) = match callee {
            Data::Function(closure) => (closure, None),
            Data::Method(closure, receiver) => (closure, Some(*receiver)),
            other => {
                return Err(Diagnostic::runtime(
                    span,
                    format!("{} is not a function", Value(other)),
                )
                .into());
            }
        };
        if self.calls == 48 {
            return Err(Diagnostic::runtime(span, "Maximum recursion depth exceeded").into());
        }
        let function = &closure.function;
        if args.len() > function.params.len() && args.iter().all(|arg| arg.name.is_none()) {
            return Err(Diagnostic::runtime(span, "too many args").into());
        }
        let scope = self.child(closure.scope);
        if let Some(receiver) = receiver {
            self.scope_mut(scope)
                .values
                .insert("$self".into(), receiver);
        }
        if let Some(input) = input {
            self.scope_mut(scope).values.insert("$this".into(), input);
        }
        self.calls += 1;
        let result = self.invoke(function, args, scope, span, emit);
        self.calls -= 1;
        self.finish_scope(scope);
        match result {
            Err(Signal::Return(value)) => Ok(value),
            Err(Signal::Loop {
                span: control,
                restart,
            }) => {
                let context = if function.multiline { control } else { span };
                Err(loop_error(context, restart).into())
            }
            other => other,
        }
    }

    fn invoke(
        &mut self,
        function: &Function,
        args: Vec<CallArgument<'_>>,
        scope: usize,
        span: Span,
        emit: &mut Emit<'_>,
    ) -> Eval {
        let mut args = args.into_iter();
        let mut slots = if args.as_slice().iter().any(|arg| arg.name.is_some()) {
            Some(order_arguments(&function.params, args.by_ref(), span)?.into_iter())
        } else {
            None
        };
        let type_scope = self.scope(scope).parent.expect("function scope");
        for param in &function.params {
            let supplied = if let Some(slots) = &mut slots {
                slots.next().flatten()
            } else {
                args.next().map(|arg| arg.value)
            };
            let value = match (supplied, &param.value) {
                (Some(arg), expectation) => {
                    self.check_argument(&arg, expectation, type_scope, span)?;
                    arg
                }
                (None, ParameterValue::Default(default)) => {
                    self.eval(default, scope, true, emit)?
                }
                (None, _) => {
                    return Err(Diagnostic::runtime(span, "missing necessary params").into());
                }
            };
            self.scope_mut(scope)
                .values
                .insert(canonical(&param.name), value);
        }
        self.block(function, scope, false, emit)
    }

    fn check_argument(
        &self,
        argument: &Data,
        parameter: &ParameterValue,
        type_scope: usize,
        span: Span,
    ) -> Result<(), Diagnostic> {
        let actual = self.deref(argument.clone(), span)?;
        let (expected, matches) = match parameter {
            ParameterValue::Typed(name) => {
                let matches = match self.lookup(type_scope, name) {
                    Some(expected @ (Data::Type(_) | Data::Blueprint(..))) => {
                        expected.equal(&actual)
                    }
                    Some(Data::Group(group)) => match &actual {
                        Data::Variant(actual_group, _) => actual_group.name == group.name,
                        _ => Data::Group(group).equal(&actual),
                    },
                    _ => {
                        return Err(Diagnostic::runtime(
                            span,
                            format!("unknown parameter type '{name}'"),
                        ));
                    }
                };
                (name.as_ref(), matches)
            }
            ParameterValue::Default(default) => {
                let expected = match default.kind {
                    E::Integer(_) | E::Decimal(_) => "Number",
                    E::Text(_) => "Text",
                    E::List(_) => "List",
                    E::Function(_) => "Function",
                    _ => return Ok(()),
                };
                (expected, expected == actual.type_name())
            }
            ParameterValue::Required => return Ok(()),
        };
        if !matches {
            let actual = match &actual {
                Data::Instance(name, _) if matches!(parameter, ParameterValue::Typed(_)) => name,
                _ => actual.type_name(),
            };
            return Err(Diagnostic::runtime(
                span,
                format!("expected argument is a {expected} atom, not a {actual} atom"),
            ));
        }
        Ok(())
    }

    fn block(
        &mut self,
        function: &Function,
        scope: usize,
        show_last: bool,
        emit: &mut Emit<'_>,
    ) -> Eval {
        let mut last = Data::Void;
        for (i, stmt) in function.body.iter().enumerate() {
            let value = self.eval(stmt, scope, true, emit)?;
            if !matches!(value, Data::Void)
                && (show_last || function.multiline || i + 1 < function.body.len())
            {
                emit_output(emit, value.clone())?;
            }
            last = value;
        }
        Ok(if show_last || function.multiline {
            Data::Void
        } else {
            last
        })
    }

    fn test_value(&mut self, condition: &Expr, scope: usize, emit: &mut Emit<'_>) -> Eval {
        if let E::Name(name) = &condition.kind
            && matches!(self.lookup(scope, name), Some(Data::Function(closure)) if closure.function.body.is_empty())
        {
            return Ok(Data::Void);
        }
        self.eval(condition, scope, true, emit)
    }

    fn conditional(
        &mut self,
        branches: &[(Expr, Rc<Function>)],
        fallback: Option<&Function>,
        exclusive: bool,
        scope: usize,
        emit: &mut Emit<'_>,
    ) -> Eval {
        let mut selected = false;
        let mut last = Data::Void;
        let mut matches = branches.iter();
        loop {
            let function = if let Some((condition, function)) = matches.next() {
                if !self.test_value(condition, scope, emit)?.truthy() {
                    continue;
                }
                function.as_ref()
            } else if !selected {
                let Some(fallback) = fallback else {
                    break;
                };
                fallback
            } else {
                break;
            };
            let frame = self.child(scope);
            let result = self.block(function, frame, false, emit);
            self.finish_scope(frame);
            last = result?;
            if exclusive {
                break;
            }
            if !matches!(last, Data::Void) {
                emit_output(emit, last)?;
                last = Data::Void;
            }
            selected = true;
        }
        Ok(last)
    }

    fn execute_loop(
        &mut self,
        kind: &Loop,
        body: &Function,
        scope: usize,
        span: Span,
        emit: &mut Emit<'_>,
    ) -> Eval {
        let mut cursor = 0;
        let source_location = if let Loop::For { source, .. } = kind {
            self.location(source, scope, emit).ok()
        } else {
            None
        };
        let cached_source = if let Loop::For { source, .. } = kind {
            if source_location.is_none() {
                Some(self.eval(source, scope, true, emit)?)
            } else {
                None
            }
        } else {
            None
        };
        loop {
            let mut visited = None;
            let item = match kind {
                Loop::Forever => None,
                Loop::While { condition, until } => {
                    if self.test_value(condition, scope, emit)?.truthy() == *until {
                        break;
                    }
                    None
                }
                Loop::For {
                    name,
                    source,
                    reference,
                } => {
                    let list = if let Some(location) = &source_location {
                        self.deref(self.read(location, source.span)?.clone(), source.span)?
                    } else {
                        cached_source.clone().expect("loop source")
                    };
                    let Data::List(entries) = list else {
                        return Err(Diagnostic::runtime(span, "`For` loop must be over a List")
                            .excerpt(DiagnosticExcerpt::Line)
                            .into());
                    };
                    let Some(entry) = entries.get(cursor) else {
                        break;
                    };
                    cursor += 1;
                    if source_location.is_some() && !reference {
                        visited = Some((entries.len(), entry.value.clone()));
                    }
                    let value = if *reference {
                        let mut location = source_location.clone().ok_or_else(|| {
                            Diagnostic::runtime(
                                source.span,
                                "reference loop requires a List binding",
                            )
                        })?;
                        location.path.push(Field::Position(cursor));
                        Data::Reference(location)
                    } else {
                        entry.value.clone()
                    };
                    Some((canonical(name), value))
                }
            };
            let frame = self.child(scope);
            if let Some((name, item)) = item {
                self.scope_mut(frame).values.insert(name, item);
            }
            let result = self.block(body, frame, true, emit);
            self.finish_scope(frame);
            match result {
                Ok(_) => {
                    if let (Some(origin), Some((previous_len, item))) = (&source_location, visited)
                        && let Data::List(entries) =
                            self.deref(self.read(origin, span)?.clone(), span)?
                        && entries.len() < previous_len
                        && !entries
                            .get(cursor - 1)
                            .is_some_and(|entry| entry.value.equal(&item))
                        && let Some(previous_position) =
                            entries.iter().position(|entry| entry.value.equal(&item))
                    {
                        cursor = previous_position + 1;
                    }
                }
                Err(Signal::Loop { restart: true, .. }) => (),
                Err(Signal::Loop { restart: false, .. }) => break,
                Err(error) => return Err(error),
            }
        }
        Ok(Data::Void)
    }

    fn destructure(
        &mut self,
        source: &Expr,
        names: &[(Name, Name)],
        reference: bool,
        scope: usize,
        emit: &mut Emit<'_>,
    ) -> Result<(), Signal> {
        let span = source.span;
        let value = self.eval(source, scope, true, emit)?;
        let entries = match value {
            Data::List(entries) | Data::Instance(_, entries) => entries,
            _ => return Err(Diagnostic::runtime(span, "expected a List to destructure").into()),
        };
        let mut seen = std::collections::HashSet::new();
        if names.iter().any(|(_, target)| !seen.insert(target)) {
            return Err(
                Diagnostic::runtime(span, "duplicate variable names in destructure").into(),
            );
        }
        if entries.len() < names.len() {
            return Err(Diagnostic::runtime(span, "destructure count mismatch").into());
        }
        let origin = if reference {
            let location = self.location(source, scope, emit)?;
            self.capture(location.scope);
            Some(location)
        } else {
            None
        };
        let mut positions: Vec<_> = names
            .iter()
            .map(|(name, _)| entry_position(&entries, name))
            .collect();
        if positions
            .iter()
            .filter(|position| position.is_some())
            .count()
            * 2
            < names.len()
        {
            positions.fill(None);
        }
        let mut available = (0..entries.len()).filter(|index| !positions.contains(&Some(*index)));
        for ((_, target), position) in names.iter().zip(&positions) {
            let position = position
                .or_else(|| available.next())
                .expect("validated destructure size");
            let entry = &entries[position];
            let key = entry
                .name
                .as_ref()
                .map_or(Field::Position(position + 1), |name| {
                    Field::Named(name.trim_start_matches('$').into())
                });
            let value = if let Some(origin) = &origin {
                let mut location = origin.clone();
                location.path.push(key);
                Data::Reference(location)
            } else {
                entry.value.clone()
            };
            self.scope_mut(scope)
                .values
                .insert(canonical(target), value);
        }
        Ok(())
    }

    fn restructure(
        &mut self,
        target: &Expr,
        inputs: &[ListItem],
        scope: usize,
        emit: &mut Emit<'_>,
    ) -> Result<(), Signal> {
        let span = target.span;
        let location = self.location(target, scope, emit)?;
        let original = self.read(&location, span)?.clone();
        let (blueprint, entries) = match original {
            Data::List(entries) => (None, entries),
            Data::Instance(name, entries) => (Some(name), entries),
            _ => return Err(Diagnostic::runtime(span, "expected a List to restructure").into()),
        };
        let mut updated = entries.as_ref().clone();
        for (i, input) in inputs.iter().enumerate() {
            let (value, name) = match input {
                ListItem::Rename(expr, name) => (expr, Some(name)),
                ListItem::Entry(name, expr) => (
                    expr,
                    name.as_ref().or(match &expr.kind {
                        E::Name(name) => Some(name),
                        _ => None,
                    }),
                ),
                ListItem::Spread(expr) => {
                    return Err(Diagnostic::runtime(
                        expr.span,
                        "interpolation in restructuring is ambiguous",
                    )
                    .into());
                }
            };
            let index = name
                .and_then(|name| entry_position(&updated, name))
                .unwrap_or(i);
            let slot = updated
                .get_mut(index)
                .ok_or_else(|| Diagnostic::runtime(span, "destructure count mismatch"))?;
            let value = self.eval(value, scope, false, emit)?;
            slot.value = if let Some(declaration) = &slot.declaration {
                let actual = self.deref(value.clone(), span)?;
                checked_assignment(self, &slot.value, value, &actual, Some(declaration), span)?
            } else {
                value
            };
        }
        let entries = Rc::new(updated);
        let value = if let Some(name) = blueprint {
            Data::Instance(name, entries)
        } else {
            Data::List(entries)
        };
        self.store(target, value, scope, true, emit)
    }

    fn field(
        &mut self,
        key: &Key,
        scope: usize,
        span: Span,
        emit: &mut Emit<'_>,
    ) -> Result<Field, Signal> {
        match key {
            Key::Name(name) => Ok(Field::Named(name.clone())),
            Key::Index(index) => Ok(Field::Position(*index)),
            Key::Computed(expr) => match self.eval(expr, scope, true, emit)? {
                Data::Integer(number) => Ok(Field::Position(number.to_usize().unwrap_or(0))),
                Data::Text(_) => Err(Diagnostic::runtime(span, "can't use text as index").into()),
                _ => Err(Diagnostic::runtime(span, "List index must be an integer").into()),
            },
        }
    }

    fn location(
        &mut self,
        expr: &Expr,
        scope: usize,
        emit: &mut Emit<'_>,
    ) -> Result<Location, Signal> {
        let span = expr.span;
        match &expr.kind {
            E::Name(name) => {
                let (scope, name, value) = self
                    .binding(scope, name)
                    .ok_or_else(|| Diagnostic::runtime(span, "undefined variable"))?;
                if let Data::Reference(reference) = value {
                    return Ok(reference.clone());
                }
                Ok(Location {
                    scope,
                    name: name.clone(),
                    path: Vec::new(),
                })
            }
            E::Access(base, key) => {
                let mut location = self.location(base, scope, emit)?;
                if let Data::Reference(reference) = self.read(&location, span)? {
                    location = reference.clone();
                }
                location.path.push(self.field(key, scope, span, emit)?);
                Ok(location)
            }
            _ => Err(Diagnostic::runtime(span, "expected a variable or list entry").into()),
        }
    }

    fn read(&self, location: &Location, span: Span) -> Result<&Data, Diagnostic> {
        self.read_slot(location, span).map(|(value, _)| value)
    }

    fn read_slot(
        &self,
        location: &Location,
        span: Span,
    ) -> Result<(&Data, Option<&Rc<FieldType>>), Diagnostic> {
        let mut value = self
            .scope(location.scope)
            .values
            .get(&location.name)
            .ok_or_else(|| Diagnostic::runtime(span, "undefined variable"))?;
        let mut declaration: Option<&Rc<FieldType>> = None;
        for field in &location.path {
            let entry = get_entry(value, field, span)?;
            declaration = entry.declaration.as_ref().or_else(|| {
                declaration.and_then(|declaration| declaration.member(field, entry.name.as_deref()))
            });
            value = &entry.value;
        }
        Ok((value, declaration))
    }

    fn deref(&self, mut value: Data, span: Span) -> Result<Data, Diagnostic> {
        for _ in 0..96 {
            if let Data::Reference(reference) = &value {
                value = self.read(reference, span)?.clone();
            } else {
                return Ok(value);
            }
        }
        Err(Diagnostic::runtime(span, "cyclic reference"))
    }

    fn store(
        &mut self,
        target: &Expr,
        value: Data,
        scope: usize,
        update: bool,
        emit: &mut Emit<'_>,
    ) -> Result<(), Signal> {
        let span = target.span;
        if let E::Name(name) = &target.kind {
            let name = canonical(name);
            if &*name == "$this" {
                return Err(Diagnostic::runtime(span, "cannot declare variable '$this'")
                    .excerpt(DiagnosticExcerpt::Line)
                    .into());
            }
            if !update {
                if self.scope(scope).values.contains_key(&name) {
                    return Err(Diagnostic::runtime(span, format!("{name} already defined")).into());
                }
                self.scope_mut(scope).values.insert(name, value);
                return Ok(());
            }
            if self.binding(scope, &name).is_none() {
                self.scope_mut(scope).values.insert(name, value);
                return Ok(());
            }
        }
        let location = self.location(target, scope, emit)?;
        let (stored, declaration) = self.read_slot(&location, span)?;
        let before = self.deref(stored.clone(), span)?;
        let after = self.deref(value.clone(), span)?;
        let value = checked_assignment(self, &before, value, &after, declaration, span)?;
        let mut slot = self
            .scope_mut(location.scope)
            .values
            .get_mut(&location.name)
            .expect("live binding");
        for field in &location.path {
            slot = get_field_mut(slot, field, span)?;
        }
        *slot = value;
        Ok(())
    }
}

fn order_arguments<'name>(
    params: &[Parameter],
    args: impl IntoIterator<Item = CallArgument<'name>>,
    span: Span,
) -> Result<Vec<Option<Data>>, Diagnostic> {
    let mut slots = vec![None; params.len()];
    let mut next_positional = 0;
    for arg in args {
        let index = if let Some(name) = arg.name {
            params
                .iter()
                .position(|param| {
                    param.name.trim_start_matches('$') == name.trim_start_matches('$')
                })
                .ok_or_else(|| unknown_named_argument(span, name))?
        } else {
            let index = next_positional;
            next_positional += 1;
            index
        };
        let slot = slots
            .get_mut(index)
            .ok_or_else(|| Diagnostic::runtime(span, "too many args"))?;
        if slot.is_some() {
            let name = canonical(&params[index].name);
            return Err(Diagnostic::runtime(
                span,
                format!("argument '{name}' was supplied more than once"),
            ));
        }
        *slot = Some(arg.value);
    }
    Ok(slots)
}

fn unknown_named_argument(span: Span, name: &str) -> Diagnostic {
    Diagnostic::runtime(span, format!("unknown named argument '{name}'"))
}

fn qualified(name: &str) -> Cow<'_, str> {
    if name.starts_with('$') {
        Cow::Borrowed(name)
    } else {
        Cow::Owned(format!("${name}"))
    }
}

fn canonical(name: &Name) -> Name {
    if name.starts_with('$') {
        name.clone()
    } else {
        qualified(name).as_ref().into()
    }
}

fn entry_position(entries: &[Entry], name: &str) -> Option<usize> {
    let name = name.trim_start_matches('$');
    entries
        .iter()
        .position(|entry| {
            entry
                .name
                .as_deref()
                .is_some_and(|key| key.trim_start_matches('$') == name)
        })
        .or_else(|| {
            entries.iter().position(|entry| {
                entry.name.as_deref().is_some_and(|key| {
                    key.trim_start_matches('$')
                        .trim_end_matches(|ch: char| ch.is_ascii_digit())
                        == name
                })
            })
        })
}

fn field_index(entries: &[Entry], field: &Field, span: Span) -> Result<usize, Diagnostic> {
    match field {
        Field::Position(index) if *index > 0 && *index <= entries.len() => Ok(index - 1),
        Field::Position(_) => Err(Diagnostic::runtime(span, "List index out of range")),
        Field::Named(name) => entry_position(entries, name)
            .ok_or_else(|| Diagnostic::runtime(span, format!("List property not found: ${name}"))),
    }
}

fn get_field<'a>(data: &'a Data, field: &Field, span: Span) -> Result<&'a Data, Diagnostic> {
    get_entry(data, field, span).map(|entry| &entry.value)
}

fn get_entry<'a>(data: &'a Data, field: &Field, span: Span) -> Result<&'a Entry, Diagnostic> {
    if let Data::List(entries) | Data::Instance(_, entries) = data {
        return Ok(&entries[field_index(entries, field, span)?]);
    }
    Err(Diagnostic::runtime(
        span,
        match field {
            Field::Named(name) => format!("List property not found: ${name}"),
            Field::Position(_) => "index applies to Lists".into(),
        },
    ))
}

fn get_field_mut<'a>(
    data: &'a mut Data,
    field: &Field,
    span: Span,
) -> Result<&'a mut Data, Diagnostic> {
    if let Data::List(entries) | Data::Instance(_, entries) = data {
        let index = field_index(entries, field, span)?;
        return Ok(&mut Rc::make_mut(entries)[index].value);
    }
    Err(Diagnostic::runtime(
        span,
        match field {
            Field::Named(name) => format!("List property not found: ${name}"),
            Field::Position(_) => "index applies to Lists".into(),
        },
    ))
}

impl Data {
    fn is_empty(&self) -> bool {
        matches!(self, Self::Void | Self::Empty(_))
    }

    fn is_typeless(&self) -> bool {
        matches!(self, Self::Void | Self::Empty(None))
    }

    fn type_for_empty(&self) -> Option<Rc<FieldType>> {
        match self {
            Self::Empty(declaration) => declaration.clone(),
            Self::Void => None,
            value => Some(Rc::new(FieldType::Atom(value.type_name()))),
        }
    }

    fn type_name(&self) -> &'static str {
        match self {
            Self::Integer(_) | Self::Decimal(_) => "Number",
            Self::Text(_) => "Text",
            Self::List(_) | Self::Instance(..) => "List",
            Self::Function(_) | Self::Method(..) => "Function",
            Self::Blueprint(..) => "Blueprint",
            Self::Group(_) | Self::Variant(..) => "Variant",
            Self::Boolean(_) => "Boolean",
            Self::Reference(_) => "Reference",
            Self::Empty(Some(declaration)) => declaration.atom_name(),
            Self::Void | Self::Empty(None) => "Empty",
            Self::Type(_) => "Type",
        }
    }
    fn number(&self) -> Option<f64> {
        match self {
            Self::Integer(n) => n.to_decimal(),
            Self::Decimal(n) => Some(*n),
            _ => None,
        }
    }
    fn truthy(&self) -> bool {
        match self {
            Self::Boolean(value) => *value,
            Self::Void | Self::Empty(_) => false,
            Self::Integer(value) => !value.is_zero(),
            Self::Decimal(value) => *value != 0.0,
            Self::Text(value) => !value.is_empty(),
            Self::List(entries) | Self::Instance(_, entries) => {
                entries.iter().any(|entry| entry.value.truthy())
            }
            Self::Variant(group, name) if &*group.name == "Status" => &**name != "False",
            _ => true,
        }
    }
    fn equal(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Type("Typeless"), value) | (value, Self::Type("Typeless")) => {
                value.is_typeless()
            }
            (Self::Type(name), value) | (value, Self::Type(name)) => *name == value.type_name(),
            (Self::Empty(Some(declaration)), Self::Blueprint(name, _))
            | (Self::Blueprint(name, _), Self::Empty(Some(declaration))) => {
                matches!(&**declaration, FieldType::Blueprint(blueprint) if name == blueprint)
            }
            (Self::Empty(Some(declaration)), Self::Group(group))
            | (Self::Group(group), Self::Empty(Some(declaration))) => {
                matches!(&**declaration, FieldType::VariantGroup(name) if *name == group.name)
            }
            (Self::Integer(a), Self::Integer(b)) => a.compare(b).is_eq(),
            (Self::Integer(a), Self::Decimal(b)) | (Self::Decimal(b), Self::Integer(a)) => {
                a.compare_decimal(*b) == Some(Ordering::Equal)
            }
            (Self::Decimal(a), Self::Decimal(b)) => a == b,
            (Self::Text(a), Self::Text(b)) => a == b,
            (Self::Boolean(a), Self::Boolean(b)) => a == b,
            (Self::Variant(a, left), Self::Variant(b, right)) => a.name == b.name && left == right,
            (Self::Instance(name, _), Self::Blueprint(blueprint, _))
            | (Self::Blueprint(blueprint, _), Self::Instance(name, _)) => name == blueprint,
            (Self::Instance(a, _), Self::Variant(group, name))
            | (Self::Variant(group, name), Self::Instance(a, _)) => {
                a.as_ref() == format!("{}.{name}", group.name)
            }
            (Self::Instance(a, _), Self::Group(group))
            | (Self::Group(group), Self::Instance(a, _)) => a
                .split_once('.')
                .is_some_and(|(name, _)| name == &*group.name),
            (left, right) if left.is_empty() && right.is_empty() => true,
            (Self::List(a), Self::List(b)) => {
                a.len() == b.len()
                    && a.iter()
                        .zip(b.iter())
                        .all(|(a, b)| a.name == b.name && a.value.equal(&b.value))
            }
            (Self::Function(a), Self::Function(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl FieldType {
    fn atom_name(&self) -> &'static str {
        match self {
            Self::Atom(name) => name,
            Self::Blueprint(_) | Self::Shape(_) => "List",
            Self::VariantGroup(_) => "Variant",
        }
    }

    fn accepts(&self, session: &Session, value: &Data, span: Span) -> Result<bool, Diagnostic> {
        if matches!(value, Data::Reference(_)) {
            return self.accepts(session, &session.deref(value.clone(), span)?, span);
        }
        Ok(match (self, value) {
            (Self::Atom(atom), value) => *atom == value.type_name(),
            (declaration, Data::Empty(Some(actual))) => declaration == actual.as_ref(),
            (Self::Blueprint(name), Data::Instance(actual, _)) => name == actual,
            (Self::VariantGroup(name), Data::Variant(group, _)) => name == &group.name,
            (Self::VariantGroup(name), Data::Instance(actual, _)) => actual
                .split_once('.')
                .is_some_and(|(group, _)| group == name.as_ref()),
            (Self::Shape(fields), Data::List(entries) | Data::Instance(_, entries)) => {
                if fields.len() != entries.len() {
                    return Ok(false);
                }
                for (index, (name, declaration)) in fields.iter().enumerate() {
                    let entry = match name {
                        Some(name) => entry_position(entries, name).map(|index| &entries[index]),
                        None => entries.get(index).filter(|entry| entry.name.is_none()),
                    };
                    let Some(entry) = entry else {
                        return Ok(false);
                    };
                    if !declaration.accepts(session, &entry.value, span)? {
                        return Ok(false);
                    }
                }
                true
            }
            _ => false,
        })
    }

    fn member(&self, field: &Field, name: Option<&str>) -> Option<&Rc<FieldType>> {
        let Self::Shape(entries) = self else {
            return None;
        };
        let entry = if let Some(name) = name {
            entries.iter().find(|(key, _)| {
                key.as_ref()
                    .is_some_and(|key| key.trim_start_matches('$') == name.trim_start_matches('$'))
            })
        } else if let Field::Position(index) = field {
            entries.get(index.checked_sub(1)?)
        } else {
            None
        };
        entry.map(|(_, declaration)| declaration)
    }

    fn actual_type(&self, value: &Data) -> String {
        match (self, value) {
            (Self::Shape(_), Data::List(entries) | Data::Instance(_, entries)) => {
                let types = entries
                    .iter()
                    .map(|entry| match &entry.name {
                        Some(name) => format!("{name}: {}", entry.value.type_name()),
                        None => entry.value.type_name().to_owned(),
                    })
                    .collect::<Vec<_>>();
                format!("[{}]", types.join(", "))
            }
            (_, Data::Instance(name, _)) => name.to_string(),
            (_, value) => value.type_name().to_owned(),
        }
    }
}

impl fmt::Display for FieldType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Atom(name) => f.write_str(name),
            Self::Blueprint(name) | Self::VariantGroup(name) => f.write_str(name),
            Self::Shape(fields) => {
                f.write_str("[")?;
                for (i, (name, declaration)) in fields.iter().enumerate() {
                    if i != 0 {
                        f.write_str(", ")?;
                    }
                    if let Some(name) = name {
                        write!(f, "{name}: ")?;
                    }
                    write!(f, "{declaration}")?;
                }
                f.write_str("]")
            }
        }
    }
}

fn checked_assignment(
    session: &Session,
    before: &Data,
    value: Data,
    actual: &Data,
    declaration: Option<&Rc<FieldType>>,
    span: Span,
) -> Result<Data, Diagnostic> {
    let declaration = declaration.or(match before {
        Data::Empty(Some(declaration)) => Some(declaration),
        _ => None,
    });
    if actual.is_empty() && !matches!(value, Data::Reference(_)) {
        let retained = declaration.cloned().or_else(|| before.type_for_empty());
        return Ok(retained.map_or(value, |typ| Data::Empty(Some(typ))));
    }
    if let Some(declaration) = declaration {
        if !declaration.accepts(session, actual, span)? {
            return Err(Diagnostic::runtime(
                span,
                format!(
                    "cannot bind {} to {declaration}",
                    declaration.actual_type(actual)
                ),
            ));
        }
    } else if !before.is_typeless() && before.type_name() != actual.type_name() {
        return Err(Diagnostic::runtime(
            span,
            format!(
                "cannot bind {} to {}",
                actual.type_name(),
                before.type_name()
            ),
        ));
    }
    Ok(value)
}

fn binary(op: Binary, left: Data, right: Data, span: Span) -> Result<Data, Diagnostic> {
    use Binary::*;
    let boolean = match op {
        Equal => Some(left.equal(&right)),
        Unequal => Some(!left.equal(&right)),
        And | Or => Some(right.truthy()),
        Contains => Some(match (&left, &right) {
            (Data::Text(a), Data::Text(b)) => a.contains(&**b),
            (Data::List(entries), _) => entries.iter().any(|entry| entry.value.equal(&right)),
            _ => false,
        }),
        _ => None,
    };
    if let Some(value) = boolean {
        return Ok(Data::Boolean(value));
    }
    let error = |message| Diagnostic::runtime(span, message);
    if matches!(op, Less | LessEqual | Greater | GreaterEqual) {
        let order = match (&left, &right) {
            (Data::Integer(a), Data::Integer(b)) => Some(a.compare(b)),
            (Data::Integer(a), Data::Decimal(b)) => a.compare_decimal(*b),
            (Data::Decimal(a), Data::Integer(b)) => b.compare_decimal(*a).map(Ordering::reverse),
            (Data::Decimal(a), Data::Decimal(b)) => a.partial_cmp(b),
            _ => {
                return Err(Diagnostic::runtime(
                    span,
                    format!(
                        "can't compare {} with {}",
                        left.type_name(),
                        right.type_name()
                    ),
                )
                .excerpt(DiagnosticExcerpt::CodeLine));
            }
        };
        return Ok(Data::Boolean(order.is_some_and(|order| match op {
            Less => order.is_lt(),
            LessEqual => order.is_le(),
            Greater => order.is_gt(),
            GreaterEqual => order.is_ge(),
            _ => unreachable!("ordering operation"),
        })));
    }
    if let (Data::Integer(a), Data::Integer(b)) = (&left, &right) {
        if matches!(op, Divide | Modulo) && b.is_zero() {
            return Err(error("No division by zero"));
        }
        let op = match op {
            Add => Operation::Add,
            Subtract => Operation::Subtract,
            Multiply => Operation::Multiply,
            Modulo => Operation::Modulo,
            Divide => {
                return a
                    .quotient(b)
                    .map(Data::Decimal)
                    .ok_or_else(|| error("number overflow"));
            }
            _ => unreachable!("arithmetic operation"),
        };
        return Ok(Data::Integer(a.operate(op, b)));
    }
    let a = left
        .number()
        .ok_or_else(|| error("arithmetic requires Number atoms"))?;
    let b = right
        .number()
        .ok_or_else(|| error("arithmetic requires Number atoms"))?;
    Ok(match op {
        Add => Data::Decimal(a + b),
        Subtract => Data::Decimal(a - b),
        Multiply => Data::Decimal(a * b),
        Divide => return divide(a, b, span),
        Modulo if b == 0.0 => return Err(error("No division by zero")),
        Modulo => Data::Decimal(a.rem_euclid(b)),
        Less => Data::Boolean(a < b),
        LessEqual => Data::Boolean(a <= b),
        Greater => Data::Boolean(a > b),
        GreaterEqual => Data::Boolean(a >= b),
        _ => unreachable!("comparison handled above"),
    })
}

fn divide(a: f64, b: f64, span: Span) -> Result<Data, Diagnostic> {
    if b == 0.0 {
        Err(Diagnostic::runtime(span, "No division by zero"))
    } else {
        Ok(Data::Decimal(a / b))
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.format(f)
    }
}

impl Data {
    fn format(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Void | Self::Empty(_) => f.write_str("Empty"),
            Self::Integer(value) => write!(f, "{value}"),
            Self::Decimal(value) => format_decimal(*value, f),
            Self::Text(value) => {
                if value.contains('\n') {
                    f.write_str(value)
                } else {
                    write!(f, "\"{value}\"")
                }
            }
            Self::Boolean(value) => f.write_str(if *value { "True" } else { "False" }),
            Self::Function(closure) | Self::Method(closure, _) => {
                f.write_str("<function (")?;
                for (i, param) in closure.function.params.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    f.write_str(&param.name)?;
                }
                write!(
                    f,
                    ") multiline={}>",
                    if closure.function.multiline {
                        "True"
                    } else {
                        "False"
                    }
                )
            }
            Self::Blueprint(name, _) => f.write_str(name),
            Self::Group(group) => f.write_str(&group.name),
            Self::Variant(group, name) => write!(f, "{}.{name}", group.name),
            Self::Reference(location) => write!(f, "@{}", location.name.trim_start_matches('$')),
            Self::Type(name) => f.write_str(name),
            Self::List(entries) | Self::Instance(_, entries) => {
                if let Self::Instance(name, _) = self {
                    f.write_str(name)?;
                }
                f.write_str("[")?;
                for (index, Entry { name, value, .. }) in entries.iter().enumerate() {
                    if index > 0 {
                        f.write_str(", ")?;
                    }
                    if let Some(name) = name {
                        write!(f, "{name}: ")?;
                    }
                    value.format(f)?;
                }
                f.write_str("]")
            }
        }
    }
}

fn loop_error(span: Span, restart: bool) -> Diagnostic {
    let kind = if restart { "restart" } else { "end" };
    Diagnostic::runtime(
        span,
        format!("`{kind}-loop;` inside a non-loop function atom"),
    )
    .excerpt(DiagnosticExcerpt::Line)
}

fn compose(left: Data, right: Data, span: Span) -> Result<Data, Diagnostic> {
    let (Data::Blueprint(_, first), Data::Blueprint(_, second)) = (left, right) else {
        return Err(Diagnostic::runtime(span, "expected blueprint components"));
    };
    let mut fields = first.as_ref().clone();
    for field in second.iter() {
        if let ListItem::Entry(Some(name), _) = field
            && fields.iter().any(|item| matches!(item, ListItem::Entry(Some(key), _) if canonical(key) == canonical(name))) {
                return Err(Diagnostic::runtime(span, format!("duplicate property '{}' in composed blueprints", name.trim_start_matches('$'))));
            }
        fields.push(field.clone());
    }
    Ok(Data::Blueprint("".into(), Rc::new(fields)))
}

fn emit_output(emit: &mut Emit<'_>, value: Data) -> Result<(), Signal> {
    match emit(Event::Output(Value(value))) {
        ControlFlow::Continue(()) => Ok(()),
        ControlFlow::Break(()) => Err(Signal::Stop),
    }
}
