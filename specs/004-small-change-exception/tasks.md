---

description: "Tasks for Documentation-Only Changes and Minor Fixes Without a Spec, When a Human Asks"
---

# Tasks: Documentation-Only Changes and Minor Fixes Without a Spec, When a Human Asks

**Input**: Design documents from `specs/004-small-change-exception/`

**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md),
[contracts/no-spec-pull-request.md](contracts/no-spec-pull-request.md), [quickstart.md](quickstart.md)

**Tests**: one automated case in `//tools/agent:config_test` for the agent container's branch
handling (research.md R7), written first and seen to fail (constitution VI). The prose rules are
checked by reading, per quickstart.md §2–§4.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: the user story in spec.md the task serves

## Phase 1: Foundational (the principle)

**Purpose**: the constitution states the exception that every other file refers to. Blocks all stories.

- [X] T001 Amend `.specify/memory/constitution.md` "Development Workflow" per research.md R1: opening
  sentence, the second exception bullet (who asks, documentation-only and its exclusions including
  rule-holding documents and merged `specs/`, minor fix, agents never choose it, work needing a
  decision moves to a spec, the merging person confirms it qualifies), the rewritten rationale
  sentence; version 1.2.0, Last Amended set to the date of the change, Sync Impact Report updated (FR-001–FR-006)

**Checkpoint**: the constitution and the current `AGENTS.md` now disagree until Phase 3 is done;
finish within this pull request.

---

## Phase 2: User Story 1 - Ask for a small change without a spec (Priority: P1) 🎯 MVP

**Goal**: a person can ask for a documentation-only change or minor fix without a spec, and the
agent produces a `docs/` or `fix/` branch and a ready pull request in the contract's form.

**Independent Test**: quickstart.md §1, §2 (rows 2 and 9) and §4.

### Test first

- [X] T002 [US1] Add `.devcontainer/agent-bootstrap.md` to the `//:agent_config` filegroup in
  `BUILD.bazel`, and add a case to `tools/agent/tests/config_test.sh`: the `autoMode.environment`
  block of `.devcontainer/managed-settings.json` names `feature/*`, `docs/*` and `fix/*` as routine
  pushes, and `agent-bootstrap.md` names all three as work branches. Give the case a pointer
  comment to `specs/004-small-change-exception/research.md` (R7), as the file's header does for
  specs/003. Run
  `bazel test //tools/agent:config_test` and confirm it fails on the missing `docs/*` and `fix/*` (R7)

### Implementation

- [X] T003 [P] [US1] In `.devcontainer/managed-settings.json` `autoMode.environment`, change the
  branches line to say pushing work branches (`feature/*`, `docs/*`, `fix/*`) and opening or
  updating pull requests is routine; leave `soft_deny` unchanged (FR-015, R6)
- [X] T004 [P] [US1] In `.devcontainer/agent-bootstrap.md`: define work branches as `feature/*`,
  `docs/*`, `fix/*` and use the term in first-time setup step 3 and "Continuing work" (the
  `AGENT_BRANCH` prepared-branch rule stays for `feature/NNN-<slug>` only); add the section "When asked
  for a change without a spec" (check `AGENTS.md`; uncommitted changes and fetch as for a new
  feature; `git switch -c docs/<slug>` or `fix/<slug>` from `origin/main`, choosing another slug if
  that branch already exists on `origin`; push when there is a
  commit; open the pull request ready for review) (FR-013, FR-014, R6)
- [X] T005 [US1] Run `bazel test //tools/agent:config_test` and confirm the T002 case now passes
- [X] T006 [P] [US1] In `AGENTS.md` "Development workflow (Spec Kit)": reword the opening to point to
  the exceptions, and add the subsection "Changes without a spec (when a human asks)" with what
  qualifies (by reference to the constitution), the steps (branch, change; for a fix that changes
  behaviour, a test written first and seen to fail (constitution VI); checks under "Build and test";
  ready pull request; human merge with a merge commit), and the description form from
  `contracts/no-spec-pull-request.md` including the English quote and where it was asked (FR-007,
  FR-008, FR-009, R2, R4)
- [X] T007 [US1] In `AGENTS.md` "Git and pull requests": list `docs/<slug>` and `fix/<slug>` with
  `feature/NNN-<slug>`, and make the spec-link rule point to the no-spec form for those branches (FR-010)
- [X] T008 [P] [US1] In `.github/pull_request_template.md`: keep the `Spec:` line and show, in the
  comment, the no-spec block from `contracts/no-spec-pull-request.md` to use instead; keep the note
  on dependency-update pull requests (FR-012, R4)

**Checkpoint**: US1 works end to end on paper: quickstart.md §2 rows 2 and 9 and §4 read correctly.

---

## Phase 3: User Story 2 - An agent does not take the shortcut on its own (Priority: P1)

**Goal**: the rules keep the call with a person: at most one proposal, only for a qualifying request;
rule and constitution changes declined; stop and move to a spec when a decision appears.

**Independent Test**: quickstart.md §2 rows 1, 3–8.

- [X] T009 [US2] In the `AGENTS.md` subsection from T006, add: when an agent may propose the route
  (request itself qualifies; once, before starting), what counts as an answer (a clear yes; a
  question back is answered and confirmation continues; "whatever you think" or no answer is a no),
  declining rule and constitution changes, stopping and moving to a spec when a decision appears,
  and that the merging person confirms the change qualifies (FR-004, FR-008a, FR-015a; spec Edge Cases)

**Checkpoint**: every row of quickstart.md §2 reads to its expected outcome.

---

## Phase 4: User Story 3 - Follow a line's history to a no-spec pull request (Priority: P2)

**Goal**: the decision trail says where it ends for a no-spec change.

**Independent Test**: quickstart.md §3.

- [X] T010 [US3] In `AGENTS.md` "Decisions and how to find them": step 2 (git only) names the branch
  forms in the merge subject; step 3 applies to `feature/` branches; the closing note says a line
  from a dependency update or a no-spec change ends at that pull request, which says why there is no
  spec, and for a minor fix names the spec it restores (FR-011, R5)

---

## Phase 5: Polish

- [X] T011 [P] Update `README.md`: "Coding agents in containers" (`AGENT_BRANCH` paragraph and the
  worktree-reuse steps: work branches `feature/*`, `docs/*`, `fix/*`), "How changes are made" and
  "Where decisions are recorded" (the exception, and that its trail ends at the pull request).
  Reword "If you ask for a fix while a `feature/*` branch is checked out" so "fix" cannot be read as
  a `fix/` branch (for example "If you ask to continue work") (FR-016, R8)
- [X] T012 Confirm nothing else needs a change: rulesets, `.github/workflows/`, `.specify/extensions/git/`,
  `.devcontainer/git-hooks/pre-push` untouched (FR-017); grep the repository for other `feature/`-only
  statements and fix any that describe all branches
- [X] T013 Run `bazel test //...` and `bazel build --config=lint //...`; walk quickstart.md §2–§4;
  confirm this `tasks.md` matches what was implemented

Quickstart.md §5 (recreated container on a `docs/*` branch, first no-spec pull request) runs after
merge on the host; it is reported on the pull request, not tracked here.

## Dependencies & Execution Order

- T001 first.
- T002 before T003 and T004; T005 after both.
- `AGENTS.md` tasks run in order on one file: T006 → T007 → T009 → T010.
- T003, T004, T006, T008 touch different files and can run together after T001/T002; T011 any time after T001.
- T012, T013 last.

### Parallel example

```text
After T002: T003 (managed-settings.json), T004 (agent-bootstrap.md), T006 (AGENTS.md), T008 (PR template)
```

## Implementation Strategy

All three stories ship in one pull request: the constitution must not disagree with `AGENTS.md` at
merge (Governance). Order: principle (T001) → US1 with its test → US2 → US3 → README and checks.
