# Implementation Plan: Share a Plain Picture and Confirm Implicit Decisions Around Spec Kit Steps

**Branch**: `feature/010-shared-picture` | **Date**: 2026-12-17 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/010-shared-picture/spec.md`

## Summary

`AGENTS.md` gets the conversation steps: a picture before the spec, the list of defaults after specify,
four fixed viewpoints in clarify, and a summary after plan and when the pull request is marked ready
(research.md R1, R2). The constitution gets the principle that people review drafts instead of writing
inputs (2.1.0 → 2.2.0, R3). A project override of the spec template adds "Who Does What" (R4), and a new
test keeps it equal to the bundled template plus that section (R5). The pull request template gets a place
for what changed from the plan (R6). The container's instructions and the README are brought into line
(R7). The proposed wording is in [contracts/rule-text.md](contracts/rule-text.md).

## Technical Context

**Language/Version**: Markdown; Bash (test only)

**Primary Dependencies**: none

**Storage**: N/A

**Testing**: `bazel test //...`. New `//tools/repo:spec_template_test`, written first and seen to fail.
Rules in prose are checked by reading, per [quickstart.md](quickstart.md).

**Target Platform**: this repository's working rules, for every coding agent used here

**Project Type**: Repository governance and documentation

**Performance Goals**: N/A

**Constraints**: English and public (constitution IV). No edits to files Spec Kit generates, no preset or
extension (FR-012). `.devcontainer/agent-bootstrap.md` takes effect only in containers recreated after
the merge; `AGENTS.md` takes effect at once.

**Scale/Scope**: 8 existing files edited, 2 new files (the override and the test)

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle / rule | Status | Notes |
|---|---|---|
| I. Bazel | Pass | The new check is a Bazel test |
| II. One Version | Pass | No dependencies |
| III. Projects self-contained | Pass | Root rules and checks only |
| IV. Publishable | Pass | The picture stays in the conversation; what the spec records leaves private details out (FR-003) |
| V. Generated code / lockfiles | Pass | None. The override is a maintained file, not generated |
| VI. Test first | Pass | The template test is seen to fail before the override exists. Prose rules have no automatic check |
| Development Workflow | Pass | Only bundled extensions and presets: an override is neither (R4) |
| Governance | Pass | Amendment by pull request, MINOR (a section materially expanded); `AGENTS.md` changes in the same pull request |

Re-check after Phase 1: unchanged, all pass. No Complexity Tracking entries.

## Project Structure

### Documentation (this feature)

```text
specs/010-shared-picture/
├── spec.md
├── plan.md
├── research.md
├── quickstart.md
├── contracts/rule-text.md      # proposed wording of the rules and the template section
├── checklists/requirements.md
└── tasks.md                    # /speckit-tasks
```

No `data-model.md`: nothing is stored; the spec's Key Entities are parts of a conversation.

### Source Code (repository root)

```text
AGENTS.md                                       # workflow steps; new "Confirming with the person"
.specify/memory/constitution.md                 # Roles of People and Agents; 2.2.0; Sync Impact Report
.specify/templates/overrides/spec-template.md   # new: bundled template + "Who Does What"
.github/pull_request_template.md                # new section "Changed from the plan"
.devcontainer/agent-bootstrap.md                # new feature: the picture comes before the branch
README.md                                       # How changes are made
.mise.toml                                      # comment: the override after a Spec Kit upgrade
BUILD.bazel                                     # exports the two templates to //tools/repo
tools/repo/BUILD.bazel                          # spec_template_test
tools/repo/spec_template_test.sh                # new
```

**Structure Decision**: rules go in the documents agents already read; the only code is one small test
beside the repository's other invariants.
