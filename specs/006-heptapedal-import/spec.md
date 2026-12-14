# Feature Specification: Import heptapedal into `projects/heptapedal/`

**Feature Branch**: `feature/006-heptapedal-import`

**Created**: 2026-12-14

**Status**: Draft

**Input**: User description (translated from Japanese): "Start the heptapedal import spec."
Expanded scope, as given to Spec Kit: import heptapedal (a Rust / Leptos web application, roadmap
Phase 3) into `projects/heptapedal/` with the import procedure of `specs/005-import-procedure`
(`tools/import/import.sh`, files only, run on the host after this spec is approved). The scope is
the import pull request only: the copied files of one source commit, their `ORIGIN` record, the
`.bazelignore` mark and the README "not yet integrated" entry. Integration (Bazel build, root
dependency versions, images, release) is the project's next spec and out of scope. The spec records
the decisions the import needs: the source repository, the commit to import, its visibility and
whether its history stays reachable, how review markers and scan findings are handled, the licence,
and the work in the source that must finish before the freeze. Facts about the source repository
that the agent cannot read from the container are left open for `/speckit-clarify`, not guessed.

## Background

- **The procedure exists** (`specs/005-import-procedure`, merged in pull request #7). It copies the
  tracked files of one source commit into `projects/<name>/` as one commit, scans them with the
  pinned secret scanner before writing anything, lists every file with review markers, and asks the
  person to confirm. It writes `ORIGIN`, the `.bazelignore` line and the README entry in the same
  commit. Findings are fixed in the source and a new source commit is imported; the procedure has no
  option to drop files.
- **Order** (005 FR-021a, README "Importing a project"): this spec and its plan are pushed on
  `feature/006-heptapedal-import` without the files, in a draft pull request. A person approves
  them; that approval is the decision to publish heptapedal's files. Only then is the import run on
  the host, and the import commit is added to this branch and pushed from the host.
- **The agent container cannot read the source.** Its token is limited to this repository and its
  rules forbid reaching other repositories. Everything this spec says about the source's contents
  is therefore either stated by the maintainer or found by the procedure's own scan and review on
  the host.
- **This is the procedure's first real use.** Anything the procedure gets wrong in practice is
  fixed through a change to the procedure (a spec of its own, or a minor fix of 005), not worked
  around in this import.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Decide what is imported, before anything is published (Priority: P1)

The maintainer reads this spec and its plan in a draft pull request that contains no heptapedal
files. The spec names the source, the commit (or how it will be chosen), the visibility and history
setting, the licence and the work that must finish in the source first. The maintainer approves, or
asks for changes.

**Why this priority**: A push publishes the files for good. Every decision that affects what becomes
public must be made and approved before the import runs.

**Independent Test**: Open the draft pull request: it contains only `specs/006-heptapedal-import/`
(and no file under `projects/`), and every decision listed in FR-001 to FR-006 is either answered
in the spec or marked open.

**Acceptance Scenarios**:

1. **Given** the draft pull request, **When** a reviewer lists its changed files, **Then** none is
   under `projects/heptapedal/`.
2. **Given** the spec, **When** a reviewer looks for the source, commit, visibility, history
   setting, licence and pre-freeze work, **Then** each has a recorded decision, and none was filled
   in by an agent without the maintainer's answer.

---

### User Story 2 - Run the import on the host (Priority: P1)

After approval, the maintainer (or an agent that confirms each action on the host) checks out
`feature/006-heptapedal-import`, runs the import procedure with the values this spec records,
reviews the scan result and the file list, confirms, and pushes the branch.

**Why this priority**: This is the change itself: heptapedal's files arrive here, with a record of
where they came from.

**Independent Test**: After the push, the branch has exactly one more commit than the approved spec
commits, touching only `projects/heptapedal/`, `.bazelignore` and the README's not-yet-integrated
list; `ORIGIN` names the source and commit this spec records; `bazel test //...` passes.

**Acceptance Scenarios**:

1. **Given** the approved spec and a clean scan, **When** the procedure runs with the recorded
   source and commit, **Then** it writes `projects/heptapedal/` with the files of that commit
   byte for byte, its `ORIGIN`, the `.bazelignore` line and the README entry, as one commit.
2. **Given** the scan reports a finding or the review shows material that may not be published,
   **When** the maintainer sees it, **Then** nothing is written here; the material is removed in the
   source, a new source commit is made, this spec's recorded commit is updated (FR-002), and the
   import is run again on that commit.
3. **Given** the import commit is pushed, **When** CI runs, **Then** the required check passes
   (secret scan over the new files, `ORIGIN` check, repository tests).

---

### User Story 3 - Leave heptapedal ready for integration (Priority: P2)

After merge, heptapedal sits in `projects/heptapedal/` marked as not yet integrated, and its
integration is the next spec. Readers can tell from the README and `ORIGIN` what it is, where its
history is, and that it is not built yet.

**Why this priority**: The import is only useful if the next step can start from it without
reopening the decisions made here.

**Independent Test**: On `main` after merge, the README lists heptapedal as not yet integrated,
`.bazelignore` has `projects/heptapedal`, `ORIGIN` passes `//tools/repo:projects_test`, and the
roadmap row for Phase 3 shows the import as done and integration as next.

**Acceptance Scenarios**:

1. **Given** the merged import, **When** a reader opens the README, **Then** heptapedal is in the
   not-yet-integrated list and the roadmap says integration is the next step.
2. **Given** the merged import, **When** a reader follows `ORIGIN`, **Then** it leads to the source
   commit's history, or says that history is not readable here (per FR-003).

---

### Edge Cases

These come from the procedure (005 "Edge Cases"); this spec records only what heptapedal decides.

- **Scan finding or review concern**: fixed in the source and re-imported (FR-004). The finding's
  details are not written into this spec, the pull request or any commit here.
- **Source has no `LICENSE` or no `README`**: handled as FR-005 decides.
- **Source contains its own `specs/`, `AGENTS.md`, `CLAUDE.md`, `.github/` or lockfiles**: copied as
  they are, listed by the procedure for review. What happens to them is decided by the integration
  spec, not here.
- **Source contains submodules or Git LFS pointers**: the procedure stops. The maintainer removes or
  replaces them in the source before importing; if that is not possible, this spec is amended before
  the import runs.
- **Symlink pointing outside `projects/heptapedal/`**: the procedure stops; fixed in the source.
- **Source changes after the recorded commit, before the import runs**: the recorded commit is still
  what is imported. Changes after it require updating FR-002 in this spec (with the maintainer's
  approval) before the import.
- **Source changes after the import**: none are expected; the source is frozen (FR-006). A later
  change there is not brought here by this spec.
- **Name**: `heptapedal`, which is a valid project name and has no release tags here yet.

## Requirements *(mandatory)*

### Functional Requirements

**Decisions recorded before approval**

- **FR-001 Source**: The spec MUST record the source repository and whether it is public or
  private. For a public source, its location is written here; for a private source, only the fact
  that it is private (005 FR-008a). [NEEDS CLARIFICATION: Which repository is heptapedal's source,
  and is it public or private? (The agent cannot read it from the container.)]
- **FR-002 Commit**: The spec MUST record the source commit to import, as a full commit ID, before
  the import runs. Until then it records how the commit will be chosen. [NEEDS CLARIFICATION: Which
  commit: a specific commit or tag the maintainer names now, or the tip of the source's default
  branch once the pre-freeze work (FR-006) is finished, recorded here by a follow-up commit before
  the import?]
- **FR-003 History**: The spec MUST record the history setting passed to the procedure. Default:
  the source stays reachable and is archived after the import (README "Importing a project"), so
  `ORIGIN` points to it. If the source is private or will not be kept, `ORIGIN` says the history is
  not readable here.
- **FR-004 Findings**: A secret-scan finding or a review concern MUST be resolved in the source and
  a new commit imported. The spec's recorded commit (FR-002) is updated to that commit, with the
  maintainer's approval, before the re-run. Details of a finding MUST NOT be written into this
  repository.
- **FR-005 Licence and README**: The imported directory MUST end up with its own `README` and
  licence (constitution III). [NEEDS CLARIFICATION: What licence does heptapedal carry? If the source
  has no `LICENSE`, is one added in the source before import (and which), or does the root MIT
  licence apply until integration?]
- **FR-006 Freeze**: Work planned in the source MUST be finished or dropped before the recorded
  commit is fixed. From the import commit on, heptapedal is developed here only, and the source is
  archived after the import merges (unless FR-003 says it will not be kept). The spec MUST list any
  pre-freeze work the maintainer names; if none, it says so.

**The import itself**

- **FR-007**: The import MUST be made with the procedure of `specs/005-import-procedure`, on the
  host, on `feature/006-heptapedal-import`, after this spec and its plan are approved, with project
  name `heptapedal` and the source, commit, visibility and history setting recorded above.
- **FR-008**: The import pull request MUST contain only this spec directory and the one import
  commit the procedure makes, plus the README roadmap update (FR-010). No adaptation of heptapedal's
  files (build, dependencies, layout, its own agent files or CI) is made in this pull request.
- **FR-009**: After the import commit, `bazel test //...` and `bazel build --config=lint //...` MUST
  pass unchanged, with heptapedal marked as not yet integrated.

**Documents**

- **FR-010**: The README roadmap MUST show Phase 3's import as done and its integration as the next
  step, in the same pull request. The not-yet-integrated list is written by the procedure.
- **FR-011**: After merge, the source MUST be archived (not deleted) when FR-003 says it stays
  reachable. This is done by the maintainer outside this repository; the pull request description
  says it is pending until done.

### Key Entities

- **Source repository**: where heptapedal lives today; its location, visibility and whether it will
  be kept (FR-001, FR-003).
- **Recorded commit**: the one source commit whose tracked files are copied (FR-002).
- **Import commit**: the single commit on this branch that adds `projects/heptapedal/`, its
  `ORIGIN`, the `.bazelignore` line and the README entry.
- **`ORIGIN` record**: names the source (or says it is private), the full commit ID, the import date
  and where the earlier history is.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: The draft pull request is approved with zero heptapedal files in it, and zero open
  questions left in this spec.
- **SC-002**: The import pull request adds exactly one import commit; every file under
  `projects/heptapedal/` other than `ORIGIN` is identical to the recorded source commit's file at
  the same path.
- **SC-003**: The secret scan reports zero findings, both in the procedure on the host and in CI on
  the pushed branch.
- **SC-004**: All repository checks (tests and lint) pass on the import pull request without any
  change to the repository's checks or to heptapedal's files.
- **SC-005**: A reader starting from any line in `projects/heptapedal/` reaches the source commit's
  history (or the statement that it is not readable here) in at most the steps `AGENTS.md`
  ("Decisions and how to find them") describes.

## Assumptions

- The import procedure of `specs/005-import-procedure` works as specified; if its first real run
  shows a defect, the procedure is fixed by its own change and this import waits for it.
- The maintainer runs the import on the host with gitleaks installed through `mise install`, and
  pushes the branch from there.
- heptapedal is a single project that belongs in one directory, `projects/heptapedal/`; splitting it
  is not considered.
- Integration (Bazel build, moving onto root dependency versions, container images, release under
  `heptapedal/vX.Y.Z`) is the next spec, `feature/NNN-heptapedal-integration`. Nothing in this spec
  decides how it is done.
- The source's old tags and releases stay in the source; releases here start fresh under the
  `heptapedal/` prefix.
