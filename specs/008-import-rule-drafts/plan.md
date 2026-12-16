# Implementation Plan: Draft Rule Files for the Import

**Branch**: `feature/008-import-rule-drafts` | **Date**: 2026-12-16 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/008-import-rule-drafts/spec.md`

## Summary

Add `--draft-rules <dir>` to `tools/import/import.sh`. It runs the import's steps up to the review
list and, instead of asking for confirmation, writes two rule files in the 007 format: `secrets.tsv`
(each secret-scan finding replaced by `REDACTED`, written by perl straight from an unredacted
report in the private temporary directory) and `rules.tsv` (location URL forms of a private source
replaced by this repository's URL, notes on remaining single names, exclusions in force for
credentials-like or personal-data-like files and for findings that cannot be rules). A simulation
in the order the import will apply them guarantees every drafted rule matches. `--rules` becomes
repeatable, messages name rules as `<file> line N`, and a rule matching only inside entries left out
by exclude rules is accepted. `.claude/settings.json` denies agents reading `secrets*.tsv`
anywhere; README and AGENTS.md describe the flow: an agent drafts and corrects, the person runs the
final import from one pasted command and types `yes`.

## Technical Context

**Language/Version**: bash, compatible with macOS bash 3.2 and BSD tools (as 005 and 007); perl 5
with core `JSON::PP` for drafting (research R2, R3).

**Primary Dependencies**: git; gitleaks pinned in `.mise.toml` (fake in tests); perl, required for
replace rules (007) and for draft mode.

**Storage**: the draft directory and rule files on the host, outside the repository.

**Testing**: `sh_test` targets `//tools/import:import_test`, a new `//tools/import:draft_test`,
`//tools/import:portability_test`, with throwaway repositories and the fake gitleaks, which reports
the matched token as `Secret` unless `--redact` is given (research R12).

**Target Platform**: the maintainer's host (macOS or Linux) for real runs; Linux for tests.

**Project Type**: repository tooling (CLI script), agent settings, documents.

**Performance Goals**: none; the draft is one import run without the write.

**Constraints**: no drafted or rule string in any output (FR-005, SC-003); secrets never pass
through a shell variable or argument (research R2); an import with one rule file or none behaves as
in 007 apart from rule names (FR-011); nothing written to the target in draft mode.

**Scale/Scope**: about 250 lines in `import.sh` (a perl drafting part of about 120), a new test file,
changed expectations in `import_test.sh`, two deny rules, three documents.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Check | Result |
|---|---|---|
| I. Bazel | tests are Bazel `sh_test` targets; real runs stay manual host steps, as 005 decided | Pass |
| II. One version | no new pinned dependency; perl and its core `JSON::PP` are system tools, checked at run time | Pass |
| III. Self-contained projects | unchanged: the copy and its record are as in 007 | Pass |
| IV. Publishable by design | the scan and review still decide; drafted exclusions are in force, so the default errs toward not publishing; the person still reads the real list before `yes` | Pass |
| V. Generated code / lockfiles | none | Pass |
| VI. Test first | each behaviour gets a failing test first (FR-012); changed 007 expectations are changed first | Pass |
| Workflow | spec 008 before heptapedal's import (006), which adopts it | Pass |

Re-check after Phase 1: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/008-import-rule-drafts/
├── spec.md
├── plan.md
├── research.md            # R1–R12
├── data-model.md
├── quickstart.md
├── contracts/
│   └── import-cli.md      # delta to the 005 and 007 command contracts
├── checklists/requirements.md
└── tasks.md               # /speckit-tasks
```

### Source Code (repository root)

```text
tools/import/import.sh               # --draft-rules, repeatable --rules, rule names, FR-008
tools/import/tests/lib.sh            # fake gitleaks: real Secret unless --redact; helpers
tools/import/tests/draft_test.sh     # new: draft mode cases
tools/import/tests/import_test.sh    # several rule files; "<file> line N" expectations
tools/import/BUILD.bazel             # draft_test target, pointer comment
.claude/settings.json                # deny Read/Edit of //**/secrets*.tsv
README.md                            # "Importing a project": draft → correct → import
AGENTS.md                            # agents never open the secret file, never answer the prompt
```

**Structure Decision**: everything lives in the existing import tool and its tests; no new script
(research R1).

## Complexity Tracking

No violations.
