---
attention: live
---
# Enzo cleanup before exploring a Rust interpreter
Finish verifying the classic-algorithms work on the Python interpreter, bring the branch's remaining changes to `master`, and make the syntax explorations easy to find. The Rust rewrite is the next subject to explore. Decisions about language changes, including Blueprint polymorphism and composition through interpolation, follow that exploration.

## Classic-algorithms scope
Two Enzo bubble-sort implementations run in the default interpreter regression suite. [`classic-algos.enzo`](../../tests/test-modules/classic-algos.enzo) rebuilds the list on each swap. [`classic-algos-new.enzo`](../../tests/test-modules/classic-algos-new.enzo) rebuilds it once per pass by carrying an item into the next adjacent comparison. The roadmap's broader classic-algorithms entry stays open for future examples.

## Repository layout before Rust
The root README remains the language reference. The original Python interpreter and demos live together under `implementations/python/`. The regression fixtures and expected outputs live under `tests/` and can be shared by future implementations. The Poetry runner lives with the Python implementation and reads the shared suite. The default run includes isolated `semicolons` and `fatal` comparisons. The semicolon cases distinguish optional punctuation from expression boundaries, and the fatal cases isolate each malformed input and verify that the runner reaches a later valid expression.

The canonical TextMate grammar lives in [`syntax/textmate/`](../../syntax/textmate/). The VS Code extension consumes a generated package-local copy.

## Closed spikes
- **[Project Workflows adoption](../archive/project-workflows-adoption.md).** The archived spike records publication, recursive retrieval, and fresh-client discovery in T3 Code.
- **[Conditional expression values](../archive/conditional-expression-values.md).** The archived spike records the fix and regression coverage for both conditional forms.
