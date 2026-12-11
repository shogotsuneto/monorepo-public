---

description: "Tasks for Spec Links That Survive the Merge"
---

# Tasks: Spec Links That Survive the Merge

**Input**: Design documents from `specs/002-pr-spec-link/`

**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [quickstart.md](quickstart.md)

**Tests**: No automated test: the change is guidance text. Verified by quickstart.md.

## Phase 1: User Story 1 - Follow a merged pull request's spec link (Priority: P1) 🎯 MVP

**Goal**: Pull requests link their spec in a form that outlives the feature branch.

**Independent Test**: quickstart.md steps 1 and 3.

- [ ] T001 [P] [US1] In `.github/pull_request_template.md`, replace the `Spec:` line with the
  lasting form from research.md R1 (address spelled out, `NNN-slug` left to fill in), and say in
  the comment that the link resolves only after merge and the spec is read in the pull request's
  changes until then (FR-001, FR-002)
- [ ] T002 [P] [US1] In `AGENTS.md` "Git and pull requests", require the spec link on `main` in that
  form, and say why: feature branches are deleted after merge (FR-003)

## Phase 2: Polish

- [ ] T003 Run quickstart.md steps 1–2; open the pull request with its own description following the new template

SC-001 can only be checked after merge, when this file can no longer change: it is quickstart.md
step 3, run after merge and reported on the pull request rather than tracked here.

## Dependencies & Execution Order

- T001 and T002 touch different files and can run together.
- T003 after both.
