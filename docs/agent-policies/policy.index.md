# Enzo agent policy index
These six project-owned records were explicitly adopted for Enzo on 2026-11-02; the [agent-policy migration spike](../archive/agent-policy-migration.md) records the decision and verification. Use this index for policy status, scope and prerequisite discovery. Enzo’s sole policy location is `docs/agent-policies/`; no legacy policy locator is configured. The [root instructions](../../AGENTS.md#tests-and-golden-files) govern fixture and golden-file approval, and the [Python implementation instructions](../../implementations/python/AGENTS.md) cover interpreter development. The workflow package’s own policy copies do not adopt policies for Enzo.

Kernel records are frozen copies from Project Workflows provider `79dddf9742c282d184c65d5c5ef87a142900897f`. Operational records preserve the mapped AGENTS obligations. The migration spike records source hashes, semantic review, the no-legacy-policy finding and retained procedural owners. No numbered identities or retired records were found. Human/product design intent remains with README and the retained roadmap.

<!-- agent-policies:start -->
| ID | Policy | Type | Scope | Status | Revised |
| --- | --- | --- | --- | --- | --- |
| ADOPT-POLICIES | [Adopt agent policies explicitly](_ADOPT-POLICIES-require-explicit-adoption.md) | kernel | Agent treatment of policy obligations, skill procedures and local policy decisions. | adopted | 2026-11-02 |
| PRESERVE-IDENTITY | [Preserve obligation identity](_PRESERVE-IDENTITY-retain-meaning-and-history.md) | kernel | Agent continuity, dependency impact and retirement of policy identities. | adopted | 2026-11-02 |
| RESOLVE-DEPENDENCIES | [Resolve prerequisites before loading](_RESOLVE-DEPENDENCIES-load-prerequisites-once.md) | kernel | Agent discovery and loading of applicable adopted policy prerequisites. | adopted | 2026-11-02 |
| PRESERVE-EXPLORATION | [Preserve exploratory intent](PRESERVE-EXPLORATION-preserve-exploratory-intent.md) | operational | Enzo language design and implementation, retained roadmap and syntax explorations. | adopted | 2026-12-20 |
| PRESERVE-WORK | [Preserve concurrent work and Git boundaries](PRESERVE-WORK-preserve-concurrent-work-and-git-boundaries.md) | operational | Agent edits and local checkpoints in this Enzo checkout. | adopted | 2026-11-02 |
| VALIDATE-CHANGES | [Validate changes with their owning instructions](VALIDATE-CHANGES-validate-changes-with-their-owning-instructions.md) | operational | Validation, test placement, and prose edits for Enzo documentation, workflows, and code. | adopted | 2026-12-21 |
<!-- agent-policies:end -->
