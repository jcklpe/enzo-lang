# Enzo Work Index
Canonical coordination index for workflow maintenance, deferred spikes and the retained language roadmap. Browse language sketches in [`docs/syntax-explorations/`](docs/syntax-explorations/). Inclusion here does not authorize implementation or reactivate deferred work.

## Active work
- **Rust interpreter** — [design and decisions](docs/active-spikes/rust-interpreter.md) · [tasks and verification](docs/active-spikes/rust-interpreter.todo.md).
- **Cleanup before Rust exploration** — [scope and open spike review](docs/active-spikes/pre-rust-cleanup.md) · [tasks and verification](docs/active-spikes/pre-rust-cleanup.todo.md).

## Completed work
- **Project Workflows adoption** — [closed spike](docs/archive/project-workflows-adoption.md) · [acceptance evidence](docs/archive/project-workflows-adoption.todo.md). Verified publication, fresh recursive retrieval, and workflow discovery by a fresh T3 Code Codex client.
- **Agent policy migration** — [closed migration record](docs/archive/agent-policy-migration.md) · [completed tasks](docs/archive/agent-policy-migration.todo.md). Six adopted policies, one policy location and verified dependency/index repeatability; the adoption archive records fresh-client acceptance.
- **Conditional expression values** — [closed spike](docs/archive/conditional-expression-values.md) · [regression evidence](docs/archive/conditional-expression-values.todo.md). Both exclusive chain forms bind the selected value, including later matches and the fallback.

## Retained language roadmap
Merged from the former `to-do.md` on 2026-10-27. The original items and examples below are preserved; they are not a newly prioritized or approved implementation plan. Some already have partial implementation or tests. Verify their remaining scope before promoting an item to a bounded spike; exploratory possibilities can remain captured without becoming work.

- add syntax highlighting to CLI REPL
- implement classic algos
- blueprint extension with inheritance
    - polymorphism
- builtin functions
- casting solutions?
- implement partial application
- named rebinding for function arguments
- forbid concatenation of text, create error test cases
- Loop from 1 to 10, ($i; ...);
- ability to loop over just keys or just unnamed indexes
- `maybe` pipeline operator or try/catch stuff
- block quotes
- multiline text
- write tests and define behavior for pipelines that have no return value (either multiline functions or named functions with no return). Cases such as a function atom with no return value passing via pipeline to another atom that expects a value. Define boundaries on $this etc
- integration tests between pipeline functions and $this used in a conditional flow logic:
    ```
    5 then (
        If $this less than 10, print("less than five");
        return($this);
    ), then print("value is: <$this>");
    ```
- write pipeline tests for stuff like:
    $result: 5 then ($this + 1) then $this // most of the time pipelines terminate in :> but should support the keyname up front too
- add tests for $this.1 and $this.2 for functions that return a list of values.
- text escape characters
- Blueprints that have type but no default set, and then you create an instance without specifying the value. Should be an error.
- instancing a blueprint with the wrong type for a field.
- arithmetic operations that mix types (like `"5" + 5`). Should error
- divide by zero errors
- floating point math
- destructuring blueprint instances (instances are like lists but we haven't actually shown any destructuring of a blueprint instance)
- is odd/even conditional?
- squaring operators?
- inverse exponent?
- generics?
