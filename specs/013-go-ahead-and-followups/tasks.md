# Tasks: A go-ahead instead of an approval, and issues for work after the merge

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md),
[contracts/rule-text.md](contracts/rule-text.md), [quickstart.md](quickstart.md)

**Tests**: none added (research R4).

## Phase 1: Setup

- [X] T001 Open the draft pull request and ask for the go-ahead, in the new form (SC-005)

## Phase 2: User Stories 1 and 2 — the go-ahead and the records (P1)

**Independent Test**: quickstart steps 2 to 4.

- [X] T002 [US1] Amend the sentence in `.specify/memory/constitution.md` ("Development Workflow"),
  set the version to 2.3.0, "Last Amended" to 2026-12-18, and rewrite the Sync Impact Report (FR-012)
- [X] T003 [US1] [US2] Rewrite `AGENTS.md` workflow steps 1, 4 and 6 and the section "Confirming with
  the person" as "Talking with the person", per contracts/rule-text.md (FR-001 to FR-008)
- [X] T004 [P] [US1] Update `README.md` "How changes are made" (FR-013)
- [X] T005 [P] [US1] Update the section name in `.devcontainer/agent-bootstrap.md`, and any other
  reference to it found by search (FR-013)

## Phase 3: User Story 3 — work after the merge (P2)

**Independent Test**: quickstart step 5.

- [X] T006 [US3] Add the follow-up bullet to `AGENTS.md` (FR-009, FR-010)
- [X] T007 [P] [US3] Add the comment under "Not verified" in `.github/pull_request_template.md` (FR-011)

## Phase 4: Polish

- [X] T008 Run quickstart.md: `bazel test //...`, `bazel build --config=lint //...`, the searches
- [X] T009 Confirm this file matches what was done; write the pull request description; mark it ready

Work after the merge: none.

## Dependencies

T003 before T006 (same file). T004, T005 and T007 are independent.
