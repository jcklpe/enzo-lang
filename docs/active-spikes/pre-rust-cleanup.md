---
attention: live
---
# Enzo cleanup before exploring a Rust interpreter
Finish verifying the classic-algorithms work on the Python interpreter, bring the branch's remaining changes to `master`, and make the syntax explorations easy to find. The Rust rewrite is the next subject to explore. Decisions about language changes, including Blueprint polymorphism and composition through interpolation, follow that exploration.

## Classic-algorithms scope
The working bubble sort is the completed algorithm in the branch history. The similarly named `classic-algos-new.enzo` is a second attempt that compares disjoint pairs on each pass, so values cannot move between pairs. The roadmap's broader classic-algorithms entry stays open for future examples.

## Open spike review
- **[Project Workflows adoption](project-workflows-adoption.md).** Publication and clean recursive retrieval were verified for the recorded rollout. Fresh-client discovery remains the acceptance check. Verify that a fresh client pointed at an initialized checkout finds and follows Enzo's AGENTS instructions, the pinned skill, and the adopted policy index during ordinary project work.
- **[Conditional expression values](conditional-expression-values.md).** The recorded bug still reproduces in both conditional forms. The first branch yields its value. A later match and the fallback print a value and leave the binding empty. The spike remains deferred while the intended behavior and when to fix it are reviewed.
