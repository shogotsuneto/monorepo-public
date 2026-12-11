# Implementation Plan: Spec Links That Survive the Merge

**Branch**: `feature/002-pr-spec-link` | **Date**: 2026-12-11 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/002-pr-spec-link/spec.md`

## Summary

The pull request template and `AGENTS.md` tell authors to link the spec directory on `main`
(research.md R1), noting that the link resolves only after merge.

## Technical Context

**Language/Version**: Markdown

**Primary Dependencies**: none

**Storage**: N/A

**Testing**: `bazel test //...` (unchanged; `//tools/repo:repo_spec_refs_test` reads the new text,
whose placeholders contain no three-digit number). SC-001 is checked by hand on this pull request after merge.

**Target Platform**: GitHub pull requests

**Project Type**: Repository documentation

**Performance Goals**: N/A

**Constraints**: English; public

**Scale/Scope**: two files

## Constitution Check

| Principle | Status | Notes |
|---|---|---|
| I. Bazel | Pass | No build change; existing tests still run |
| II. One Version | Pass | No dependencies |
| III. Projects self-contained | Pass | Root documentation only |
| IV. Publishable | Pass | No secrets |
| V. Generated code / lockfiles | Pass | None |
| VI. Test first | Pass | No new behaviour to test automatically; SC-001 is a manual check after merge |

## Project Structure

### Documentation (this feature)

```text
specs/002-pr-spec-link/
├── spec.md
├── plan.md
├── research.md
├── quickstart.md
├── checklists/requirements.md
└── tasks.md
```

No data model or contracts: the change is two lines of guidance.

### Source Code (repository root)

```text
.github/pull_request_template.md   # Spec: line in its lasting form; note on 404 before merge
AGENTS.md                          # "Git and pull requests": require the main-branch link, and why
```

**Structure Decision**: edit the two existing files.
