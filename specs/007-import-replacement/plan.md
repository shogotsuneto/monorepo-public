# Implementation Plan: Import-Side String Replacement

**Branch**: `feature/007-import-replacement` | **Date**: 2026-12-14 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/007-import-replacement/spec.md`

## Summary

Add `--replace <rule-file>` to `tools/import/import.sh`: fixed-string rules, read from a file
outside the target, applied to the staged copy before the secret scan, so that the scan, the review
markers and the private-location check judge what will be published. When rules are given, a first
scan of the unreplaced copy tells the person which findings the rules removed; the second scan must
be clean. `ORIGIN` lists each replaced file as a `replaced:` line, and the commit message says that
strings were replaced; no original string is recorded or printed. The record check accepts and
validates the new key. Constitution IV becomes 2.1.0; README and AGENTS.md follow. Without
`--replace`, nothing changes.

## Technical Context

**Language/Version**: bash, compatible with macOS bash 3.2 and BSD tools (as 005); perl 5 for the
replacement itself (research R3).

**Primary Dependencies**: git; gitleaks pinned in `.mise.toml` (fake in tests); perl, required only
with `--replace`.

**Storage**: files: the rule file (host, outside the repository); `projects/<name>/ORIGIN`.

**Testing**: `sh_test` targets `//tools/import:import_test`, `//tools/import:portability_test`,
`//tools/repo:projects_check_test`, with throwaway repositories and the fake gitleaks (research R8).

**Target Platform**: the maintainer's host (macOS or Linux) for real imports; Linux for tests.

**Project Type**: repository tooling (CLI script and a repository check).

**Performance Goals**: none beyond one extra scan when rules are given.

**Constraints**: no rule string in any output, file, record or message (FR-002, FR-009, SC-002);
without rules, byte-identical behaviour (FR-014); nothing written before confirmation (005).

**Scale/Scope**: about 150 lines added to `import.sh`, about 30 to `check_projects.sh`, tests, and
four documents.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Check | Result |
|---|---|---|
| I. Bazel | the procedure's tests are Bazel `sh_test` targets; the real import stays a manual host step, as 005 decided | Pass |
| II. One version | no new dependency is pinned; perl is a system tool used like git, checked at run time (research R3) | Pass |
| III. Self-contained projects | unchanged: files of one commit, `ORIGIN` records it; `replaced:` makes the record exact again | Pass |
| IV. Publishable by design | **amended by this change** (2.0.0 → 2.1.0): replacement in the copy becomes a third route; scan and review still cover everything published, after replacement | Pass, through the amendment the spec asks for |
| V. Generated code / lockfiles | none | Pass |
| VI. Test first | every behaviour gets a failing test first (FR-015, research R8) | Pass |
| Workflow | spec 007 before heptapedal's import (006), which adopts it after merge | Pass |

Re-check after Phase 1: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/007-import-replacement/
├── spec.md
├── plan.md
├── research.md            # R1–R8
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── import-cli.md      # delta to the 005 command contract
│   └── origin-record.md   # delta to the 005 record contract
├── checklists/requirements.md
└── tasks.md               # /speckit-tasks
```

### Source Code (repository root)

```text
tools/import/import.sh              # --replace; new step between staging and the scan; summary; record; message
tools/import/BUILD.bazel            # comment: points to this spec as well
tools/import/tests/import_test.sh   # new cases (research R8)
tools/import/tests/lib.sh           # helpers: write a rule file, assert no string leaked
tools/repo/check_projects.sh        # `replaced` key
tools/repo/projects_check_test.sh   # new cases
.specify/memory/constitution.md     # IV, version 2.1.0, Sync Impact Report
README.md                           # "Importing a project"
AGENTS.md                           # "Decisions and how to find them"
```

**Structure Decision**: the change stays inside the existing procedure and check; no new tool or
target. Pointer comments name `specs/007-import-replacement` where its rules apply.

## Complexity Tracking

No violations to justify. The added dependency on perl (only with `--replace`) is explained in
research R3.
