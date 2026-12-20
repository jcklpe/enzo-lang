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

## Python parity before Rust-only development
Running the Python executable against the current standalone suite exposes four mismatching modules. Python lacks named arguments and required typed parameters, and still needs the Empty and Typeless distinction and the matching Blueprint field behavior. A separate probe found that `run-work($stored-action)` passes a function in Rust and evaluates it before type checking in Python. Both accept `run-work(@stored-action)`. Resolve the intended stored-function argument rule with a shared fixture before declaring parity.

Use the same current fixtures and goldens for both executables at the cutover, then retain Python at that checkpoint as a comparison implementation.
