# Implementation Plan: Import heptapedal into `projects/heptapedal/`

**Branch**: `feature/006-heptapedal-import` | **Date**: 2026-12-14 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/006-heptapedal-import/spec.md`

## Summary

Bring heptapedal in as the files of one commit of its private source,
`99bb63657300b453d1bb728e5af6f7d504b87bb8`, with the import procedure of
`specs/005-import-procedure`, `specs/007-import-replacement` and `specs/008-import-rule-drafts`, on
the host after this spec and plan are approved. An agent on the host, each action confirmed by the
maintainer, drafts the rule files and corrects `rules.tsv`; the maintainer runs the import with
them and types `yes`, runs the check block of the quickstart, and pushes. The pull request ends with
heptapedal under `projects/heptapedal/`, marked as not yet integrated, with an `ORIGIN` that names
no source location, says the history is not readable here, and lists the paths the rules changed
or left out. No file of heptapedal is adapted beyond the rules; integration is the next spec. The
only change made by an agent in the container after the import is the README roadmap row.

## Technical Context

**Language/Version**: no new code. The procedure is bash (`tools/import/import.sh`); heptapedal
itself (Rust / Leptos) is copied, not built (`.bazelignore`). The quickstart's check block is bash
run once on the host.

**Primary Dependencies**: the import procedure (005, 007, 008); gitleaks pinned in `.mise.toml`;
perl; git on the host with access to the private source; Claude Code on the host with this
repository's settings (deny rule for `secrets*.tsv`).

**Storage**: files in this repository: `projects/heptapedal/**`, `.bazelignore`, `README.md`.

**Testing**: no new tests. The existing checks cover the result: `//tools/repo:projects_test`
(`ORIGIN` and the not-yet-integrated list), `//tools/repo:repo_spec_refs_test` (skips the marked
project), CI's gitleaks job over the pushed branch. Host-side checks in [quickstart.md](quickstart.md).

**Target Platform**: the maintainer's host (import, push); the agent container (roadmap commit,
checks, pull request).

**Project Type**: repository change (an import), no deliverable code.

**Performance Goals**: none.

**Constraints**: the source's location must never be written here (FR-001); the import commit must
match the approved source commit, except for the differences `ORIGIN` lists (FR-002, SC-002); the
import runs only after approval (005 FR-021a); no one opens `secrets.tsv`, and the final `yes` is
the maintainer's (FR-007a).

**Scale/Scope**: one project, one source commit, one import commit plus one documentation commit.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Check | Result |
|---|---|---|
| I. Bazel is the source of truth | heptapedal is excluded from `//...` by the temporary not-yet-integrated exception, listed in the README; `bazel test //...` and lint must pass after the import (FR-009) | Pass (named exception) |
| II. One version rule | heptapedal keeps its own pins until integration: the named temporary exception, ended by the integration spec | Pass (named exception) |
| III. Self-contained projects | lives in `projects/heptapedal/`; `ORIGIN` records the commit; files only. Own licence: not added now, root MIT applies until integration (research R3) — 005 allows this with a warning; the integration spec closes it | Pass, with the licence deferred to integration |
| IV. Publishable by design | scan of the result and review before anything is written; findings and concerns fixed in the copy by drafted rules, recorded in `ORIGIN` (2.1.0, research R4); private location replaced and never written (R1, R4); approval before push | Pass |
| V. Generated code / lockfiles | the source's lockfiles are copied as they are; no generated code added by this change. Whether the source contains generated files is checked at review | Pass |
| VI. Test first | no behaviour is added or changed; the existing checks verify the result | Not applicable |
| Workflow | spec → plan → tasks → analyze → draft PR approval → import on host | Pass |

Re-check after Phase 1: unchanged. No violation needs justification.

## Project Structure

### Documentation (this feature)

```text
specs/006-heptapedal-import/
├── spec.md
├── plan.md              # this file
├── research.md          # decisions particular to this import (R1–R9)
├── data-model.md        # the ORIGIN values, the import commit, the project's states
├── quickstart.md        # the run on the host, the check block, the checks
├── contracts/
│   └── import-run.md    # the exact arguments for tools/import/import.sh
├── checklists/
│   └── requirements.md
└── tasks.md             # /speckit-tasks
```

### Repository changes

```text
projects/heptapedal/          # added by the import commit (host): the source's files + ORIGIN
.bazelignore                  # + projects/heptapedal (import commit)
README.md                     # not-yet-integrated list (import commit); roadmap row (agent, after)
```

**Structure Decision**: no source tree is created by hand. Everything under `projects/heptapedal/`
comes from the import commit; the agent's only edit outside `specs/` is the README roadmap row
(research R6).

## Order of work

1. Agent (container): spec, plan, tasks, analyze; draft pull request; ask for approval.
2. Host ([quickstart.md](quickstart.md) steps 1–7): the agent on the host drafts and corrects the
   rules and reports the corrections; the maintainer imports and types `yes`; tests and the check
   block; the maintainer pushes.
3. Agent (container): pull, run the checks, add the roadmap commit, confirm CI, mark the pull
   request ready for review with the archive of the source noted as pending.
4. Maintainer: merge with a merge commit; archive the source; delete the draft directory.

## Complexity Tracking

No constitution violations to justify.
