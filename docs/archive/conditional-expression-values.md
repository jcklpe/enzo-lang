---
attention: historical
---
# Conditional Expression Values
Historical record. Closed 2026-12-18. Stable slug `conditional-expression-values`. Current behavior is described in [Conditional expressions](../../README.md#conditional-expressions). Created 2026-10-06.

[Work index](../../TODO.md) · [To-do and reproduction](conditional-expression-values.todo.md)
## Purpose
Make conditional assignment produce the selected branch’s value consistently. The existing `If … either … or … Otherwise` form already expresses first-match selection; no new SQL-style `CASE` or naming syntax is required merely to support this use case.

The desired expression is:

```enzo
$home-team: If $hometeam-id either is 10189, ("FC Schalke 04"),
    or is 9823, ("FC Bayern Munich"),
    Otherwise, ("Other");
```

The first matching branch supplies the value. Here `$home-team` binds the name without printing it during assignment. A branch with no result leaves a new binding empty. A branch body with statements on separate lines follows the existing multiline function rules. An explicit `return(...)` in a branch exits its enclosing named function.
## Scope and constraints
- Investigate conditional value propagation for exclusive `either` branches, `Else if`, and the fallback.
- Preserve existing statement behavior, first-match ordering, lexical scope, and explicit-return behavior.
- Preserve the documented distinction between single-line function atoms with implicit results and multiline function atoms requiring explicit returns. Do not solve the bug by enabling implicit returns for every multiline function.
- Specify what should happen when a branch intentionally has no value, and verify side effects occur once.
- Cover binding, rebinding, and a conditional used in a pipeline where those contexts are supported.
- Do not change non-exclusive multi-branch behavior without separately defining and approving its value contract.
- Do not add table/dataframe types, grouping helpers, or new language syntax as part of this bug fix.
## Value propagation
The parser attaches the branch's source line to each continuation it represents as a nested `IfStatement`. The evaluator can then pass through the result of that single generated statement using the existing branch evaluation rules. The statements of each selected body retain their own source lines.
## Completion boundary
Regression coverage verifies the first match, later matches, and fallback in both chain forms. It also checks branch scope, explicit returns, empty results, and use in rebinding and pipelines.
