# Agent Instructions
Enzo is an exploratory language and toy interpreter. Read [README](README.md) for the author's design intent.

## Agent policies
Read the project-owned [agent policy index](docs/agent-policies/policy.index.md) for status and scope. Use `docs/agent-policies/` as Enzo’s only policy location. Load applicable adopted records and their complete prerequisite closures through that index. The three adopted kernel policies govern policy work; package updates do not adopt bundled candidates for Enzo.

Use the task-specific [Create](project-workflows/create-agent-policy/SKILL.md), [Edit](project-workflows/edit-agent-policy/SKILL.md), [Review](project-workflows/review-agent-policies/SKILL.md), [Adopt](project-workflows/adopt-agent-policies/SKILL.md) and [Retire](project-workflows/retire-agent-policy/SKILL.md) procedures.

## Project workflows
This repository adopts the complete [Project Workflows](project-workflows/README.md) collection. Read [workflow.toml](docs/workflow.toml), then load `project-workflows/<skill-name>/SKILL.md` before global seeds. The collection uses an exact detached shared-source pin; project configuration and local procedures stay outside the package. The parent gitlink records the exact revision. Use [update-project-workflows](project-workflows/update-project-workflows/SKILL.md) for future reconciliation.

`TODO.md` is the canonical coordination index for the retained language roadmap and spike links. Language syntax sketches live in [`docs/syntax-explorations/`](docs/syntax-explorations/). Spike pairs use `docs/active-spikes/`. General captured or parked subjects may use individual `docs/scratch/` notes. [Preserve exploratory intent](docs/agent-policies/PRESERVE-EXPLORATION-preserve-exploratory-intent.md) governs the roadmap, deferred work, and syntax explorations.

Use [Coordinate Project Contribution](project-workflows/coordinate-project-contribution/SKILL.md) to start contribution and review work under this project’s existing human direction. Each agent keeps its own spike; a branch may carry several spikes/issues and later reviews. Existing privacy, validation and publication rules remain authoritative.

### Local collaborator setup
From the repository root, initialize the pinned workflow submodule.

```sh
git submodule update --init -- project-workflows
```

Follow the [collaborator setup guide](project-workflows/README.md#join-an-existing-project) for your client. The [adoption archive](docs/archive/project-workflows-adoption.md) records the rollout.

## Tests and golden files
Get Aslan's explicit approval before changing a test case or golden file, including corrections to stale or invalid expectations. Use the [Python interpreter instructions](implementations/python/AGENTS.md) when working on that implementation or running its tests.

Follow the [test placement policy](docs/agent-policies/VALIDATE-CHANGES-validate-changes-with-their-owning-instructions.md#test-at-the-interface-that-promises-the-behavior) when choosing between the shared Enzo suite and Rust library tests.

## Changes and validation
Follow [Preserve concurrent work and Git boundaries](docs/agent-policies/PRESERVE-WORK-preserve-concurrent-work-and-git-boundaries.md) and [Validate changes with their owning instructions](docs/agent-policies/VALIDATE-CHANGES-validate-changes-with-their-owning-instructions.md).

For changes to Enzo’s parser or evaluator, cite the language reference for the affected behavior, review the diff for newly accepted syntax or builtins, and verify a minimal example through the CLI. For a behavior fix, show that the example fails before the fix and passes afterward.
