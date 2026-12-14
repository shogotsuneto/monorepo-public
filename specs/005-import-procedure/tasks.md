---

description: "Tasks for Import Procedure (Copy a Project's Files into projects/<name>/)"
---

# Tasks: Import Procedure (Copy a Project's Files into `projects/<name>/`)

**Input**: Design documents from `specs/005-import-procedure/`

**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md),
[data-model.md](data-model.md), [contracts/import-cli.md](contracts/import-cli.md),
[contracts/origin-record.md](contracts/origin-record.md), [quickstart.md](quickstart.md)

**Tests**: Required by constitution VI. Each test case is written before the code it checks and is
seen to fail. Cases map to the spec's acceptance scenarios (research.md R7). The real-gitleaks
check is manual (quickstart.md, "On the host").

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: the user story in spec.md the task serves

## Phase 1: Setup

**Purpose**: The packages and files the stories build on.

- [X] T001 [P] Create `tools/import/BUILD.bazel` with `sh_library` `test_lib` (testonly,
  `tests/lib.sh`), `sh_test` `import_test` (data: `import.sh`; the gitleaks pin comes from the `.mise.toml` that
  `make_target` writes, T004) and `sh_test`
  `portability_test` (data: `import.sh`, `tests/*.sh`), following the pattern of
  `tools/agent/BUILD.bazel`. Add a header comment naming specs/005-import-procedure
- [X] T002 [P] Create `.bazelignore` at the root, holding only a header comment: it says that lines
  `projects/<name>` mark projects not yet integrated, as in contracts/origin-record.md, and that no
  other `projects/` line belongs there
- [X] T003 [P] ~~Export `README.md` and `.bazelignore` from the root `BUILD.bazel`~~ Dropped at
  implementation: no target reads them through Bazel. `projects_test` and `repo_spec_refs_test` read
  the checkout directly, and the other tests build their own fixtures (analysis finding U3)

---

## Phase 2: Foundational (blocking prerequisites)

**Purpose**: The test library, which every story's tests use, and the constitution text, which the
documentation in later phases refers to.

- [X] T004 Write `tools/import/tests/lib.sh` with these parts:
  - a sandbox `HOME` and git identity, as in `tools/agent/tests/lib.sh`;
  - `make_source`: a SHA-1 repository with several commits, an ignored file, an untracked file,
    an executable file, a nested directory, a symlink inside the tree, and a `.gitattributes` with
    `export-ignore`, `export-subst` and `eol=crlf` entries, so a copy made with `git archive` or a
    checkout would differ;
  - `make_target`: a SHA-256 repository with a `projects/.gitkeep`, a README containing the empty
    list markers, a `.mise.toml` with a `gitleaks` pin, and a branch `feature/900-<name>-import`
    whose spec directory exists. The branch name is built from a variable, so the spec-reference
    check does not match it;
  - `fake_gitleaks`: answers `version` with the pin, logs its arguments, and for `dir` writes a
    JSON report with a finding for every file containing `FAKE-SECRET`, then exits 1;
  - `begin_case`, `assert_eq`, `assert_contains` and `finish`;
  - `assert_target_unchanged`: compares `HEAD`, the branch list, `git status --porcelain` and the
    absence of `projects/<name>`
- [X] T005 Amend `.specify/memory/constitution.md` as in research.md R8:
  - III and IV redefined (files only with `ORIGIN`, the tag prefix kept, the copied files scanned
    and reviewed, what cannot be published removed in the source first);
  - I and II each get a bullet for the temporary "not yet integrated" exception, whose way out is
    integration as the project's next work (FR-001, FR-002, FR-002a);
  - version 2.0.0, Last Amended set to the date of the change, and the Sync Impact Report listing
    README, AGENTS.md and `tools/` as follow-ups (FR-003)

**Checkpoint**: from here until Phase 7, the constitution and the current README and AGENTS.md
disagree. Finish within this pull request.

---

## Phase 3: User Story 1 - Import a project as files (Priority: P1) 🎯 MVP

**Goal**: `tools/import/import.sh` copies the tracked files of one source commit into
`projects/<name>/`, as one commit on the import spec's branch.

**Independent Test**: `bazel test //tools/import:import_test` passes the US1 cases. Each case
creates a throwaway source and target, runs the script with `--reviewed`, and compares the files.

### Tests for User Story 1 (write first, see them fail)

- [X] T006 [US1] In `tools/import/tests/import_test.sh`, add the copying cases:
  - **byte-exact copy**: `diff -r` between `projects/<name>/` (minus `ORIGIN`) and a `git ls-tree`
    / `cat-file` reconstruction of the source commit. This covers content, executable bits and
    symlinks, and proves that the `.gitattributes` entries had no effect;
  - **nothing else**: the ignored and untracked files are absent;
  - **chosen commit**: an older commit is copied, not the branch tip;
  - **one commit**: exactly one new commit, whose parent is the old `HEAD`, on the same branch, and
    no source tags in the target;
  - **message**: the commit message names the source and the full commit ID;
  - **SHA-1 into SHA-256**: works, and records the 40-digit ID.

  Public cases give the source as a `file://` URL (contracts/import-cli.md). Cite data-model.md
  `Import commit.Parent`, `Import commit.Paths changed` and
  `Source commit.Full ID`
- [X] T007 [US1] In `tools/import/tests/import_test.sh`, add the refusal cases. In each, the target
  is unchanged (`assert_target_unchanged`) and the exit code is 1, or 2 for usage:
  - invalid names (`Foo`, `a/b`, `..`, `-x`, `a--b`), citing data-model.md `Imported project.Name`;
  - an existing `projects/<name>`;
  - an existing tag `<name>/v1.0.0`;
  - a wrong branch, or a missing spec directory (FR-021a);
  - uncommitted changes to a tracked file;
  - an unknown commit;
  - a submodule, or an LFS pointer, at the commit (data-model.md `Source commit.Tree entries`);
  - a symlink to an absolute path, or one that leaves the project directory with `..`;
  - a public source given as a bare path (no scheme);
  - `--visibility private --history reachable`;
  - missing gitleaks, or the wrong gitleaks version;
  - an injected failure inside step 7, for example a read-only `.bazelignore`, after which the
    target is restored;
  - an interrupt: with `--reviewed`, a fake `git` wrapper sends INT to the script during step 7,
    after which the target is restored
- [X] T008 [P] [US1] Write `tools/import/tests/portability_test.sh` with the bash 3.2 rules of
  `tools/agent/tests/portability_test.sh`, applied to `tools/import/import.sh` and its tests

### Implementation for User Story 1

- [X] T009 [US1] Write `tools/import/import.sh` steps 1–5 and 7, per contracts/import-cli.md:
  - argument parsing and usage (exit 2);
  - target checks, including the branch and spec-directory check (FR-021a) and the tag-prefix
    check;
  - the gitleaks version check against `.mise.toml`;
  - the bare clone into `mktemp -d`, with a trap that removes it;
  - resolving the commit to its full ID;
  - `ls-tree -r -z` staging with per-mode handling;
  - refusals for submodules, LFS pointers and escaping symlinks (lexical normalisation);
  - the move into `projects/<name>/`;
  - restoring the target on failure and on INT/TERM (trap).

  Use bash 3.2 and BSD-compatible commands only. Cite data-model.md `Imported project.Name`,
  `Source commit.Full ID`, `Source commit.Tree entries`, `Imported project.Files`,
  `Source repository.History reachability` (the `--history` option and its default) and
  `Source repository.Object format` (recorded as given, not converted). Leave step 6 as a stub that passes; T013 fills it in
- [X] T010 [US1] In `tools/import/import.sh`, write the commit step:
  - stage exactly `projects/<name>/`, `.bazelignore` and `README.md`, and nothing else (data-model.md
    `Import commit.Paths changed`);
  - use the message format of contracts/origin-record.md;
  - print the new commit's full ID on stdout.

  `ORIGIN` and the two bookkeeping lines are added in T018 and T024. Until then, commit the copied
  files only, so that the US1 tests pass. Cite data-model.md `Import commit.Parent` and
  `Import commit.Message`

**Checkpoint**: US1 cases pass. The script copies and commits, with a stub scan.

---

## Phase 4: User Story 2 - Nothing that cannot be published reaches the repository (Priority: P1)

**Goal**: The pinned gitleaks scans the staged files with the source's own scanner configuration
ignored. Files that need review are marked, and the person confirms before anything is written.

**Independent Test**: The US2 cases of `import_test` pass. A `FAKE-SECRET` file stops the import
with the target unchanged.

### Tests for User Story 2 (write first, see them fail)

- [X] T011 [US2] In `tools/import/tests/import_test.sh`, add the scan cases:
  - **finding**: exit 1, the file path and rule printed, the secret value not printed, and the
    target unchanged;
  - **history only**: a secret in an earlier source commit but not in the chosen one does not stop
    the import;
  - **hardened flags**: the fake's log shows `--config` pointing to a file that holds only
    `useDefault = true`, `--gitleaks-ignore-path` pointing to an empty directory,
    `--ignore-gitleaks-allow`, `--max-archive-depth`, `--redact` and a JSON report;
  - **source configuration ignored**: a `.gitleaks.toml` and a `.gitleaksignore` in the source
    change nothing
- [X] T012 [US2] In `tools/import/tests/import_test.sh`, add the review cases:
  - **markers**: each marker of contracts/import-cli.md appears on a matching file (`binary`,
    `large` above 1 MiB, `credentials?`, `personal-data?`, `inert-here`, `agent-instructions`);
  - **missing README or LICENSE**: a warning, and the licence warning mentions the root MIT
    licence;
  - **declined prompt**: answering anything other than `yes` on stdin exits 1 with the target
    unchanged;
  - **no terminal**: without `--reviewed` and without a terminal answer, the script refuses

### Implementation for User Story 2

- [X] T013 [US2] In `tools/import/import.sh`, replace the step 6 stub, per research.md R2 and
  contracts/import-cli.md:
  - write the `useDefault` config file and the empty ignore directory into the temporary directory;
  - run `gitleaks dir` on the staging directory with the hardened flags;
  - parse the JSON report with `sed`/`grep` (no `jq`) to print `file:line rule` for each finding;
  - compute the markers and the README/LICENSE warnings;
  - print the list with sizes;
  - read the confirmation, or accept `--reviewed`

**Checkpoint**: US1 and US2 cases pass. The script is safe to run on a real source.

---

## Phase 5: User Story 3 - Follow an imported line back to its history (Priority: P2)

**Goal**: Every project has a complete `ORIGIN`. A private source's location never reaches a
commit, and a check keeps the records complete.

**Independent Test**: `bazel test //tools/repo:projects_check_test` passes on fixture trees, and
the US3 cases of `import_test` pass.

### Tests for User Story 3 (write first, see them fail)

- [X] T014 [P] [US3] Write `tools/repo/projects_check_test.sh`, with fixture trees built in
  `TEST_TMPDIR`, covering every failure in contracts/origin-record.md "`//tools/repo:projects_test`"
  items 1–2:
  - a missing `ORIGIN`;
  - a missing, empty, unknown or repeated key;
  - a malformed `commit` (wrong length, uppercase) or `imported` date;
  - private with `in the source repository, archived`;
  - the `created in this repository` form with extra keys.

  Also cover the passing cases: an empty `projects/`, a valid imported record (public and
  private), and a valid created-here record. Cite data-model.md `Origin record` (`source`,
  `commit`, `imported`, `history`)
- [X] T015 [US3] In `tools/import/tests/import_test.sh`, add the record cases:
  - **public** (source given as a `file://` URL): `ORIGIN` holds the given URL, the full ID, today's UTC date and
    `in the source repository, archived`;
  - **private**: `ORIGIN` and the commit message say `not recorded: private source` with
    `not readable here`, and neither contains the source path or URL, nor its host, owner or
    repository name;
  - **files naming the private source**: a copied file that names the source gets the
    `names-source` marker;
  - **`--history not-reachable` with a public source**: recorded as `not readable here`.

  Cite data-model.md `Source repository.Visibility` and `Source repository.History reachability`

### Implementation for User Story 3

- [X] T016 [P] [US3] Write `tools/repo/check_projects.sh ROOT`, covering items 1–2 of
  contracts/origin-record.md (the `ORIGIN` checks): one line per problem naming the project, exit 1
  on any problem. Use bash 3.2-compatible `sed`/`grep` parsing. Cite data-model.md
  `Origin record.source`, `Origin record.commit`, `Origin record.imported` and
  `Origin record.history`
- [X] T017 [US3] Add the `sh_test` targets to `tools/repo/BUILD.bazel`:
  - `projects_check_test` (data: `check_projects.sh`);
  - `projects_test`, which runs `tools/repo/projects_test.sh` on the checkout, located through
    `//:MODULE.bazel` as in `repo_spec_refs_test`, tagged `local` and `external`, with a comment
    pointing to plan.md Complexity Tracking.

  Then write `tools/repo/projects_test.sh`
- [X] T018 [US3] In `tools/import/import.sh`, write `projects/<name>/ORIGIN` in the format of
  contracts/origin-record.md. The import date is `date -u +%Y-%m-%d`. For a private source:
  - check the record and the message for the location (as given, and its host, owner and
    repository name parts), and refuse to commit on a match (FR-008a);
  - mark copied files that contain the location as `names-source`.

  Cite data-model.md `Origin record.source`, `Origin record.commit`, `Origin record.imported`,
  `Origin record.history` and `Source repository.Visibility`
- [X] T019 [US3] Add `projects/.gitkeep` handling to `tools/repo/check_projects.sh`: only
  directories count as projects, so an empty `projects/` passes `projects_test` on the real
  checkout

**Checkpoint**: US3 cases and both `projects_*` tests pass on the real checkout (no projects yet).

---

## Phase 6: User Story 4 - A freshly imported project does not break the repository's checks (Priority: P2)

**Goal**: The `.bazelignore` line and the README list mark a project as not yet integrated. Bazel
and the spec-reference check skip it, while the secret scan and the `ORIGIN` check still cover it.

**Independent Test**: In a fixture tree with a project that is not yet integrated, carrying its own
`BUILD` file and a spec path that does not exist here:
- `check_projects.sh` passes;
- `repo_spec_refs_test`'s file list leaves out the project;
- removing the `.bazelignore` line makes `check_projects.sh` fail on the README list.

### Tests for User Story 4 (write first, see them fail)

- [X] T020 [P] [US4] In `tools/repo/projects_check_test.sh`, add the cases for items 3–5 of
  contracts/origin-record.md:
  - a `.bazelignore` line for a project that does not exist, or one that names a subdirectory;
  - the README list and `.bazelignore` disagreeing, in either direction;
  - missing or repeated markers;
  - a README date that differs from `imported`.

  Also cover the passing case: a marked project with its own `BUILD` file. Cite data-model.md
  `Imported project.State` and `"Not yet integrated" list`
- [X] T021 [P] [US4] Write `tools/repo/spec_refs_filelist_test.sh`. On fixture trees,
  `spec_refs_filelist.sh ROOT` must list:
  - the tracked files;
  - minus the Spec Kit-managed ones;
  - minus the files under any `projects/<name>/` named in `.bazelignore`.

  An integrated project's files stay in the list. Add the `sh_test` to `tools/repo/BUILD.bazel`
- [X] T022 [US4] In `tools/import/tests/import_test.sh`, add the bookkeeping cases:
  - after an import, `.bazelignore` has `projects/<name>` and the README list has the entry with
    the `imported` date;
  - `check_projects.sh` passes on the target;
  - only these three paths changed (data-model.md `Import commit.Paths changed`)

### Implementation for User Story 4

- [X] T023 [US4] Extend `tools/repo/check_projects.sh` with items 3–5 of contracts/origin-record.md
  (the `.bazelignore` lines, the README markers and list, and the dates). Cite data-model.md
  `Imported project.State` and `"Not yet integrated" list`
- [X] T024 [US4] In `tools/import/import.sh`, append `projects/<name>` to `.bazelignore` and insert
  the README entry between the markers, sorted by name. Both edits are covered by the restore on
  failure. Cite data-model.md `Imported project.State` and `"Not yet integrated" list`
- [X] T025 [US4] Move the file-list logic of `tools/repo/repo_spec_refs_test.sh` into
  `tools/repo/spec_refs_filelist.sh`, adding the `.bazelignore` exclusion. Make
  `repo_spec_refs_test.sh` pipe its output to the tool. Update both header comments

**Checkpoint**: All four stories' tests pass. `bazel test //...` passes on the real checkout.

---

## Phase 7: Polish & Cross-Cutting Concerns

- [X] T026 [P] Update `README.md`:
  - Layout: `projects/<name>/` is imported as files, with `ORIGIN`; add `tools/import/` and
    `.bazelignore`;
  - Principle 4: the copied files are scanned, not histories;
  - a new section "Importing a project": the order (spec first, then the import on the host, then
    push; integration next), the command with a pointer to
    specs/005-import-procedure/contracts/import-cli.md, freezing the source, private sources, and
    the not-yet-integrated list with its empty markers;
  - what to do on a scan finding or a review concern (FR-013): remove it in the source, commit
    there, and import that commit. The procedure has no option to drop files;
  - Roadmap Phase 2: the new content, and the status done once merged (FR-023)
- [X] T027 [P] Update `AGENTS.md`:
  - "Projects": imports are files only, always their own spec, and run on the host (README
    "Importing a project"). A project not yet integrated gets no changes other than fixes that keep
    it publishable, and its integration is its next work (FR-017a);
  - "Decisions and how to find them": replace "A line from an imported project's history ends at
    that project's own records" with the `ORIGIN` trail, including the `not readable here` case;
  - "Imported projects": the copied decision records stay as history.

  Add the note that the source holds the only copy of the history (FR-010, FR-024)
- [X] T028 Run `bazel test //...` and `bazel build --config=lint //...`, and confirm
  `MODULE.bazel.lock` is unchanged
- [X] T029 Search the current-state documents for leftover history-import wording, for example
  `grep -niE 'with its history|bringing its history|imported histor|history rewrite'` over
  `README.md`, `AGENTS.md` and `.specify/memory/constitution.md`. Expect no hits (SC-006)
- [X] T030 Run the manual real-gitleaks check in quickstart.md "On the host", or list it in the
  pull request under "not verified" for the maintainer to run before the first real import
- [X] T031 Confirm that this `tasks.md` matches what was implemented, and fill in the pull request
  description per `.github/pull_request_template.md`

---

## Dependencies & Execution Order

- **Phase 1** (T001–T003): no dependencies, all [P].
- **Phase 2**: T004 depends on T001. T005 is independent of T004.
- **US1** (Phase 3) depends on Phase 2. **US2** builds on US1's script (T009, T010).
- **US3**:
  - its `tools/repo` part (T014, T016, T017, T019) depends only on T003, and can run in parallel
    with US1 and US2;
  - its `import.sh` part (T015, T018) depends on T010.
- **US4**:
  - its `tools/repo` part (T020, T021, T023, T025) depends on T016;
  - its `import.sh` part (T022, T024) depends on T018.
- **Phase 7** depends on all stories. T026 and T027 are [P].

Story order: US1 → US2 (both P1, sequential in `import.sh`) → US3 → US4. The `tools/repo` work of
US3 and US4 can proceed alongside US1 and US2.

## Parallel Example

```text
# After Phase 2, in parallel:
T006–T010   tools/import/import.sh and its US1 tests
T014, T016  tools/repo/check_projects.sh (ORIGIN part) and its fixture tests
T008        tools/import/tests/portability_test.sh
```

## Implementation Strategy

1. **MVP (US1 + US2)**: the script copies and commits safely, with scan and review. Both are P1:
   a copy without the scan must never be used on a real source.
2. **US3**: records and their check, so that the trail from blame works.
3. **US4**: the not-yet-integrated mark, which the first real import (Phase 3, heptapedal) needs
   before its pull request can pass CI.
4. **Polish**: the documentation catches up with the constitution, and the manual real-gitleaks
   check is done.

Every phase ends with `bazel test //...` green, so the pull request is consistent at each commit.
