---

description: "Tasks for Decision Records Without ADRs"
---

# Tasks: Decision Records Without ADRs

**Input**: Design documents from `specs/001-decision-records/`

**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/find-broken-spec-refs.md](contracts/find-broken-spec-refs.md), [quickstart.md](quickstart.md)

**Tests**: Included for User Story 3, test first (constitution VI). The rule text (User Stories 1–2) is checked with the questions in quickstart.md §2.

**Organization**: Grouped by user story.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies)
- **[Story]**: Which user story this task belongs to

---

## Phase 1: Setup

None. All tooling (`rules_shell`, `//tools/repo`) already exists.

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: The constitution states the principle that `AGENTS.md` then puts into practice. The two must not disagree (Governance).

- [X] T001 Amend `.specify/memory/constitution.md` to 1.1.0 as in research.md R6:
  - Under "Development Workflow", add that decisions are recorded in the spec and plan of the change, that there are no ADRs, and that finding a decision starts from the implementation.
  - Add the exception for bot-opened dependency updates (the pull request is their record; anything beyond the version bump goes through a spec).
  - Update the version line (Last Amended 2026-12-11).

**Checkpoint**: Principle in place. The user stories can proceed.

---

## Phase 3: User Story 1 - Find the decision behind a line (Priority: P1) 🎯 MVP

**Goal**: Every line merged from now on traces to its pull request and spec. Mechanical commits can be skipped.

**Independent Test**: quickstart.md §3 shows merge-only settings. After merge, quickstart.md §4 finds `Merge pull request #N from shogotsuneto/feature/001-decision-records` from a line of `AGENTS.md`.

- [X] T002 [P] [US1] Create `.git-blame-ignore-revs` with a comment header only. The header says:
  - what belongs in the file: commits that only reformat, rename or move many lines;
  - that each entry is a full commit ID with a comment above it;
  - how to enable it locally: `git config blame.ignoreRevsFile .git-blame-ignore-revs`.
  (research.md R3)
- [X] T003 [P] [US1] Create `.github/pull_request_template.md` with `Spec:` (link to `specs/NNN-<slug>/`), `What changed`, `Verified` and `Not verified` sections, and a note that dependency updates from the update bot have no spec (research.md R5)
- [X] T004 [US1] After the spec and plan are approved, set the repository merge settings with the maintainer's `gh`: merge commit on, squash off, rebase off. Keep the default merge title. Commands are in quickstart.md §3 (research.md R1).
- [X] T005 [US1] Add `allowed_merge_methods: ["merge"]` to the `pull_request` rule of ruleset `main`, keeping the rule's other parameters. Verify with quickstart.md §3 (research.md R1).

**Checkpoint**: The trail is enforced by settings. The rules are documented in US2.

---

## Phase 4: User Story 2 - Know the rules before making a decision (Priority: P2)

**Goal**: `AGENTS.md` alone answers the six questions of spec User Story 2. README points to it.

**Independent Test**: answer quickstart.md §2 from `AGENTS.md` only.

- [X] T006 [US2] Update `AGENTS.md`:
  - Add a section "Decisions and how to find them":
    - no ADRs and no "supersedes" links (FR-001);
    - a decision goes in the change's spec and plan, with rationale and rejected alternatives in `research.md` (FR-002);
    - tracing from the implementation, with both the online and offline routes of research.md R2; the most recent change wins (FR-003);
    - when to leave a pointer comment and what it names (FR-006);
    - current-state documents are updated in the same pull request (FR-007);
    - imported projects' existing decision records stay frozen (FR-008);
    - when to add a commit to `.git-blame-ignore-revs` (FR-009).
  - In "Development workflow", replace "Documentation fixes and dependency updates go through it too" with:
    - documentation fixes go through Spec Kit;
    - bot-opened dependency updates are the exception (FR-012).
  - In "Git and pull requests":
    - the description follows `.github/pull_request_template.md` and links the spec (FR-004);
    - a human merges with a merge commit, and squash/rebase are not used (FR-005).
- [X] T007 [P] [US2] Update `README.md`:
  - add a short "Where decisions are recorded" section pointing at `specs/` and the tracing rule in `AGENTS.md` (FR-011);
  - mention `.git-blame-ignore-revs` and the pull request template in Layout.

**Checkpoint**: Rules complete and consistent with constitution 1.1.0.

---

## Phase 5: User Story 3 - Pointer comments do not rot silently (Priority: P3)

**Goal**: A reference to a nonexistent spec path fails `bazel test //...`.

**Independent Test**: quickstart.md §1, adding a broken reference and seeing `repo_spec_refs_test` fail, then pass once it is removed.

### Tests for User Story 3 (write first, see them fail)

- [X] T008 [US3] Write `tools/repo/find_broken_spec_refs_test.sh`. It builds fixture trees in `$TEST_TMPDIR` and runs `find_broken_spec_refs.sh` on each, asserting the contract in contracts/find-broken-spec-refs.md:
  - a missing file reference → exit 1, with `<file>: <reference>` on stdout;
  - an existing file reference and an existing directory reference (with and without a trailing `/`) → exit 0;
  - a reference followed by sentence punctuation (`.`, `)`, a backtick) → resolved correctly;
  - the placeholders `specs/NNN-<slug>/` and `specs/[###-feature-name]/` → not treated as references;
  - a missing ROOT → exit 2.
  Add the `find_broken_spec_refs_test` `sh_test` (size small, data: the checker) to `tools/repo/BUILD.bazel`, and confirm it fails before T009.

### Implementation for User Story 3

- [X] T009 [US3] Implement `tools/repo/find_broken_spec_refs.sh` per contracts/find-broken-spec-refs.md (pattern and matching rules: data-model.md "Rules"; research.md R4). `find_broken_spec_refs_test` now passes.
- [X] T010 [US3] Implement `tools/repo/repo_spec_refs_test.sh` (research.md R4). It:
  - resolves the runfile `MODULE.bazel` to its real path and takes that directory as the workspace root;
  - runs `git -C <root> ls-files` piped into `find_broken_spec_refs.sh <root>`;
  - leaves out the files the Spec Kit CLI manages (added during implementation; see the spec's Edge Cases and research.md R4).
- [X] T011 [US3] Add the `repo_spec_refs_test` `sh_test` to `tools/repo/BUILD.bazel`:
  - size small;
  - tags `local` and `external`, with a comment citing `specs/001-decision-records/research.md` (R4) for why;
  - data: the checker and `//:MODULE.bazel`.
  Export `MODULE.bazel` to `//tools/repo` from `BUILD.bazel` if it is not exported already. Then run quickstart.md §1, including the broken-reference check.

**Checkpoint**: All three stories are verifiable independently.

---

## Phase 6: Polish & Cross-Cutting Concerns

- [X] T012 Run `bazel test //...` and `bazel build --config=lint //...`. Both pass, and `MODULE.bazel.lock` is unchanged.
- [X] T013 Answer quickstart.md §2 from `AGENTS.md` alone. Fix gaps in `AGENTS.md`.
- [X] T014 Confirm the pull request's `bazel test and lint` check ran `//tools/repo:repo_spec_refs_test` (SC-004). Confirm every task here matches what was implemented. Mark the pull request ready for review, with the description following `.github/pull_request_template.md`.

---

## Dependencies & Execution Order

- T001 (constitution) → T006 (AGENTS.md wording must agree with it).
- US1: T002 and T003 have no dependencies. T004 and T005 wait for approval of the spec and plan, since they change live settings.
- US2: T006 refers to the files from T002 and T003. T007 is independent.
- US3: T008 → T009 → T010 → T011. Independent of US1 and US2.
- Polish runs after all stories.

## Parallel Opportunities

- T002, T003 and T007: different files, no dependencies.
- US3 (T008–T011) can run alongside US1 and US2.

## Implementation Strategy

1. MVP: T001 + US1 (the trail, enforced).
2. US2: the rules written down.
3. US3: the automatic check.
4. Polish, then mark ready for review.
