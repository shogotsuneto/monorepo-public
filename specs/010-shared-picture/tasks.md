# Tasks: Share a Plain Picture and Confirm Implicit Decisions Around Spec Kit Steps

**Input**: Design documents from `specs/010-shared-picture/`

**Prerequisites**: plan.md, spec.md, research.md, contracts/rule-text.md, quickstart.md

**Tests**: The template check is written first and seen to fail (constitution VI). Rules in prose are
checked by reading (quickstart.md).

**Wording**: take it from `contracts/rule-text.md`. A change of meaning is a change from the plan.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: the user story in spec.md

## Phase 1: Setup

- [ ] T001 Confirm the draft pull request review approved the spec and plan, and that `bazel test //...` passes on the branch before any change

## Phase 2: Foundational

- [ ] T002 Add the subsection "Confirming with the person" to `AGENTS.md`, after the numbered steps of "Development workflow (Spec Kit)", with its opening paragraph and closing rules ("Silence is not a yes", one line when there is nothing to list, never ask for a secret)

**Checkpoint**: the subsection exists; each story adds its moment to it.

## Phase 3: User Story 1 - See and correct the picture before the spec (P1)

**Goal**: the agent shares the picture and waits before any branch or file exists (FR-001 to FR-003).

**Independent Test**: reading `AGENTS.md` and `.devcontainer/agent-bootstrap.md`, a new feature request leads to the picture first (quickstart.md, "By reading", cases 1 to 3).

- [ ] T003 [US1] Add "Before the spec" to the subsection in `AGENTS.md`, and point to it from step 1 of the workflow
- [ ] T004 [P] [US1] Put the picture before the branch steps in "When asked for a new feature" in `.devcontainer/agent-bootstrap.md`, keeping "without asking" for the branch only (research.md R7)

## Phase 4: User Story 2 - Confirm what the agent decided without asking (P1)

**Goal**: plain lists after specify, after plan and when marked ready; changes from the plan in the pull request (FR-004 to FR-006a).

**Independent Test**: reading `AGENTS.md`, each of the three moments says what to list and whether to wait; the pull request template has "Changed from the plan".

- [ ] T005 [US2] Add "After `/speckit-specify`", "After `/speckit-plan`" and "When marking the pull request ready" to the subsection in `AGENTS.md`, and point to them from steps 1, 4 and 6 of the workflow
- [ ] T006 [P] [US2] Add the section "Changed from the plan" with its comment after "What changed" in `.github/pull_request_template.md` (research.md R6)

## Phase 5: User Story 3 - Clarify always covers who works, and how (P2)

**Goal**: four viewpoints settled on top of the limit of five (FR-007, FR-008).

**Independent Test**: reading `AGENTS.md`, the precedence over the skill's limit is explicit.

- [ ] T007 [US3] Add "In `/speckit-clarify`" to the subsection in `AGENTS.md`, and point to it from step 2 of the workflow

## Phase 6: User Story 4 - People review drafts instead of writing inputs (P2)

**Goal**: the principle in the constitution and the section in every new spec (FR-009, FR-010, FR-012, FR-013).

**Independent Test**: `//tools/repo:spec_template_test` passes, and `resolve-template.sh spec-template` prints "Who Does What" first.

- [ ] T008 [US4] Write `tools/repo/spec_template_test.sh` (research.md R5) with its target in `tools/repo/BUILD.bazel` and the two templates exported in `BUILD.bazel`; to let it load, first add `.specify/templates/overrides/spec-template.md` as an unchanged copy of `.specify/templates/spec-template.md`, and see the test fail because the section is missing
- [ ] T009 [US4] Add "Who Does What" to `.specify/templates/overrides/spec-template.md` and see the test pass; then see it fail with an extra line in the bundled template and with the section twice, undoing both
- [ ] T010 [P] [US4] Add the principle and its reason to "Roles of People and Agents" in `.specify/memory/constitution.md`; version 2.2.0, amendment date, Sync Impact Report
- [ ] T011 [P] [US4] Extend the comment on `specify-cli` in `.mise.toml`: after the upgrade, bring `.specify/templates/overrides/spec-template.md` into line

## Phase 7: Polish & Cross-Cutting Concerns

- [ ] T012 Describe the picture and the confirmations briefly in "How changes are made" in `README.md`
- [ ] T013 Walk through quickstart.md, "The template is picked up" and "By reading", and fix what does not lead to the stated outcome
- [ ] T014 Run `bazel test //...` and `bazel build --config=lint //...`; check with `git diff --stat origin/main` that no file listed in `.specify/integrations/*.manifest.json` changed (FR-012)
- [ ] T015 Fill in the pull request description, including "Changed from the plan", give the summary in the conversation, mark the pull request ready without waiting, and report its CI result

## Dependencies & Execution Order

- T001 → T002 → T003, T005, T007 (same file, `AGENTS.md`, in this order).
- T004 and T006 can run at any time after T001.
- T008 → T009. T010 and T011 are independent of them.
- T012 to T015 come last, in order.

### Parallel example

T004, T006, T010 and T011 touch different files and can run together.

## Implementation Strategy

Stories 1 and 2 (P1) already give the main value. All stories ship in one pull request, because the
documents would otherwise describe half a procedure.
