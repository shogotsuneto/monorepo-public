# Feature Specification: Import Procedure (Copy a Project's Files into `projects/<name>/`)

**Feature Branch**: `feature/005-import-procedure`

**Created**: 2026-12-13

**Status**: Draft

**Input**: User description: GitHub issue #4, "Phase 2: import procedure (copy a project's files
into projects/<name>/)". Summary: create a repeatable procedure, with scripts and tests, that brings
an existing repository into `projects/<name>/`. Phase 3 (heptapedal) is its first use. A project
comes in as **files only**, following the maintainer's direction of 2026-12-12: the source
repository's tracked files at one commit are copied as an ordinary commit here, and the history
stays in the source repository. Rejected alternatives: rewriting every commit's paths and merging,
and a subtree merge. Both are for `research.md`. This change redefines constitution III ("brings its
history with it") and IV (the pre-import scan covers the whole history), which is a MAJOR version,
and updates the README and `AGENTS.md` to match. The spec must settle:

- how the origin is recorded;
- what is expected of the source repository afterwards;
- what is copied;
- the scan before import and what happens on a finding;
- later changes in the source;
- tags;
- existing decision records.

Moving a project onto the root dependency roots and building it with Bazel is that project's own
spec. This procedure only says what state is acceptable when the import merges, and that import and
integration are separate pull requests. The scripts and tests are written in the agent container,
using throwaway repositories. An actual import runs on the host, by a person.

## Background

What exists today (surveyed for this spec):

- **Constitution 1.2.0**:
  - III says "A project brings its history with it when imported".
  - IV says "Before a project's history is imported, the whole history is scanned for secrets
    (gitleaks) and reviewed…".
  - II says bringing a project in "means moving it onto the root versions", resolved "in that
    project's import spec".
- **README**:
  - Layout: `projects/<name>/` is "imported with its history".
  - Principle 4: "Imported histories are scanned first".
  - Roadmap Phase 2: "history rewrite into `projects/<name>/`, pre-import scan, tag prefixes".
- **AGENTS.md**:
  - "Importing a project (bringing its history in) has its own procedure and is always its own spec."
  - "A line from an imported project's history ends at that project's own records."
  - Imported projects' existing decision records stay as history.
- **`projects/`**: holds only `.gitkeep`. There is no root `Cargo.toml`.
- **What `bazel test //...` would meet in a copied project**:
  - every `BUILD`/`BUILD.bazel` file under `projects/<name>/` becomes a package of this
    repository's build;
  - `//tools/repo:repo_spec_refs_test` reads every tracked file, so it fails on any `specs/NNN-<slug>`
    reference that does not exist here. A source project that also uses Spec Kit has such
    references, and they point into its own `specs/`;
  - the lint configuration (clippy, rustfmt) applies to Rust targets that Bazel sees.
- **CI's secret scan**: runs gitleaks over the whole history of every branch, so the copied files are
  scanned after they are pushed. The pre-push hook in the agent container scans outgoing commits.
  An import is pushed from the host, so the container's hook does not cover it.

## Clarifications

### Session 2026-12-13

- Q: What happens to changes made in the source after the import? Is the source frozen, or is a
  second copy of newer changes part of this procedure? → A: The source is frozen at import:
  development continues here, and the source is archived. If a re-import is ever needed, its
  procedure is decided then, in a spec of its own. This procedure does not provide one.
- Q: Is an import allowed from a source that readers here cannot reach (private, or to be deleted)?
  → A: Yes. The origin record says so, and the person confirms it before the import.
- Q: May a project stay "not yet integrated" indefinitely? → A: No. It is a temporary state with no
  deadline: integration is required as that project's next work, and the projects still not
  integrated are listed where readers see them.
- Q: When the source is private, is its location (URL or name) written into the public record? → A:
  No. The location is written only for a public source. For a private source, the record and the
  import commit say "not recorded: private source" in its place and still give the full commit ID.
- Q: In an actual import, must the project's import spec be approved before the branch with the files
  is pushed? → A: Yes. The import spec and plan are pushed first and approved by a person. Only then
  is the import run on the host and the import commit added to the same branch and pushed.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Import a project as files (Priority: P1)

The maintainer decides to bring an existing repository into this monorepo, for example heptapedal
in Phase 3. On the host, they run the import procedure with three inputs: the source repository,
the commit to copy, and the project name. The procedure takes these steps:

1. Checks that it runs on the import spec's branch, `feature/NNN-<name>-import`, whose spec has
   been approved (FR-021a).
2. Takes the tracked files at that commit.
3. Scans them for secrets.
4. Shows what will be copied and what needs a person's review.
5. Writes them under `projects/<name>/` together with a record of where they came from.
6. Commits the result as one ordinary commit on that branch.

The maintainer pushes the branch. Review and merge then continue as for any other change.

**Why this priority**: this is the procedure Phase 2 exists for, and Phase 3 is blocked until it works.

**Independent Test**: In a test, create a throwaway source repository with these contents:

- a few commits;
- an ignored file and an untracked file;
- a file with an executable bit;
- a nested directory.

Run the procedure into a throwaway target repository and check these results:

- `projects/<name>/` holds exactly the tracked files of the chosen commit, with the same content and
  file modes;
- the origin record is present and names the source and the commit;
- the import is one new commit, and the target history contains no commit of the source.

**Acceptance Scenarios**:

1. **Given** a source repository and a commit in it, **When** the procedure runs with a new project
   name, **Then**:
   - `projects/<name>/` contains every file tracked at that commit, byte for byte, with executable
     bits kept;
   - nothing else from the source is copied: no ignored, untracked or uncommitted files, and no
     other commit's version.
2. **Given** a successful import, **When** the target's history is inspected, **Then** its
   current branch gained exactly one commit, whose parent is the target's previous `HEAD`. No source commit, tag or other
   ref was brought over.
3. **Given** a source in which the chosen commit is not the latest, **When** the procedure runs,
   **Then** the files are those of the chosen commit, not of the source's current branch tip or
   working tree.
4. **Given** a successful import, **When** the import commit's message is read, **Then** it names
   the source repository and the full ID of the copied commit. For a private source, the location
   is replaced by "not recorded: private source".

---

### User Story 2 - Nothing that cannot be published reaches the repository (Priority: P1)

Before anything is committed, the procedure scans the files to be copied with the repository's
secret scanner. It also lists what a person has to review for personal data and other material that
may not be published. If the scan finds something, the import stops before writing anything into
the target, and says what was found and where.

**Why this priority**: the repository is public (constitution IV). Once a file is pushed it cannot
be withdrawn, and the scan is the last point at which the content can still be stopped.

**Independent Test**: create a throwaway source whose chosen commit contains a file with a fake
credential the scanner recognises, and run the procedure. It must stop with a non-zero result, name
the file, and leave the target repository unchanged: no files, no commit, no branch.

**Acceptance Scenarios**:

1. **Given** a chosen commit with a file the secret scanner flags, **When** the procedure runs,
   **Then** it stops, reports the finding with its file path, and creates no files, commit or branch
   in the target.
2. **Given** a source whose history (not the chosen commit) once contained a secret, **When** the
   procedure runs on a commit where that file is clean or gone, **Then** the import proceeds. Only
   the copied files are scanned, because only they are published here.
3. **Given** a clean scan, **When** the procedure prepares the import, **Then**, before the person
   confirms, it shows the full list of files to be copied with their sizes. Files that need
   particular review are marked: binary files, unusually large files, and files whose names suggest
   credentials or personal data.
4. **Given** the person declines at the review prompt, **When** the procedure ends, **Then** the
   target repository is unchanged.

---

### User Story 3 - Follow an imported line back to its history (Priority: P2)

A reader runs `git blame` on a line in `projects/<name>/` and lands on the import commit. From that
commit, and from a record inside the project directory, they learn which repository and commit the
files came from. They then continue reading the history there.

**Why this priority**: with files-only imports, this is how the trail from code to decision goes on
past the import (AGENTS.md "Decisions and how to find them"). Without the record, the trail ends at
the import commit with nothing to follow.

**Independent Test**: in a test, after an import into a throwaway target, check two things:

- the origin record file exists under `projects/<name>/` and states the source location (or, for a
  private source, that it is not recorded), the full commit ID and the import date;
- a repository check fails when an imported project's origin record is missing or lacks one of
  these fields.

**Acceptance Scenarios**:

1. **Given** an imported project, **When** a reader opens its directory, **Then** a record names the
   source repository (unless it is private), the exact commit copied, and the date of the import. It
   also says where the project's earlier history is: in the source repository, or not readable here.
2. **Given** a line last changed by the import commit, **When** a reader follows "Decisions and how
   to find them", **Then** the rules tell them that the trail continues in the source repository at
   the recorded commit.
3. **Given** a project directory created by an import, **When** `bazel test //...` runs, **Then** a
   check confirms that the origin record is present and complete. It fails, naming the project, if
   the record is missing or a field is empty.

---

### User Story 4 - A freshly imported project does not break the repository's checks (Priority: P2)

Right after the import, the project still has its own dependency root, pins its own versions and
is not built by Bazel. The import pull request still has to pass `bazel test //...`, the lint build
and CI. Making the project build under this repository's rules is left to a later, separate pull
request: the project's integration spec.

**Why this priority**: import and integration as separate pull requests keep the copied files apart
from the changes that adapt them. Review can then see exactly what was changed after the import.
This only works if an unintegrated project does not make the repository's checks fail.

**Independent Test**: in a throwaway target that has this repository's checks, import a source that
contains the following:

- its own `BUILD` file that would not build here;
- a reference to a spec path of its own source (`specs/` followed by a number and a slug) that
  does not exist here;
- its own lockfile and dependency root.

The repository's test and lint commands must pass, while the origin-record check and the secret
scan still cover the project.

**Acceptance Scenarios**:

1. **Given** a freshly imported project with its own build files, dependency root and lockfiles,
   **When** `bazel test //...` and the lint build run, **Then** they pass. The project's own build
   files are not loaded until its integration.
2. **Given** a freshly imported project whose files reference `specs/NNN-<slug>` paths of its source
   repository, **When** the repository's spec-reference check runs, **Then** it does not fail on
   those references while the project is marked as not yet integrated.
3. **Given** a project marked as not yet integrated, **When** the secret scan and the origin-record
   check run, **Then** they still cover it.
4. **Given** an integration pull request, **When** it removes the "not yet integrated" mark,
   **Then** the project's build files and references come under every repository check. The
   integration spec makes them pass there.

---

### Edge Cases

- **Target directory already exists** (`projects/<name>/` present, even empty): the procedure refuses
  and changes nothing. Re-importing over an existing project is not part of this procedure (see FR-019).
- **Invalid project name** (uppercase, spaces, `/`, `..`, leading dot, or a name already used by a
  release tag prefix): refused. The name follows the slug form used for spec slugs.
- **Chosen commit does not exist, or names a branch instead of a commit**: a missing commit is
  refused. A branch or tag name is resolved to its full commit ID, and that ID is what is recorded.
- **Source with submodules**: a submodule's content is not part of the source's tracked files, so
  the procedure cannot copy it as an ordinary file. It stops and lists the submodules, and the
  person decides at the project's import spec how to bring them in.
- **Source with Git LFS pointers**: the tracked files are pointer files, not the content. The
  procedure stops and lists them rather than copying pointers silently.
- **Symlinks in the source**: copied as symlinks. A symlink whose target lies outside
  `projects/<name>/` after the copy (an absolute path, or `..` leading out) is reported and stops the
  import, because it would point into the rest of this repository or the host.
- **Source's own `.github/`, CI files, `.gitignore`, `.gitattributes`, editor settings**: copied as
  they are. Under `projects/<name>/` GitHub does not run them, and nested ignore and attribute files
  apply only to their own subtree. Whether they are removed, moved or rewritten is decided at the
  project's integration. The procedure lists them as "inert here" in its summary.
- **Source's own `README` and `LICENSE`**: copied as they are. If either is missing, the procedure
  warns, because constitution III expects both. The project's import spec decides how to add them.
  Until a `LICENSE` exists in the directory, the root MIT licence applies (README "License"), so the
  warning says so.
- **Source's lockfiles and dependency roots** (`Cargo.lock`, `Cargo.toml` with `[workspace]`,
  `package.json`, …): copied as they are. They are the project's own dependency root until its
  integration (see User Story 4).
- **Source's existing decision records** (ADRs and the like): copied as files and kept as history
  (AGENTS.md "Imported projects").
- **Source's own `specs/`, `AGENTS.md`, `CLAUDE.md`**: copied as files. An agent opened inside
  `projects/<name>/` reads the nested `AGENTS.md`/`CLAUDE.md` files, so the procedure lists them in
  its summary for the person to review. The project's integration decides what to do with them.
- **Very large source** (many files or large binaries): no fixed limit. Large and binary files are
  marked for review, and the person decides.
- **Source tags and releases**: not brought over. Old tags stay in the source. Releases made here
  use `<name>/vX.Y.Z` (constitution III), with no requirement to continue the source's numbering.
- **Source in SHA-1 format**: nothing to convert. The source commit ID is recorded as the source
  shows it, in its own format.
- **Source unreachable or private**: allowed. A private source's location is not recorded
  (FR-008a). The origin record says that the earlier history cannot be read here, and the person
  confirms this before the import (FR-009).
- **Changes made in the source after the import**: not brought in. The source is frozen at import
  (FR-014). A commit made there afterwards stays there.
- **Interrupted run** (the person aborts, or a step fails after the scan): the target is left as it
  was before the run. Partial files and half-made commits are not left behind.

## Requirements *(mandatory)*

### Functional Requirements

**Principle (constitution)**

- **FR-001**: Constitution III MUST stop saying that a project brings its history with it. It MUST
  say instead:
  - a project is imported as its files at one commit;
  - its history stays in the source repository;
  - the origin is recorded.

  The tag prefix rule (`<name>/vX.Y.Z`) MUST stay.
- **FR-002**: Constitution IV MUST redefine the pre-import scan: the files being copied are scanned
  for secrets and reviewed for personal data and other material that may not be published, and what
  cannot be published is not imported. The whole history is no longer scanned, because it is not
  imported.
- **FR-002a**: The constitution MUST name the "not yet integrated" state as a temporary exception to
  I (built and tested by Bazel) and II (versions only at the root). It holds only between a
  project's import and its integration, and integration is that project's next work.
- **FR-003**: The constitution version MUST become 2.0.0 (MAJOR: principles redefined, per its own
  Governance rule), with the amendment date and the Sync Impact Report updated.

**Procedure: copying**

- **FR-004**: The procedure MUST take three inputs: a source repository (a local path or a clone
  URL that git can read), a commit in it, and a project name. It MUST copy exactly the files tracked
  at that commit into `projects/<name>/`, keeping:
  - content;
  - relative paths;
  - executable bits;
  - symlinks.
- **FR-005**: The procedure MUST NOT copy any of the following:
  - ignored, untracked or uncommitted files from any working tree of the source;
  - any commit, tag, branch or other ref of the source.

  The target MUST gain exactly one commit, on the import spec's branch (FR-021a), whose parent is
  the target's previous `HEAD`.
- **FR-006**: The procedure MUST refuse, before any change to the target, in each of these cases:
  - the project name is invalid;
  - `projects/<name>/` already exists;
  - the commit cannot be found;
  - the target working tree has uncommitted changes;
  - the source contains submodules or Git LFS pointers at the chosen commit;
  - a symlink would point outside `projects/<name>/`.

  It MUST stop in the same way when the secret scan reports a finding (FR-011).
- **FR-007**: On any refusal, failure or abort, the target repository MUST be left as it was before
  the run: no files, branch or commit.

**Origin record**

- **FR-008**: Each import MUST record its origin in two places:
  1. The import commit's message names the source repository location and the full ID of the copied
     commit.
  2. A record file inside `projects/<name>/` contains:
     - the source repository location (see FR-008a for a private source);
     - the full commit ID;
     - the import date;
     - a statement that the project's earlier history is in the source repository.

  The plan decides the record's exact format and file name. The format MUST be machine-checkable.
- **FR-008a**: For a private source, the record and the import commit message MUST NOT contain its
  location (URL, host, owner or repository name). Both MUST say "not recorded: private source" in its
  place and still give the full commit ID. The procedure MUST check the commit message and the
  record it writes for the location it was given, and refuse to commit if the location appears.
- **FR-009**: The record MUST say whether the source repository will stay reachable to readers of
  this repository. Before an import, the person MUST state whether the source is public or private
  (which decides FR-008a) and confirm one of these:
  - the source is public and will be kept: archived, not deleted;
  - the history will not be reachable to readers here, for example because the source is private or
    will be deleted.

  Both are allowed. In the second case the record states that the earlier history cannot be read
  here, so a reader who arrives through `git blame` knows the trail ends at the import commit.
- **FR-010**: `AGENTS.md` MUST say that after an import the source repository holds the only copy of
  the project's earlier history. When the record says the source stays reachable, it is archived
  rather than deleted.
- **FR-010a**: A repository check, run by `bazel test //...`, MUST fail when a directory under
  `projects/` has no complete origin record (any required field missing or empty). For a private
  source, the location field is complete when it says "not recorded: private source". Projects
  created here rather than imported MUST be able to declare that they have no source, so the check
  does not force a record on them.

**Scan and review before import**

- **FR-011**: Before writing anything to the target, the procedure MUST scan the files to be copied
  with the repository's pinned secret scanner (the version in `.mise.toml`). On any finding it MUST
  stop, report each finding's file and rule, and not print the secret value.
- **FR-012**: After a clean scan, the procedure MUST show the person the files to be copied, with
  sizes, and mark the ones that need particular review:
  - binary files;
  - large files;
  - files whose names suggest credentials or personal data;
  - inert CI and configuration files;
  - nested agent instructions;
  - a missing `README` or `LICENSE`.

  It MUST proceed only on the person's explicit confirmation. A non-interactive run is allowed only
  with an explicit flag that states that the review was done.
- **FR-013**: The procedure's documentation MUST say what happens on a finding. The preferred path
  is to remove the material in the source (a new commit there) and import that commit. Removing a
  file from what is copied is not done by the procedure. [Assumption: see Assumptions]

**Later changes in the source**

- **FR-014**: The procedure's documentation MUST state that the source is frozen at import:
  - from the import commit on, the project is developed only here;
  - work still planned in the source is finished before the import, and the finished commit is the
    one imported;
  - the source is then archived, or deleted when the record says it will not be kept (FR-009).

  Bringing in later changes from the source (a re-import) is not provided. If one is ever needed,
  it is decided in a spec of its own.

**State between import and integration**

- **FR-015**: A freshly imported project MUST be marked "not yet integrated". While the mark is
  present:
  - the project's own build files are not loaded by `bazel test //...` or the lint build;
  - repository checks that enforce this repository's own conventions on file contents (today: the
    spec-reference check) skip the project's files.
- **FR-016**: While a project is marked as not yet integrated, the secret scan (pre-push where it
  applies, and CI's history scan) and the origin-record check MUST still cover it.
- **FR-017**: Import and integration MUST be separate pull requests:
  - the import pull request contains only the copied files, the origin record, the "not yet
    integrated" mark and the bookkeeping the procedure itself makes;
  - the integration pull request, under the project's own spec, removes the mark and adapts the
    project.

  Each import is its own spec (AGENTS.md), even when the import pull request contains no adaptations.
- **FR-017a**: The "not yet integrated" state MUST be temporary, with no fixed deadline. A project
  that carries the mark gets no other changes before its integration, apart from fixes needed to
  keep it publishable, such as removing material found after the import. Integration is its next
  work.
- **FR-017b**: The projects that carry the mark MUST be listed where readers see them: the README
  lists each one with its import date. A repository check MUST fail when that list and the projects
  actually marked disagree.
- **FR-018**: The procedure MUST NOT change any root dependency root (`Cargo.toml`, `MODULE.bazel`,
  lockfiles at the root, `.mise.toml`). Moving the project onto the root versions is its integration
  (constitution II).

**Scope**

- **FR-019**: Re-importing into an existing `projects/<name>/` (replacing files with a newer source
  commit) is outside this procedure (FR-014). The refusal for an existing directory (FR-006) also
  covers this case.
- **FR-020**: The procedure MUST be usable for any project, whatever its languages. It MUST NOT
  assume Rust, Bazel files or Spec Kit in the source.

**Where it runs, and tests**

- **FR-021**: The procedure's scripts and their tests MUST live in this repository, and the tests
  MUST run under `bazel test //...`. The tests MUST create their own throwaway source and target
  repositories, and MUST NOT need network access or a real source repository.
- **FR-021a**: The documentation MUST give the order of an actual import, because a push publishes
  the files at once and for good:
  1. The project's import spec and plan are written on `feature/NNN-<name>-import` and pushed,
     without the copied files, in a draft pull request.
  2. A person approves them. The approval covers the decision to publish the project's files.
  3. The import is run on the host, and the import commit is added to the same branch and pushed.

  The procedure MUST refuse to run on a branch whose spec directory for this import does not exist.
  The person confirms at the review prompt that the spec was approved.
- **FR-022**: The documentation MUST say that an actual import runs on the host, by a person or by
  an agent that confirms each action. The reasons are that it reads another repository, which the
  agent container's token and rules do not allow, and that it pushes a branch with the person's own
  credentials. Work on that branch then continues in the container.

**Documentation that changes with this**

- **FR-023**: README MUST be updated in three places:
  - Layout: `projects/<name>/` is imported as files, with its origin recorded;
  - Principle 4: the copied files are scanned, not histories;
  - Roadmap Phase 2: the files-only import, the pre-import scan, the origin record and the tag prefix.

  README MUST also describe how to run an import, or link to that description, and hold the list of
  projects not yet integrated (FR-017b). The list is empty until the first import.
- **FR-024**: `AGENTS.md` MUST be updated in three places:
  - "Projects": an import copies files and is always its own spec;
  - "Decisions and how to find them": a line whose last change is the import commit continues in the
    source repository at the recorded commit;
  - "Imported projects": unchanged in substance, decision records stay as history.

### Key Entities

- **Source repository**: the repository a project comes from. It keeps the project's history and
  tags. Attributes:
  - location;
  - whether it stays reachable (public and archived, or not).
- **Source commit**: the one commit whose tracked files are copied, recorded by its full ID.
- **Import commit**: the single commit here that adds `projects/<name>/`. Its message names the
  source (unless it is private) and the source commit.
- **Origin record**: a machine-checkable file in `projects/<name>/`. Attributes:
  - source location, or "not recorded: private source";
  - source commit;
  - import date;
  - reachability statement (reachable and archived, or not reachable here).
- **"Not yet integrated" mark**: a state of an imported project. While it is present, the project's
  own build files are not loaded and repository-convention checks skip its contents. The project's
  integration pull request removes it. The mark is temporary: integration is the project's next work,
  and marked projects are listed in the README.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: In the tests, an import reproduces the source commit's tracked files exactly: the
  file list, content and modes match, with no differences. The target gains exactly one commit.
- **SC-002**: In the tests, a source containing a recognisable fake secret never results in any file
  or commit in the target, and the person is told which file to fix.
- **SC-003**: From any line of an imported project, a reader reaches the source repository and the
  exact source commit in at most two steps: `git blame`, then the import commit or the origin record.
- **SC-004**: A freshly imported project that would not build here leaves `bazel test //...`, the
  lint build and CI green. Removing its "not yet integrated" mark makes its own problems visible to
  those same checks.
- **SC-005**: The maintainer can carry out the Phase 3 import from the documentation alone, without
  steps that are not written down.
- **SC-005a**: At any time, the README's list of projects not yet integrated matches exactly the
  projects that carry the mark. A mismatch fails `bazel test //...`.
- **SC-006**: After this change, no current-state document (constitution, README, AGENTS.md) still
  says that a project brings its history with it or that histories are scanned before import.

## Assumptions

- **Copy as is.** The import brings the project in as it is. Everything that adapts it, including
  removing inert CI files, adding a missing `LICENSE` or rewriting nested agent instructions, belongs
  to the project's integration spec or its import spec, not to the procedure.
- **Findings are fixed in the source.** If the scan or the review finds material that may not be
  published, it is removed in the source and a new source commit is imported. The procedure has no
  option to drop individual files, so the copy and the record always match one source commit
  exactly.
- **Origin record format.** The exact file name and format are decided in the plan, under two
  constraints: a person can read the record, and a check can parse it.
- **"Not yet integrated" mechanism.** The plan decides how the mark is implemented, for example an
  entry that keeps Bazel from loading the directory, plus an exclusion in the spec-reference check.
  The spec only fixes its effect (FR-015, FR-016).
- **Branch name for an import.** An actual import is its own spec, so its branch is that spec's
  `feature/NNN-<name>-import` (AGENTS.md: put the project name in the slug). The procedure commits on
  the branch that is checked out and creates no branch of its own (FR-021a).
- **Scanner.** The secret scanner is the one already pinned in `.mise.toml` and used by CI and the
  pre-push hook. No new scanning tool is introduced.
- **Personal data review.** This review is a person's judgement, supported by the procedure's
  file list and markers. No automated personal-data detector is added.
- **Where the procedure lives.** The procedure is repository tooling (the root holds "agent tooling
  and checks"), so it lives under `tools/`, not in a project.
