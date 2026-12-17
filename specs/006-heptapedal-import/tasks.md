---

description: "Tasks for importing heptapedal"
---

# Tasks: Import heptapedal into `projects/heptapedal/`

**Input**: Design documents from `specs/006-heptapedal-import/`

**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md),
[data-model.md](data-model.md), [contracts/import-run.md](contracts/import-run.md),
[quickstart.md](quickstart.md)

**Tests**: No behaviour is added (constitution VI not applicable, plan). The result is checked by
the existing repository checks, the procedure's own scan, and the check block of quickstart.md
step 6.

**Who**: `[container]` the agent in the agent container; `[host agent]` an agent on the host whose
every action the maintainer confirms, or the maintainer; `[maintainer]` the maintainer only
(FR-007a).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: the user story in spec.md the task serves

## Phase 1: Setup

- [X] T001 [container] Take main into `feature/006-heptapedal-import` (specs 007 and 008) and revise
  `specs/006-heptapedal-import/` (spec, plan, research, data-model, contracts/import-run.md,
  quickstart.md) for drafted rule files

---

## Phase 2: User Story 1 - Decide what is imported, before anything is published (Priority: P1)

**Goal**: the maintainer approves the decisions with no heptapedal file published.

**Independent Test**: spec.md User Story 1.

- [X] T002 [US1] [container] Run `/speckit-analyze`, fix its findings, run `bazel test //...` and
  `bazel build --config=lint //...`, push, and open the draft pull request (`gh pr create --base
  main --draft`, body per `.github/pull_request_template.md`, no source location); ask the
  maintainer to approve the spec and plan
- [X] T003 [US1] [maintainer] Approve the spec and plan in the pull request

**Checkpoint**: approval is the decision to publish heptapedal's files.

---

## Phase 3: User Story 2 - Run the import on the host (Priority: P1) 🎯 MVP

**Goal**: one import commit with heptapedal's files, concerns fixed by rules, checked against the
source.

**Independent Test**: spec.md User Story 2.

- [ ] T004 [US2] [host agent] quickstart.md step 1: check out the branch at its pushed head, clean
- [ ] T005 [US2] [host agent] Draft the rules with contracts/import-run.md step 1 into
  `~/import-drafts/heptapedal` (FR-012, research R9); read the review list and the draft block;
  never open `secrets.tsv`
- [ ] T006 [US2] [host agent] Correct `~/import-drafts/heptapedal/rules.tsv` per quickstart.md
  step 3 and research.md R4; report each correction in the conversation by file name and reason
  only (FR-012); prepare the import command of contracts/import-run.md step 2 as one line
- [ ] T007 [US2] [maintainer] Run the import command in their own terminal; read the list per
  quickstart.md step 4; type `yes` (FR-007a). A refusal or a concern no rule settles goes back to
  T006, or to FR-004's fallback
- [ ] T008 [US2] [host agent] quickstart.md step 5: `bazel test //...` and
  `bazel build --config=lint //...` pass (FR-009)
- [ ] T009 [US2] [host agent] quickstart.md step 6: the check block prints `All checks passed.`;
  the single-name counts match what T006 kept (SC-002, SC-006)
- [ ] T010 [US2] [maintainer] Push the branch from the host (quickstart.md step 7); keep the draft
  directory

**Checkpoint**: heptapedal's files are on the branch, scanned and checked.

---

## Phase 4: User Story 3 - Leave heptapedal ready for integration (Priority: P2)

**Goal**: the README says what is next; the pull request records what was done.

**Independent Test**: spec.md User Story 3.

- [X] T011 [US3] [container] `git pull --ff-only`; `bazel test //...` and
  `bazel build --config=lint //...` pass
- [X] T012 [US3] [container] Update the Phase 3 row of the roadmap in `README.md`: import done,
  integration next (FR-010, research R6); commit and push
- [X] T013 [US3] [container] Confirm CI with `gh pr checks` (SC-003, SC-004); write the pull request
  description: the results of T007–T009 without strings, the corrections reported in T006 by file
  name and reason; mark the pull request ready for review

---

## Phase 5: After merge (optional, outside this repository)

- [ ] T014 [maintainer] Optional: archive the source (FR-011); delete `~/import-drafts/heptapedal`
  (FR-012, advised). The pull request does not wait for or record it

---

## Dependencies & Execution Order

- T001 → T002 → T003 (approval) → T004 → T005 → T006 → T007 → T008, T009 → T010 → T011 → T012 →
  T013 → merge → (optional) T014.
- T008 and T009 may run in either order; both before T010.
- Nothing runs in parallel across the host and the container: the host's push (T010) is what the
  container continues from.

## Implementation Strategy

1. Approval before anything is drafted or imported (US1).
2. The import, with the drafts and the person's `yes` (US2), checked before the push.
3. The roadmap and the pull request record (US3). After the merge, optionally, the source is archived
   and the drafts deleted.
