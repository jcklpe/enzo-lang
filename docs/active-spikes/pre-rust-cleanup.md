---
attention: live
---
# Enzo cleanup before exploring a Rust interpreter
Finish verifying the classic-algorithms work on the Python interpreter, bring the branch's remaining changes to `master`, and make the syntax explorations easy to find. The Rust rewrite is the next subject to explore. Decisions about language changes, including Blueprint polymorphism and composition through interpolation, follow that exploration.

## Classic-algorithms scope
Two Enzo bubble-sort implementations run in the default interpreter regression suite. [`classic-algos.enzo`](../../interpreter/tests/test-modules/classic-algos.enzo) rebuilds the list on each swap. [`classic-algos-new.enzo`](../../interpreter/tests/test-modules/classic-algos-new.enzo) rebuilds it once per pass by carrying an item into the next adjacent comparison. The roadmap's broader classic-algorithms entry stays open for future examples.

## Closed spikes
- **[Project Workflows adoption](../archive/project-workflows-adoption.md).** The archived spike records publication, recursive retrieval, and fresh-client discovery in T3 Code.
- **[Conditional expression values](../archive/conditional-expression-values.md).** The archived spike records the fix and regression coverage for both conditional forms.
