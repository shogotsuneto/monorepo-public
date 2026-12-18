# Implementation Plan: A go-ahead instead of an approval, and issues for work after the merge

**Branch**: `feature/013-go-ahead-and-followups` | **Date**: 2026-12-18 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/013-go-ahead-and-followups/spec.md`

## Summary

Reword the rules so that the only permission waited for is the go-ahead before implementation, say
what it means (permission to start; every decision stays open; the documents are a record, not an
agreement), stop asking people to confirm lists, and track work that can only be done after a merge
in issues. The new wording is in [contracts/rule-text.md](contracts/rule-text.md).

## Technical Context

**Language/Version**: Markdown only

**Primary Dependencies**: none

**Storage**: N/A

**Testing**: `bazel test //...` (existing checks on references and templates); reading, per [quickstart.md](quickstart.md)

**Target Platform**: the repository's documents that hold rules

**Project Type**: rules and documentation

**Performance Goals**: N/A

**Constraints**: merged `specs/` are not edited; the constitution is amended with a version bump

**Scale/Scope**: `AGENTS.md`, `.specify/memory/constitution.md`, `README.md`,
`.devcontainer/agent-bootstrap.md`, `.github/pull_request_template.md`

## Constitution Check

- **I. Bazel decides**: `bazel test //...` and the lint build run; no new target (research R4).
- **II–V**: not touched.
- **VI. Test first**: no behaviour of code changes; nothing to test first (research R4).
- **Development Workflow**: this change amends one sentence of it (FR-012), asked of and answered by
  the maintainer; the version goes from 2.2.0 to 2.3.0 (research R2). The amendment is part of this
  pull request, reviewed by a human, as Governance requires.
- **Roles of People and Agents**: unchanged; a human still reviews and merges the pull request.

No deviation.

## Project Structure

```text
specs/013-go-ahead-and-followups/
├── spec.md, plan.md, research.md, quickstart.md, tasks.md
├── checklists/requirements.md
└── contracts/rule-text.md      # the wording to put into the rules

AGENTS.md                               # workflow steps 1, 4, 6; "Confirming with the person" rewritten
                                        # as "Talking with the person"; follow-up issues
.specify/memory/constitution.md         # one sentence; version and Sync Impact Report
README.md                               # "How changes are made"
.devcontainer/agent-bootstrap.md        # the section's new name
.github/pull_request_template.md        # follow-up issues under "Not verified"
```

No data model: the change holds no data.

## Complexity Tracking

Nothing to justify.
