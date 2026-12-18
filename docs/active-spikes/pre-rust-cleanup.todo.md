---
attention: live
---
# Enzo cleanup before exploring a Rust interpreter — To Do
[Concept](pre-rust-cleanup.md) · [Work index](../../TODO.md)

## To Do
- Integrate the verified cleanup and remaining `classic-algos` history into local `master`.

## Ready for Human Review
- Decide whether to archive the unfinished bubble-sort draft, which is currently an unpaired file in the test-module directory. Moving the fixture requires explicit approval.
- Review when to run the fresh-client check and when to resolve the conditional-expression bug.

## Done
- Check the working bubble sort against its seven golden cases and 242 additional small-list cases against Python's `sorted`.
- Verify the branch history. GitHub's `master` already includes the working bubble sort. The remaining branch history contains REPL, interpreter, syntax exploration, and workflow changes.
- Make the test runner detect missing and extra blocks, changed titles, unexpected output before the first block, and a failed interpreter process. Return status 1 for failures.
- Run the working sort by default in a fresh interpreter process because its variables overlap the combined suite. Build the combined inputs temporarily from their modules. The 351 combined blocks and eight `classic-algos` blocks pass, and the checked-in fixtures are byte-identical.
- Verify both open spikes' remaining scope. Rerun the three conditional-expression cases for both branch forms. Keep the standalone `fatal` and `semicolons` fixture discrepancies visible without changing their expected outputs.
- Relocate the syntax explorations under `docs/`, repair their links, and preserve the exploratory GADT sketch in that collection. The collection lives at [`docs/syntax-explorations/`](../syntax-explorations/), and the [GADT example](../syntax-explorations/gadts.md) uses shipping fields with full variant names.
