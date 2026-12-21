use enzo::{DiagnosticKind, Event, Session, parse};

fn values(session: &mut Session, source: &str) -> Vec<String> {
    let mut result = Vec::new();
    session.execute(&parse(source), |event| match event {
        Event::Value(value) => result.push(value.to_string()),
        Event::Diagnostic(error) => panic!("{error:?}"),
        _ => (),
    });
    result
}

#[test]
fn expression_values_and_program_output_are_distinct() {
    let mut session = Session::new();
    let [mut output, mut results] = [Vec::new(), Vec::new()];
    let program = parse(
        r#"ready: (
    "ready";
    return(6 * 7);
);
ready();"#,
    );
    session.execute(&program, |event| match event {
        Event::Output(value) => output.push(value.to_string()),
        Event::Value(value) => results.push(value.to_string()),
        other => panic!("{other:?}"),
    });
    assert_eq!(output, ["\"ready\""]);
    assert_eq!(results, ["42"]);
}

#[test]
fn session_preserves_closure_state_and_distinguishes_copies_and_aliases() {
    let mut session = Session::new();
    assert!(
        values(
            &mut session,
            r#"
        make-counter: (
            $n: 0;
            return(@($n + 1 :> $n; $n));
        );
        $counter: make-counter();
        $original: [$items: [1, 2]];
        $copy: $original;
        $alias: @original.items;
        $copy.items.1 <: 3;
        $alias.2 <: 5;
    "#
        )
        .is_empty()
    );
    assert_eq!(
        values(
            &mut session,
            "$counter(); $counter(); $copy.items; $original.items;"
        ),
        ["1", "2", "[3, 2]", "[1, 5]"],
    );
    assert_eq!(values(&mut session, "$counter();"), ["3"]);
}

#[test]
fn integer_arithmetic_promotes_and_float_comparison_preserves_integer_precision() {
    let mut session = Session::new();
    assert_eq!(
        values(
            &mut session,
            r#"
            170141183460469231731687303715884105727 + 1;
            -170141183460469231731687303715884105728 - 1;
            -340282366920938463463374607431768211457 % 3;
            9007199254740993 is 9007199254740992.0;
            340282366920938463463374607431768211456 / -340282366920938463463374607431768211456;
        "#
        ),
        [
            "170141183460469231731687303715884105728",
            "-170141183460469231731687303715884105729",
            "1",
            "False",
            "-1.0"
        ],
    );
}

#[test]
fn diagnostics_recover_and_distinguish_incomplete_source() {
    let incomplete = parse("f: (\n    42\n");
    assert!(incomplete.needs_more_input());
    assert!(!parse(")\n").needs_more_input());
    assert!(!parse("[1,2;\n").needs_more_input());

    let source = "42;\n//= Syntax error\n[1,2;\n//= Recovery\n43;\n";
    let mut session = Session::new();
    let mut diagnostic = None;
    let mut results = Vec::new();
    session.execute(&parse(source), |event| match event {
        Event::Diagnostic(error) => diagnostic = Some(error),
        Event::Value(value) => results.push(value.to_string()),
        _ => (),
    });
    let diagnostic = diagnostic.expect("unmatched bracket");
    assert_eq!(diagnostic.kind, DiagnosticKind::Syntax);
    assert_eq!(&source[diagnostic.span.start..diagnostic.span.end], ";");
    assert_eq!(results, ["42", "43"]);
}

#[test]
fn diagnostic_from_a_previous_repl_submission_uses_the_current_callsite() {
    let mut session = Session::new();
    let definition = r#"
fail-later: (
    Loop while missing-value, ();
);
"#;
    assert!(values(&mut session, definition).is_empty());
    let invocation = "Loop, (\"🦀\"; fail-later());";
    let mut error = None;
    session.execute(&parse(invocation), |event| {
        if let Event::Diagnostic(diagnostic) = event {
            error = Some(diagnostic);
        }
    });
    let error = error.expect("undefined variable");
    assert_eq!(error.kind, DiagnosticKind::Runtime);
    assert_eq!(error.message, "undefined variable");
    assert!(
        invocation
            .get(error.context.start..error.context.end)
            .is_some()
    );
}

#[test]
fn recursive_program_reports_a_diagnostic_and_the_session_can_continue() {
    let mut session = Session::new();
    let mut diagnostics = Vec::new();
    session.execute(&parse("again: (again()); again();"), |event| {
        if let Event::Diagnostic(error) = event {
            diagnostics.push(error.message);
        }
    });
    assert_eq!(diagnostics, ["Maximum recursion depth exceeded"]);
    assert_eq!(values(&mut session, "42;"), ["42"]);
}

#[test]
fn host_output_error_unwinds_the_running_loop() {
    let mut session = Session::new();
    let program = parse(r#"Loop, ("tick"); "after";"#);
    let error = session.try_execute(&program, |event| match event {
        Event::Output(value) => {
            assert_eq!(value.to_string(), "\"tick\"");
            Err("output closed")
        }
        other => panic!("{other:?}"),
    });
    assert_eq!(error, Err("output closed"));
    assert_eq!(values(&mut session, "1;"), ["1"]);
}
