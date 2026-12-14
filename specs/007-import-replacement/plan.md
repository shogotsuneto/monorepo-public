# Implementation Plan: Import-Side Replacement and Exclusion

**Branch**: `feature/007-import-replacement` | **Date**: 2026-12-14 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/007-import-replacement/spec.md`

## Summary

Add `--rules <rule-file>` to `tools/import/import.sh`. The rule file, kept outside the target, holds
`replace` rules (fixed strings, applied to text-file contents, paths and symlink targets) and
`exclude` rules (exact source paths). A binary file containing a replace string is left out; a path
containing one is copied under the rewritten name. Submodules, Git LFS pointer files, escaping
symlinks and a top-level `ORIGIN` are left out instead of stopping the import. Everything is applied
to the staged copy before the secret scan, so the scan, the review markers and the private-location
check judge what will be published; when the copy differs, a scan of the unchanged copy tells the
person which findings the changes removed. `ORIGIN` lists the differences as `replaced:`, `renamed:`
and `excluded:` lines (paths with the rules applied, nothing else), and the commit message says the
copy differs. The record check validates the new keys. Constitution IV becomes 2.1.0; README and
AGENTS.md follow. An import 005 accepted, run without rules, is unchanged.

## Technical Context

**Language/Version**: bash, compatible with macOS bash 3.2 and BSD tools (as 005); perl 5 for content replacement
(research R4).

**Primary Dependencies**: git; gitleaks pinned in `.mise.toml` (fake in tests); perl, required only
when a replace rule is given.

**Storage**: the rule file (host, outside the repository); `projects/<name>/ORIGIN`.

**Testing**: `sh_test` targets `//tools/import:import_test`, `//tools/import:portability_test`,
`//tools/repo:projects_check_test`, with throwaway repositories and the fake gitleaks (research R9).

**Target Platform**: the maintainer's host (macOS or Linux) for real imports; Linux for tests.

**Project Type**: repository tooling (CLI script and a repository check).

**Performance Goals**: none beyond one extra scan when rules are given.

**Constraints**: no rule string in any output, file, path, record or message (FR-002, FR-009,
FR-011, SC-002); an import 005 accepted is unchanged without rules (FR-016); nothing written before
confirmation (005).

**Scale/Scope**: about 250 lines changed in `import.sh`, about 40 in `check_projects.sh`, tests, and
four documents.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Check | Result |
|---|---|---|
| I. Bazel | the procedure's tests are Bazel `sh_test` targets; the real import stays a manual host step, as 005 decided | Pass |
| II. One version | no new dependency is pinned; perl is a system tool used like git, checked at run time (research R4) | Pass |
| III. Self-contained projects | still the files of one commit; `ORIGIN` lists every difference, so the record stays exact | Pass |
| IV. Publishable by design | **amended by this change** (2.0.0 → 2.1.0): replacing or leaving out in the copy becomes a route beside fixing the source; scan and review still cover everything published, as published | Pass, through the amendment the spec asks for |
| V. Generated code / lockfiles | none | Pass |
| VI. Test first | every behaviour gets a failing test first (FR-017, research R9); four 005 refusal cases change to exclusion cases first | Pass |
| Workflow | spec 007 before heptapedal's import (006), which adopts it after merge | Pass |

Re-check after Phase 1: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/007-import-replacement/
├── spec.md
├── plan.md
├── research.md            # R1–R9
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── import-cli.md      # delta to the 005 command contract, rule file
│   └── origin-record.md   # delta to the 005 record contract
├── checklists/requirements.md
└── tasks.md               # /speckit-tasks
```

### Source Code (repository root)

```text
tools/import/import.sh              # --rules; tree walk with exclusions, renames, replacements; second scan; summary; record; message
tools/import/BUILD.bazel            # comment: points to this spec as well
tools/import/tests/import_test.sh   # new cases; four refusal cases become exclusion cases (research R9)
tools/import/tests/lib.sh           # helpers: write a rule file, assert no rule string leaked
tools/repo/check_projects.sh        # `replaced`, `renamed`, `excluded` keys
tools/repo/projects_check_test.sh   # new cases
.specify/memory/constitution.md     # IV, version 2.1.0, Sync Impact Report
README.md                           # "Importing a project"
AGENTS.md                           # "Decisions and how to find them"
```

**Structure Decision**: the change stays inside the existing procedure and check; no new tool or
target. Pointer comments name `specs/007-import-replacement` where its rules apply.

## Complexity Tracking

No violations to justify. The added dependency on perl (only with a replace rule) is explained in
research R4.
