# Implementation Plan: Documentation-Only Changes and Minor Fixes Without a Spec, When a Human Asks

**Branch**: `feature/004-small-change-exception` | **Date**: 2026-12-12 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/004-small-change-exception/spec.md`

## Summary

Add a second exception to Spec Kit in the constitution (1.1.0 → 1.2.0): a person may explicitly
ask for a documentation-only change or a minor fix without a spec, and the pull request is its
record (research.md R1). `AGENTS.md` gets the procedure: `docs/<slug>` and `fix/<slug>` branches,
a pull request opened ready for review whose description replaces the spec link with a no-spec
statement, the quoted request and the reason; when an agent may propose the route; and how the
decision trail ends at such a pull request (R2–R5). The pull request template shows both forms
(R4). The agent container's instructions and auto-mode context accept `docs/*` and `fix/*` as work
branches, checked by `//tools/agent:config_test` (R6, R7). README is brought up to date (R8).
Rulesets, CI, the Spec Kit git extension and the pre-push hook stay as they are (spec Background).

## Technical Context

**Language/Version**: Markdown, JSON (`.devcontainer/managed-settings.json`), Bash (test only)

**Primary Dependencies**: none

**Storage**: N/A

**Testing**: `bazel test //...`. `//tools/agent:config_test` gains checks that the auto-mode context
and the container instructions name `docs/*` and `fix/*` as work branches (written first, seen to
fail). `//tools/repo:repo_spec_refs_test` reads the new text (placeholders use `NNN`, never a real
number). Rules in prose are checked by reading, per quickstart.md.

**Target Platform**: this repository's working rules; the agent container (Claude Code, Codex)

**Project Type**: Repository governance and documentation

**Performance Goals**: N/A

**Constraints**: English and public (constitution IV). `.github/workflows/` untouched. Changes to
`.devcontainer/` take effect only in containers recreated after merge.

**Scale/Scope**: 7 files changed, plus one test file and the root `BUILD.bazel`

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle / rule | Status | Notes |
|---|---|---|
| I. Bazel | Pass | New checks are added to an existing Bazel test; `bazel test //...` and the lint build decide |
| II. One Version | Pass | No dependencies |
| III. Projects self-contained | Pass | Root rules and agent tooling only |
| IV. Publishable | Pass | No secrets. Quoted requests go into public pull requests, so the rules require English and no private content (R4) |
| V. Generated code / lockfiles | Pass | None |
| VI. Test first | Pass | The container-config checks are written before the change and seen to fail (R7). Prose rules have no automatic check; quickstart.md walks the spec's scenarios by reading |
| Development Workflow | Pass | This amendment itself goes through Spec Kit, as the issue requires |
| Governance: amendments | Pass | Pull request with human review; version 1.2.0 (MINOR: section materially expanded); `AGENTS.md` updated in the same change, so the two do not disagree |

Re-check after Phase 1: unchanged, all pass. No Complexity Tracking entries.

## Project Structure

### Documentation (this feature)

```text
specs/004-small-change-exception/
├── spec.md
├── plan.md
├── research.md
├── quickstart.md
├── contracts/no-spec-pull-request.md   # branch names and the pull request description form
├── checklists/requirements.md
└── tasks.md                            # /speckit-tasks
```

No `data-model.md`: the only "entity" is the no-spec pull request, whose fields are its
description form, specified in `contracts/no-spec-pull-request.md`.

### Source Code (repository root)

```text
.specify/memory/constitution.md       # Development Workflow: second exception, rationale, 1.2.0, Sync Impact Report
AGENTS.md                             # Development workflow: no-spec procedure; Decisions trail; Git and pull requests
.github/pull_request_template.md      # Spec link or the no-spec block
.devcontainer/agent-bootstrap.md      # work branches feature/ docs/ fix/; starting a no-spec change
.devcontainer/managed-settings.json   # autoMode.environment: docs/* and fix/* pushes routine
README.md                             # Coding agents in containers; How changes are made; Where decisions are recorded
BUILD.bazel                           # //:agent_config also exports agent-bootstrap.md
tools/agent/tests/config_test.sh      # checks for the two container files above
```

**Structure Decision**: edit existing files only; no new code or targets.
