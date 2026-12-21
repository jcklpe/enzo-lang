---
id: VALIDATE-CHANGES
type: operational
scope: "Validation, test placement, and prose edits for Enzo documentation, workflows, and code."
status: adopted
authority: "Aslan approved the six-policy Enzo migration slate and AGENTS routing on 2026-11-02 and directed the shared-suite and Rust testing amendment on 2026-12-21."
revised: "2026-12-21"
depends_on: ["ADOPT-POLICIES"]
related_to: []
---
# Validate changes with their owning instructions
For documentation/workflow changes, validate links, frontmatter, configuration, ancestry, and exact submodule pins. Inspect the current implementation's own test instructions before code changes; no new runtime/build process is established by this adoption. Keep prose paragraphs on single lines and avoid unrelated reformatting.

## Test at the interface that promises the behavior
Place tests for behavior observable through Enzo programs or the Enzo CLI in the [shared Enzo suite](../../tests/). This covers language semantics and command behavior, including REPL recovery, stdout, stderr, and process exit status. Keep those expectations implementation-independent so each implementation can run the same checks.

Use Rust tests for contracts that require access to the Rust library API, such as execution stopping when an embedding host's output callback returns an error. Cover language and CLI behavior through the shared suite to avoid maintaining duplicate expectations in implementation-specific suites.
