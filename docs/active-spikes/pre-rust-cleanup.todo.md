---
attention: live
---
# Enzo cleanup before exploring a Rust interpreter — To Do
[Concept](pre-rust-cleanup.md) · [Work index](../../TODO.md)

## Done
- Check the working bubble sort against its seven golden cases and 242 additional small-list cases against Python's `sorted`.
- Verify the branch history. GitHub's `master` already includes the working bubble sort. The remaining branch history contains REPL, interpreter, syntax exploration, and workflow changes.
- Make the test runner detect missing and extra blocks, changed titles, unexpected output before the first block, and a failed interpreter process. Return status 1 for failures.
- Run the working sort by default in a fresh interpreter process because its variables overlap the combined suite. Build the combined inputs temporarily from their modules. The 351 combined blocks and eight `classic-algos` blocks pass, and the checked-in fixtures are byte-identical.
- Verify both open spikes' remaining scope. Rerun the three conditional-expression cases for both branch forms. Keep the standalone `fatal` and `semicolons` fixture discrepancies visible without changing their expected outputs.
- Relocate the syntax explorations under `docs/`, repair their links, and preserve the exploratory GADT sketch in that collection. The collection lives at [`docs/syntax-explorations/`](../syntax-explorations/), and the [GADT example](../syntax-explorations/gadts.md) uses shipping fields with full variant names.
- Integrate the verified cleanup and remaining `classic-algos` history into local `master`. Merge `e3f2a8f` preserves both branch histories. The default run passed from the merged checkout. Twenty-four of 26 standalone fixture comparisons passed. The outstanding `fatal` and `semicolons` differences predate this cleanup. The exact workflow pin was fetched independently from the public upstream.
- Decide whether to archive the unfinished bubble-sort draft, which is currently an unpaired file in the test-module directory. Moving the fixture requires explicit approval. Aslan chose to finish it in place and add its golden output.
- Finish the second bubble sort and add it to the default interpreter run. Each pass emits the item that belongs first and carries the other into the next comparison. The new golden file covers the seven original cases plus default order and input preservation. Both bubble-sort modules and the combined suite pass, and 274 additional ascending and descending sorts match Python's `sorted`.
- Review when to run the fresh-client check and when to resolve the conditional-expression bug. The [conditional fix](../archive/conditional-expression-values.md) and [fresh-client check](../archive/project-workflows-adoption.md#fresh-client-acceptance--2026-12-18) are verified.
- Move the Python implementation to `implementations/python/` and extract the fixtures and goldens to the shared [`tests/`](../../tests/) directory. The 57 fixture files and 386 historical debugging files were verified byte-for-byte. The default regression run and local notebook setup pass from the new paths. The standalone run passes 25 of 27 comparisons, with the existing `fatal` and `semicolons` mismatches.
- Separate the [TextMate grammar](../../syntax/textmate/enzo.tmLanguage.json) from the VS Code package. Preparation copies the source into the extension, and the packaged VSIX contains the exact canonical bytes.
- Reconcile the diagnostic baseline with the semicolon rule and isolate the fatal delimiter cases. Both suites run by default in separate interpreter processes, and all 27 standalone golden comparisons pass. The existing delimiter classifications remain explicit in the golden outputs.
- Trim the VS Code extension to its active language and theme contributions. The VSIX build packages only the manifest, language configuration, generated grammar, theme, and repository license. The grammar and license match their canonical sources.
- Retire the Copilot-specific instructions directory. The root instructions carry the existing test and golden-file approval rule, and the Python implementation has its own development instructions. The ignored essays directory contained local metadata and was moved out of the checkout with the Finder metadata files.
