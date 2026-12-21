---
attention: live
---
# Rust interpreter tasks
Design, compatibility decisions, and unresolved language questions are in [Rust implementation of Enzo](rust-interpreter.md).

## Verified
- [x] Run an Enzo file through the native lexer, parser, library, and CLI.
- [x] Pass the 357-block combined golden comparison and all 27 standalone comparisons in debug and release. The standalone comparisons include semicolons, recovery after fatal syntax errors, and both bubble-sort implementations.
- [x] Compare the separate checked-in 351-block combined snapshot directly with its checked-in golden. Python, Rust debug, and Rust release all match.
- [x] Run the same shared comparisons through the Python implementation. All approved fixture and golden files stay byte-for-byte intact.
- [x] Run an interactive REPL in a terminal and exercise multiline input, session state, and EOF. Automated checks also cover includes, values versus output, copy/reference and closure state, numeric promotion, and diagnostic recovery.
- [x] Pass formatting, Clippy with warnings denied, and nine Rust tests in debug and release. Commands are in the [implementation guide](../../implementations/rust/README.md#verification).
- [x] Compare release startup, parsing, and evaluation with Python. Profile scope allocation and binding lookup, optimize both, and record [results and reproduction commands](../../implementations/rust/README.md#benchmarks).

The completion rerun also matched both benchmark workloads' output before timing. At 2,000 iterations, the loop and List evaluation took 4.021 ms in Rust and 87.069 ms in Python. The closure and Text evaluation took 2.569 ms in Rust and 108.456 ms in Python. The implementation guide retains the first published run for comparison.

## Call semantics follow-up
- [x] Write [named-argument](../../tests/golden-files/named-arguments.golden.enzo) and [typed-parameter](../../tests/golden-files/typed-parameters.golden.enzo) goldens and reproduce the gaps with the earlier Rust executable.
- [x] Implement both forms in the Rust call path and register the added fixtures in the current language suite.
- [x] Run the README's exact positional and reordered named examples in debug and release. Both produce 2.5 and 7.5.
- [x] Pass the combined suite and all 29 standalone comparisons with both Rust builds. Formatting, Clippy, and nine Rust tests pass, as do the Python baseline's combined suite and 27 standalone comparisons.

## Field states follow-up
- [x] Define Empty as absence of a value and Typeless as absence of a type. Add examples to the language reference and highlight both state checks in the shared grammar.
- [x] Preserve the declared type of a valueless Blueprint field and enforce it at construction and rebinding. The [new golden](../../tests/golden-files/empty-and-typeless.golden.enzo) covers the state checks, first fills, clearing, aliases, and declared list shapes.
- [x] Give the omitted Duck field the `Empty` rendering in the current goldens. Preserve the original Blueprint transcript for the Python baseline.
- [x] Pass the generated and checked-in combined comparisons and all 30 standalone comparisons in Rust debug and release. Formatting, Clippy, and nine Rust tests pass. Python passes its generated baseline suite and all 27 baseline standalone comparisons.

## Rust development and the archived Python snapshot
Python represents Enzo at `e95d72b`. Its runner uses the fixtures and goldens from that Git commit. Named arguments, required typed parameters, Empty and Typeless, and subsequent language changes belong to Rust's current suite.

## Invocation and expression output
- [x] Remove the Rust `print` builtin. Verify that a bare Text expression produces output and that calling an undefined `print` produces a diagnostic. The original Rust release build accepted the call.
- [x] Apply the [function invocation rule](../../README.md#function-invocation) to arguments. The [function fixture](../../tests/test-modules/functions.enzo) verifies all three invocation forms and retains the existing reference case. The original Rust build passed a Function for `adder($double)` and failed the new comparison. Both corrected builds match the golden.
- [x] Exercise host output through bare expressions in the Rust engine tests. Formatting, Clippy, all nine Rust tests, the generated combined suite, and all 30 standalone comparisons pass in debug and release.

## File runner status and diagnostics
- [x] Verify that normal file execution stops on its first syntax, runtime, or missing-include diagnostic. Both debug and release write the diagnostic to stderr and exit with status 1. The original release build reported runtime errors on stdout, continued, and returned status 0.
- [x] Keep error recovery in the REPL and add transcript mode for shared golden comparisons. The combined suite and all 30 standalone fixtures pass in debug and release with their existing expectations.
- [x] Run the CLI checks through the shared Enzo suite. It covers REPL recovery, relative includes in transcript mode, and stdout, stderr, and exit status in ordinary file mode. Rust embedding API tests live in the implementation crate.
