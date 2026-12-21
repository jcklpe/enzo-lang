---
attention: live
---
# Rust implementation of Enzo
Continues from: docs/active-spikes/pre-rust-cleanup.md

The root [language reference](../../README.md) and [shared conformance suite](../../tests/) define the target for Rust. The [archived Python implementation](../../implementations/python/) represents Enzo at `e95d72b` and is verified with the fixtures and goldens from that commit. The [Rust library and CLI](../../implementations/rust/) use one crate. Files and the REPL share the lexer, parser, and runtime. The host receives top-level results, output from expressions inside blocks, and diagnostics as separate events.

## Implementation
The parser retains byte spans and reports errors while recovering at top-level lines and test titles. Anonymous function atoms capture lexical scopes in the session. Runtime Lists use copy-on-write storage so ordinary assignments and arguments behave like copies. An explicit reference points to a binding or property path. Method references retain a receiver for `$self`. The session can reuse uncaptured scope storage and reclaims unreachable captures at the end of a submission. Enzo's library and executable both forbid unsafe code.

Numbers use machine integers on the common path and promote to arbitrary-precision integers as needed. Decimals and division use double precision. Integer comparisons against decimals account for precision loss before comparing. The interpreter reports resource limits such as recursive call depth as guest diagnostics.

## File execution and transcripts
File execution sends expression output to stdout, reports the first language diagnostic on stderr, and exits unsuccessfully without evaluating later expressions. The REPL continues to recover after errors. The shared suite runs Rust with `--transcript` so it can compare titles, values, and diagnostics in order. Both modes use the same parser and evaluator. Script arguments, stdin as program data, and interactive editing are separate CLI decisions.

## Call semantics
Aslan confirmed the [function invocation syntax](../../README.md#function-invocation) for named arguments and required parameters with an explicit type. Rust supports both, with separate [named-argument](../../tests/test-modules/named-arguments.enzo) and [typed-parameter](../../tests/test-modules/typed-parameters.enzo) fixtures. Python at `e95d72b` is the compatibility baseline for the earlier cases. Positional arguments fill parameters in declaration order and named arguments bind by name, with expressions evaluated in call-site order. Each parameter can be supplied once.

### Inline function atoms at the call site
An inline `(...)` argument is evaluated before the callee receives it, including for an explicitly declared or inferred Function parameter. For a function bound to `name`, `$name`, `$name()`, and `name()` are equivalent invocations. When used as arguments, they supply the function's result. `@(...)` and `@name` supply function references. The [language reference](../../README.md#demand-driven-function-evaluation) describes the rule. The [anonymous function golden](../../tests/golden-files/anon-function-refs.golden.enzo) and [typed-parameter golden](../../tests/golden-files/typed-parameters.golden.enzo) cover the inline forms.

The contextual alternative would match each argument to its parameter before deciding whether to invoke an inline atom. A Function parameter would preserve the function, while a Number parameter would demand its value. That choice would affect when the body prints or updates a binding.

Requiring `@(...)` makes deferral visible at the call site even when the callee is selected dynamically. Using the parameter type fits demand-driven evaluation and reduces punctuation for callbacks, with the tradeoff that a signature change can alter execution timing at an existing call. A wrapper such as `schedule-packing((make-packing-action($order)))` can already run a factory and pass its resulting Function. Under the contextual rule the wrapper itself becomes the callback. An explicit factory call, `@(...)`, or `!(...)` lets the author choose when the code runs.

Aslan chose to make invocation timing visible at the call site. A callee's signature determines whether the argument is valid, while the argument's spelling determines whether its body runs during evaluation.

The README first described the contextual rule in `1f010356` on June 27, 2025. Its wording was revised in `d02d41f2` on August 1, and the eager argument calculation example was added in `97fa4947` later that day. Running the Python source from August 31, 2025 (`099b5b1`) confirms that `@(...)` supplies a function and a plain inline atom is evaluated to its result before the parameter type check. The [Python call evaluator](../../implementations/python/src/evaluator.py) and [anonymous reference golden](../../tests/golden-files/anon-function-refs.golden.enzo) preserve that rule, and Rust carries it forward.

## Blueprint field validation
Type and value presence are separate properties. `is Empty` checks for a missing value and `is Typeless` checks for a missing type. An omitted Blueprint field declared `weight: Number` is Empty and is Number. A plain `$weight: ;` is both Empty and Typeless. Binding its first value establishes the type, and clearing a binding preserves its type. [Language reference](../../README.md#empty-variables-null-undefined)

Rust checks a Blueprint field's declared type at construction and rebinding. The [empty and typeless fixture](../../tests/test-modules/empty-and-typeless.enzo) covers those transitions, rejected writes, and reference updates. The [Python baseline golden](../../tests/baselines/e95d72b/blueprints.golden.enzo) captures its historical Text placeholder for an omitted field.
