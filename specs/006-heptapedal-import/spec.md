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
Revised 2026-12-17, after `specs/007-import-replacement` and `specs/008-import-rule-drafts` merged,
to fix concerns in the copy with drafted rule files instead of in the source.

## Background

- **The procedure exists** (`specs/005-import-procedure`, pull request #7). It copies the tracked
  files of one source commit into `projects/<name>/` as one commit, scans them with the pinned
  secret scanner before writing anything, lists every file with review markers, and asks the
  person to confirm. It writes `ORIGIN`, the `.bazelignore` line and the README entry in the same
  commit.
- **Concerns are fixed in the copy** (`specs/007-import-replacement`, pull request #8): rule files
  replace strings in the copy and leave out entries, and `ORIGIN` lists every `replaced:`,
  `renamed:` and `excluded:` path. Submodules, Git LFS pointers and symlinks leaving the project are
  left out and recorded instead of stopping the import.
- **The rules are drafted** (`specs/008-import-rule-drafts`, pull request #13): `--draft-rules <dir>`
  writes `secrets.tsv` (scan findings replaced by `REDACTED`, opened by no one) and `rules.tsv`
  (the private location's URL forms replaced by this repository's URL, exclusions of files named
  like credentials or personal data, notes on single names left). An agent on the host may draft
  and correct them; the person runs the final import and types `yes`.
- **Order** (005 FR-021a, README "Importing a project"): this spec and its plan are pushed on
  `feature/006-heptapedal-import` without the files, in a draft pull request. A person approves
  them; that approval is the decision to publish heptapedal's files. Only then are the rules drafted
  and the import run on the host, and the import commit is added to this branch and pushed from the
  host.
- **The agent container cannot read the source.** Its token is limited to this repository and its
  rules forbid reaching other repositories. Everything this spec says about the source's contents
  is therefore either stated by the maintainer or found by the procedure's own scan and review on
  the host.
- **This is the procedure's first real use.** Anything the procedure gets wrong in practice is
  fixed through a change to the procedure (a spec of its own, or a minor fix of 005), not worked
  around in this import.

## Clarifications

### Session 2026-12-14

- Q: Which repository is the source, and is it public or private? → A: Private. Its location is not
  recorded here.
- Q: Which commit is imported? → A: The head of the source's default branch,
  `99bb63657300b453d1bb728e5af6f7d504b87bb8` (tagged `v0.3.7` in the source). No further work is
  planned in the source before the freeze.
- Q: What licence does heptapedal carry, and is one added before the import? → A: None is added.
  The root MIT licence applies until integration.
- Q: Can a review concern such as the source's location be fixed in the copy instead of the source?
  → A: Yes. The import procedure gains string replacement on the import side, usable for review
  concerns and for secret-scan findings, in a separate spec (007) that amends constitution IV and the
  procedure of 005. This import waits until that spec merges. (Revised below: 007 and 008 merged,
  and FR-004, SC-002 and research R4 use them.)

### Session 2026-12-17 (picture shared in the conversation, translated from Japanese)

- Q: How does the import run now that 007 and 008 are merged? → A: As shared: an agent on the host
  drafts the rules (`--draft-rules`), reads the review list and `rules.tsv`, corrects `rules.tsv` and
  reports what it changed by file and reason, without strings; the maintainer runs the final import
  in their own terminal from one pasted command and types `yes`; a pasted check block verifies the
  commit against the source before the push; the agent in the container finishes the pull request.
  Concerns are fixed by rules in the copy, so the recorded commit stays as it is.
- Q: Who drafts and corrects the rules? → A: The agent on the host, each action confirmed by the
  maintainer. The maintainer may also do it themselves.
- Q: Who pushes from the host? → A: The maintainer. An agent on the host, each action confirmed,
  is not ruled out.
- Q: When is the draft directory, whose `secrets.tsv` holds real secrets, deleted? → A: After the
  pull request merges, so that a re-run stays possible until then.
- Q: Is the work after the merge (archiving the source, deleting the draft directory) required? →
  A: No: both are optional, left to the maintainer.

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

After approval, on the host, on `feature/006-heptapedal-import`: an agent (each action confirmed by
the maintainer) or the maintainer drafts the rule files with the values this spec records, reads
the review list and `rules.tsv`, and corrects `rules.tsv`. The maintainer runs the import with both
files in their own terminal, reads the list and types `yes`, runs the check block, and pushes the
branch.

**Why this priority**: This is the change itself: heptapedal's files arrive here, with a record of
where they came from.

**Independent Test**: After the push, the branch has exactly one more commit than the approved spec
commits, touching only `projects/heptapedal/`, `.bazelignore` and the README's not-yet-integrated
list; `ORIGIN` gives the commit this spec records and lists the differences; the check block of
the quickstart prints `All checks passed.`; `bazel test //...` passes.

**Acceptance Scenarios**:

1. **Given** the approved spec, **When** the draft mode runs with the recorded source and commit,
   **Then** nothing is written here, and the draft directory outside the checkout holds the rule
   files; the output names no secret and no location.
2. **Given** the drafts as corrected, **When** the maintainer runs the import with them, **Then**
   the scan of the result is clean, and it writes `projects/heptapedal/` with the files of that
   commit, byte for byte except those `ORIGIN` lists as replaced, renamed or excluded, its
   `ORIGIN`, the `.bazelignore` line and the README entry, as one commit.
3. **Given** a concern no rule can settle (for example a file that must be both kept and changed in
   a way a fixed string cannot express), **When** it is found, **Then** nothing is imported; it is
   fixed in the source, the recorded commit is updated with the maintainer's approval (FR-002,
   FR-004), and the drafts are made again.
4. **Given** the import commit is pushed, **When** CI runs, **Then** the required check passes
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
2. **Given** the merged import, **When** a reader opens `ORIGIN`, **Then** it gives the full source
   commit ID and says the source is private and its history is not readable here (FR-003).

---

### Edge Cases

These come from the procedure (005 "Edge Cases"); this spec records only what heptapedal decides.

- **Scan finding or review concern**: fixed in the copy by the drafted or corrected rules (FR-004).
  The finding's details are not written into this spec, the pull request or any commit here.
- **Source has no `LICENSE` or no `README`**: handled as FR-005 decides.
- **Source contains its own `specs/`, `AGENTS.md`, `CLAUDE.md`, `.github/` or lockfiles**: copied as
  they are, listed by the procedure for review. What happens to them is decided by the integration
  spec, not here.
- **Source contains submodules, Git LFS pointers or symlinks leaving the project**: left out by the
  procedure, listed before `yes` and recorded as `excluded:` (007). If one of them is needed for the
  project to make sense, that is noted for the integration spec.
- **Source changes after the recorded commit, before the import runs**: the recorded commit is still
  what is imported. Importing a later commit requires updating FR-002 in this spec (with the
  maintainer's approval) before the import.
- **The source's location leaks into a copied file** (for example a README badge or a `Cargo.toml`
  `repository` field naming the private source): the drafted rules replace its URL forms with this
  repository's URL (008). A single name of the location left elsewhere is noted in `rules.tsv`; the
  agent or maintainer adds a rule for it, or keeps it when it reveals nothing (for example an owner
  name that is public anyway), and says which in the report of corrections (FR-004, FR-012).
- **The drafts cannot be made or used as they are** (for example the draft mode refuses, or the
  import refuses a corrected rule): fixed in `rules.tsv` or, for a defect of the procedure, by a
  change to the procedure (Assumptions); never by editing `secrets.tsv`.
- **Source changes after the import**: none are expected; the source is frozen (FR-006). A later
  change there is not brought here by this spec.
- **Name**: `heptapedal`, which is a valid project name and has no release tags here yet.

## Requirements *(mandatory)*

### Functional Requirements

**Decisions recorded before approval**

- **FR-001 Source**: The source is a **private** repository. Its location MUST NOT be written
  anywhere in this repository: not in this spec, the plan, `ORIGIN`, a commit message or the pull
  request (005 FR-008a). The import runs with `--visibility private`, and the maintainer passes the
  location only on the host command line.
- **FR-002 Commit**: The import MUST copy source commit
  `99bb63657300b453d1bb728e5af6f7d504b87bb8` (the head of the source's default branch, tagged
  `v0.3.7` there). It is passed to the procedure as this full ID, not as a branch or tag name, so a
  later change in the source cannot alter what is imported. If the procedure resolves it to any
  other ID, the import stops.
- **FR-003 History**: Because the source is private, the history setting is `not-reachable` (the
  procedure's default for a private source; `private` with `reachable` is refused). `ORIGIN` and the
  import commit say the earlier history is not readable here, and the trail from a line in
  `projects/heptapedal/` ends at the import commit (AGENTS.md "Decisions and how to find them").
- **FR-004 Findings**: A secret-scan finding or a review concern MUST be resolved before `yes`, in
  the copy, with rule files (007, 008): the drafted `secrets.tsv` unchanged, and `rules.tsv` as
  drafted and corrected. Fixing the source and importing a new commit remains the fallback for a
  concern no rule can settle; the recorded commit (FR-002) is then updated, with the maintainer's
  approval, before the re-run. Details of a finding MUST NOT be written into this repository.
- **FR-005 Licence and README**: No licence is added to the source before the import. If the
  procedure warns that `LICENSE` is missing, the warning is accepted: until a `LICENSE` exists in
  `projects/heptapedal/`, the root MIT licence applies (README "License"). Giving heptapedal its own
  licence file, as constitution III expects, is left to the integration spec. If the source has no
  `README`, the same applies to it.
- **FR-006 Freeze**: Work planned in the source MUST be finished or dropped before the recorded
  commit is fixed. From the import commit on, heptapedal is developed here only; the source is no
  longer changed (archiving it is optional, FR-011). The maintainer named no pre-freeze work: the commit of FR-002
  is final.

**The import itself**

- **FR-007**: The import MUST be made with the procedure of `specs/005-import-procedure`,
  `specs/007-import-replacement` and `specs/008-import-rule-drafts`, on the host, on
  `feature/006-heptapedal-import`, after this spec and its plan are approved, with project name
  `heptapedal` and the source, commit, visibility and history setting recorded above, and with the
  rule files of FR-012.
- **FR-007a Roles**: The draft and the corrections of `rules.tsv` are made by an agent on the host,
  in a mode that asks the maintainer to confirm each action, or by the maintainer. No one opens
  `secrets.tsv` (008). The final import is run by the maintainer in their own terminal, who reads
  the list and types `yes`; an agent MUST NOT pass `--reviewed` or answer the prompt. The push from
  the host is the maintainer's; an agent on the host may make it with the maintainer's confirmation.
- **FR-008**: The import pull request MUST contain only this spec directory and the one import
  commit the procedure makes, plus the README roadmap update (FR-010). No adaptation of heptapedal's
  files (build, dependencies, layout, its own agent files or CI) is made in this pull request.
- **FR-009**: After the import commit, `bazel test //...` and `bazel build --config=lint //...` MUST
  pass unchanged, with heptapedal marked as not yet integrated.
- **FR-012 Rule files**: The draft directory MUST be outside the checkout. Before the final import,
  whoever corrected `rules.tsv` reports in the conversation, by file name and reason only, each
  correction (an exclusion deleted, a rule added, a note kept or ruled). Nothing from the draft
  directory is committed or quoted in this repository. The directory is kept until the pull request
  merges, so that a re-run stays possible. Deleting it after the merge is optional, and advised,
  since `secrets.tsv` holds real secrets.

**Documents**

- **FR-010**: The README roadmap MUST show Phase 3's import as done and its integration as the next
  step, in the same pull request. The not-yet-integrated list is written by the procedure.
- **FR-011**: After merge, archiving the source is optional, left to the maintainer. It holds the
  only copy of heptapedal's earlier history, which is not readable here anyway (FR-003): deleting it
  loses that history. This happens outside this repository; the pull request does not track it.

### Key Entities

- **Source repository**: where heptapedal lives today; private, location not recorded; archived
  after the import if the maintainer chooses (FR-001, FR-003, FR-011).
- **Recorded commit**: the one source commit whose tracked files are copied (FR-002).
- **Draft directory**: on the host, outside the checkout; holds `secrets.tsv` and `rules.tsv` for
  this import; kept until the merge, then deleted if the maintainer chooses (FR-012).
- **Import commit**: the single commit on this branch that adds `projects/heptapedal/`, its
  `ORIGIN`, the `.bazelignore` line and the README entry.
- **`ORIGIN` record**: says the source is private (`not recorded: private source`), gives the full
  commit ID, the import date, says the history is not readable here, and lists the `replaced:`,
  `renamed:` and `excluded:` paths, if any.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: The draft pull request is approved with zero heptapedal files in it, and zero open
  questions left in this spec.
- **SC-002**: The import pull request adds exactly one import commit. Every entry under
  `projects/heptapedal/` other than `ORIGIN` is either identical to the recorded source commit's
  entry at the same path or listed in `ORIGIN` as `replaced:` or `renamed:`; every entry of the source
  commit without an identical copy at its path is accounted for by a `replaced:`, `renamed:` or
  `excluded:` line.
- **SC-003**: The secret scan reports zero findings, both in the procedure on the host and in CI on
  the pushed branch.
- **SC-004**: All repository checks (tests and lint) pass on the import pull request without any
  change to the repository's checks or to heptapedal's files.
- **SC-005**: A reader starting from any line in `projects/heptapedal/` reaches the import commit
  and its `ORIGIN`, which state the source commit ID and that the earlier history is not readable
  here, in at most the steps `AGENTS.md` ("Decisions and how to find them") describes.
- **SC-006**: No file, commit message or pull request text in this repository names the private
  source's location.
- **SC-007**: Zero lines of the rule files are typed by hand except corrections of `rules.tsv`, and
  zero lines of `secrets.tsv` are edited or read.

## Assumptions

- The import procedure (`specs/005-import-procedure`, `specs/007-import-replacement`,
  `specs/008-import-rule-drafts`) works as specified; if its first real run shows a defect, the
  procedure is fixed by its own change and this import waits for it.
- The maintainer runs the import on the host with gitleaks installed through `mise install`, and
  pushes the branch from there.
- heptapedal is a single project that belongs in one directory, `projects/heptapedal/`; splitting it
  is not considered.
- Integration (Bazel build, moving onto root dependency versions, container images, release under
  `heptapedal/vX.Y.Z`) is the next spec, `feature/NNN-heptapedal-integration`. Nothing in this spec
  decides how it is done.
- The source's old tags and releases stay in the source; releases here start fresh under the
  `heptapedal/` prefix.
