# Feature Specification: Decision Records Without ADRs

**Feature Branch**: `feature/001-decision-records`

**Created**: 2026-12-11

**Status**: Draft

**Input**: User description: "Record how design decisions are kept and found in this repository, replacing ADRs. Decisions agreed with the maintainer: (1) No ADRs in this repository; no "Supersedes" bookkeeping between specs either, because it cannot be kept up reliably. (2) A decision is recorded in the spec/plan of the change that makes it — in particular plan-phase research.md (Decision / Rationale / Alternatives considered). specs/ stays an immutable per-change record. (3) Primary way to find the decision behind something: trace from the implementation — git blame → commit → pull request → specs/NNN-<slug>/. The most recent change touching a line is by construction the current decision. To keep that path intact: every pull request links its spec; pull requests are merged with merge commits (no squash, no rebase merge) so the PR and the feature branch commits stay in history. (4) Where a choice would make a reader ask "why", leave a short comment at that point in the code/config pointing at the spec (e.g. specs/NNN-<slug>/research.md); a later change to that code then sees and updates the reference in its own diff. (5) Supplement: current state is described in README.md, AGENTS.md and each project's README, updated in the same pull request as the change. (6) Imported projects' existing ADRs/decision records stay as frozen history; new decisions for them go through specs. Optional: a CI check (Bazel test) that every specs/... path referenced in the tree exists. Repository settings to match: allow only merge commits for pull requests."

## Background

Architecture decision records (ADRs) are hard to keep up in a one-person repository: it is unclear
when a decision deserves one, and links between records ("superseded by") rot because nothing
forces anyone to update an old record when a new decision replaces it. In this repository every
change already goes through Spec Kit, whose specs and plans record what was decided and why. What
is missing is a dependable way to get from something in the repository to the decision behind it,
and to know that the decision found is the current one.

This feature settles that way of working, records it where people and agents read the rules, and
makes the repository's settings keep the trail intact.

## Clarifications

### Session 2026-12-11

- Q: Are bot-opened dependency update pull requests an accepted exception to "every change goes through Spec Kit"? → A: Yes. The pull request is the record; changes beyond the version bump go through a spec. The constitution is amended accordingly.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Find the decision behind a line (Priority: P1)

A maintainer or agent reading code or configuration wants to know why it is the way it is. They
start from the line, find the change that last touched it, follow it to the pull request, and from
there to the spec and plan of that change, where the decision, its rationale and the rejected
alternatives are written.

**Why this priority**: this is the replacement for ADRs. Without a reliable trail from the
implementation to the decision, decisions are effectively lost.

**Independent Test**: pick any line changed by a merged pull request; follow last-change → commit →
pull request → spec using only the repository's history and the hosting site, and arrive at a spec
directory that exists.

**Acceptance Scenarios**:

1. **Given** a line last changed by a pull request merged after this feature, **When** the reader
   looks up the change that last touched it, **Then** they reach a commit that belongs to that
   pull request, and the pull request names the spec of the change.
2. **Given** a pull request whose branch had several commits, **When** it is merged, **Then** those
   commits and a merge commit naming the pull request remain in the history of `main`.
3. **Given** someone tries to merge a pull request by squashing or rebasing, **When** they attempt
   it, **Then** the repository does not allow it.

---

### User Story 2 - Know the rules before making a decision (Priority: P2)

A maintainer or agent about to make a change reads the working rules and learns, in one place, that
there are no ADRs, where a decision is written (the change's spec and plan, especially the
research notes of the plan), that a pull request must link its spec, that pull requests are merged
with merge commits, when to leave a pointer comment in the code, and that the current-state
documents are updated in the same pull request.

**Why this priority**: the trail in Story 1 only exists if every change follows these rules; agents
in particular only follow what is written down.

**Independent Test**: read `AGENTS.md` alone and answer: "Do we write ADRs?", "Where do I write the
rationale for a choice?", "What must my pull request description contain?", "How is it merged?",
"When do I leave a comment pointing at a spec?", "What do I do with an imported project's existing
ADRs?".

**Acceptance Scenarios**:

1. **Given** the working rules, **When** an agent prepares a pull request, **Then** the rules tell it
   to link the spec directory in the description.
2. **Given** the working rules, **When** a change makes a choice a reader would question, **Then**
   the rules tell the author to leave a short comment at that place pointing at the spec.
3. **Given** a project imported with its own ADRs, **When** a new decision about it is made,
   **Then** the rules say the old records stay unchanged as history and the new decision goes
   through a spec.

---

### User Story 3 - Pointer comments do not rot silently (Priority: P3)

A pointer comment in code or configuration refers to a spec path. If the path is mistyped or does
not exist, the repository's checks fail, so a broken pointer cannot be merged.

**Why this priority**: pointer comments are the secondary route to a decision. A cheap automatic
check keeps them trustworthy, but the trail in Story 1 works without it.

**Independent Test**: add a reference to a spec path that does not exist and run the repository's
tests: they fail and name the file and the missing path. Remove it: they pass.

**Acceptance Scenarios**:

1. **Given** a file in the repository referring to `specs/<dir>/...` where that path does not exist,
   **When** the tests run, **Then** they fail and name the referring file and the missing path.
2. **Given** every referenced spec path exists, **When** the tests run, **Then** this check passes.

---

### Edge Cases

- **Changes without a spec.** Dependency updates opened by the update bot (Renovate) have no spec.
  They are an accepted exception to "every change goes through Spec Kit": the pull request itself —
  release notes and diff — is the record, and the trail from such a line ends there. When an update
  needs changes beyond the version bump (code adapting to a breaking release), those changes go
  through a spec as usual.
- **Bulk mechanical changes** (formatting, renames, moves) become the last change for many lines
  and hide the decision behind them. The repository keeps a list of such changes that the hosting
  site and `git blame` skip, so tracing goes past them.
- **Imported history.** Lines from an imported project trace to commits made before the import,
  which have no spec here; the trail ends at the project's existing records. Commit messages that
  refer to the original repository's pull requests by number would point at the wrong pull requests
  here. Handling that belongs to the import procedure (Phase 2) and is out of scope here.
- **Pointer comments inside `specs/`** (one spec citing another) are covered by the same existence check.
- **Example paths in documentation** (such as the placeholder `specs/NNN-<slug>/`) are not real
  references and must not fail the check.
- **Files generated by the Spec Kit CLI** (its skills and its templates, scripts and extensions)
  contain made-up example spec directories and are overwritten on every upgrade, so they cannot be
  fixed here. They are not checked. The constitution under `.specify/memory/` is checked.
  (Found during implementation.)

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The working rules (`AGENTS.md`) MUST state that the repository has no ADRs and keeps
  no "supersedes" links between specs.
- **FR-002**: The working rules MUST state that a decision is recorded in the spec and plan of the
  change that makes it, with the decision, rationale and rejected alternatives in the plan's research notes.
- **FR-003**: The working rules MUST state that finding a decision starts from the implementation
  (last change → commit → pull request → spec), and that the most recent change wins.
- **FR-004**: The working rules MUST require every pull request description to link its spec directory.
- **FR-005**: The repository MUST allow pull requests to be merged only with a merge commit;
  squash and rebase merges MUST be unavailable.
- **FR-006**: The working rules MUST say when to leave a pointer comment (where a reader would ask
  "why") and what it points at (the spec directory or a file in it).
- **FR-007**: The working rules MUST state that `README.md`, `AGENTS.md` and each project's README
  describe the current state and are updated in the same pull request as the change that alters it.
- **FR-008**: The working rules MUST state that an imported project's existing decision records stay
  unchanged as history and that new decisions about it go through specs.
- **FR-009**: The repository MUST provide a way for bulk mechanical changes to be skipped when tracing
  the last change of a line, and the working rules MUST say when to use it.
- **FR-010**: The repository's tests MUST fail when a file refers to a spec path that does not exist,
  naming the file and the path, and MUST ignore placeholder example paths.
- **FR-011**: The README MUST point to where decisions are recorded and how they are found.
- **FR-012**: The constitution and the working rules MUST state that dependency update pull requests
  opened by the update bot are an exception to "every change goes through Spec Kit", that the pull
  request is their record, and that any change beyond the version bump goes through a spec. The
  constitution is amended as a MINOR version (1.0.0 → 1.1.0).

### Key Entities

- **Spec directory** (`specs/NNN-<slug>/`): the immutable record of one change — spec, plan, research notes, tasks.
- **Pull request**: the link between commits on `main` and the spec directory.
- **Pointer comment**: a short note at a place in code or configuration naming the spec directory behind it.
- **Current-state documents**: `README.md`, `AGENTS.md`, project READMEs.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: For any line last changed by a pull request merged after this feature, a reader reaches
  the relevant spec in at most 4 steps (line → commit → pull request → spec), 100% of the time.
- **SC-002**: 0 squash or rebase merges are possible on `main`.
- **SC-003**: A reader can answer the six questions in User Story 2 from `AGENTS.md` alone.
- **SC-004**: A reference to a nonexistent spec path cannot be merged: the required checks fail on it.

## Assumptions

- The maintainer is the only person merging pull requests; enforcement through repository settings is enough.
- The hosting site (GitHub) links a commit to the pull request that introduced it when the pull
  request is merged with a merge commit, and honours a list of commits to skip in blame views.
- The current ruleset on `main` (pull request required, CI required) stays; this feature adds a
  merge-method restriction to it.
- No project has been imported yet, so there are no existing ADRs in the repository to move or annotate.
