# Feature Specification: Spec Links That Survive the Merge

**Feature Branch**: `feature/002-pr-spec-link`

**Created**: 2026-12-11

**Status**: Draft

**Input**: User description: "Make the spec link in pull request descriptions survive the merge. Found while verifying specs/001-decision-records (quickstart §4): PR #1's "Spec:" link pointed at the feature branch (tree/feature/001-decision-records/...), which returned 404 once the branch was deleted after merging; the same path on main returns 200. The trail itself still worked (the merge commit subject names the branch, hence the spec directory), but the PR description is the most direct entry point. Change: the pull request template and AGENTS.md tell authors to link the spec directory on main (https://github.com/<owner>/<repo>/tree/main/specs/NNN-<slug>), not on the feature branch. That link is 404 until the pull request is merged, which is acceptable because reviewers read the spec in the pull request's diff. PR #1's description has already been corrected by hand."

## Background

`specs/001-decision-records` made the pull request description the main entry point from a merged
change to its spec. Checking that trail after merging PR #1 showed the description's link pointed
at the feature branch, and the branch was deleted on merge, so the link answered 404. The spec was
still reachable (the merge commit names the branch, and the branch name is the spec directory), but
the most direct route was broken. PR #1's description has been corrected by hand; this change keeps
it from recurring.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Follow a merged pull request's spec link (Priority: P1)

Someone who reached a merged pull request — from a commit, from blame, from the merge commit — opens
the link in its description and lands on the spec directory, whether or not the feature branch still exists.

**Why this priority**: it is the whole point of the link; a dead link sends the reader to the slower route.

**Independent Test**: for a pull request merged after this change whose branch has been deleted,
open its `Spec:` link; it shows the spec directory.

**Acceptance Scenarios**:

1. **Given** a pull request written by the rules after this change, **When** it is merged and its
   branch deleted, **Then** the link in its description shows the spec directory.
2. **Given** an author opening a pull request, **When** they follow the template and the working
   rules, **Then** they are told which form of link to use, with an example.

---

### Edge Cases

- **Before merge** the link to the main branch answers 404. Accepted: during review the spec is read
  in the pull request's own changes, and the template says so, so a reviewer is not surprised.
- **A pull request closed without merging** keeps a link that never resolves. Accepted: its spec
  never reached the main branch, so there is no decision to find.
- **PR #1**, written before this change, has already been corrected by hand.
- **Dependency updates from the update bot** have no spec and no link; unchanged.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The pull request template MUST show the spec link in its lasting form: the spec
  directory on the main branch, with the address pattern spelled out so it can be filled in.
- **FR-002**: The template MUST say that the link resolves only after merge and that, until then,
  the spec is read in the pull request's changes.
- **FR-003**: The working rules (`AGENTS.md`) MUST require the lasting form and say why (feature
  branches are deleted after merge).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: For every pull request merged after this change, the `Spec:` link resolves after its
  branch is deleted (checked on this change's own pull request).
- **SC-002**: An author can write the correct link from the template and `AGENTS.md` alone, without
  looking at a previous pull request.

## Assumptions

- Feature branches are deleted after merge (the maintainer's habit; the repository may also delete them automatically).
- The default branch stays `main`.
- Specs are never removed from the main branch after merge (constitution: specs are a record).
