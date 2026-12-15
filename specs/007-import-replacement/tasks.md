---

description: "Tasks for Import-Side Replacement and Exclusion"
---

# Tasks: Import-Side Replacement and Exclusion

**Input**: Design documents from `specs/007-import-replacement/`

**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md),
[data-model.md](data-model.md), [contracts/import-cli.md](contracts/import-cli.md),
[contracts/origin-record.md](contracts/origin-record.md), [quickstart.md](quickstart.md)

**Tests**: Required by constitution VI and FR-017. Each test case is written before the code it
checks and is seen to fail (run `bazel test //tools/import:import_test` or
`//tools/repo:projects_check_test` and note the failure). Every case with rules asserts, with the
leak helper (T002), that no rule string appears in the target's new commit, `ORIGIN`, the message or
the output (SC-002). The real-gitleaks check is manual ([quickstart.md](quickstart.md), "Manual").

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: the user story in spec.md the task serves

## Phase 1: Setup

**Purpose**: The amended principle, pointers and helpers the stories build on.

- [X] T001 [P] Update the header comments of `tools/import/import.sh`, `tools/import/BUILD.bazel`
  and `tools/repo/check_projects.sh` to name specs/007-import-replacement beside
  specs/005-import-procedure, for the rule file, the record keys and the exclusions (FR-015)
- [X] T002 [P] Add to `tools/import/tests/lib.sh`: `write_rules FILE LINES...` (writes a rule file
  with TAB-separated fields, outside the target, per contracts/import-cli.md "Rule file");
  `assert_no_leak STRING...` (fails if any string appears in the target's `git log -1 -p
  --format=%B` including paths, in `projects/*/ORIGIN`, or in the captured stdout and stderr of the
  last `run_import`); `run_import` passes extra arguments such as `--rules` through
- [X] T003 [P] Amend `.specify/memory/constitution.md`: principle IV's first bullet per research R8;
  version 2.1.0, Last Amended date; Sync Impact Report (2.0.0 → 2.1.0, MINOR, IV expanded,
  follow-ups: README, AGENTS.md, tools/import, tools/repo)

---

## Phase 2: Foundational (blocking prerequisites)

**Purpose**: The option, the rule file, and the record of differences, which every story uses.

**⚠️ CRITICAL**: No user story work can begin until this phase is complete.

### Tests first

- [X] T004 Add cases to `tools/import/tests/import_test.sh` for the rule file (contracts/import-cli.md
  "Rule file" and "Refusals"; data-model.md "Rules"): missing file; a symlink; a file inside the
  target work tree; a malformed line (wrong keyword, wrong field count) named by its line number;
  comments and empty lines ignored; `--rules` with a replace rule and no `perl` on `PATH` refused at
  step 2; each refusal leaves the target unchanged (`assert_target_unchanged`). See them fail

### Implementation

- [X] T005 In `tools/import/import.sh`: parse `--rules` (usage text and header updated); at step 1
  refuse a missing, symlinked or in-tree rule file (directory compared with `$top` by `pwd -P`); at
  step 2 check `perl` only when a replace rule is present; read the rules into a temporary directory
  under `$tmp` (one file per kind, line numbers kept) and validate their format, naming lines by
  number only (research R1). T004 passes
- [X] T006 In `tools/import/import.sh`, step 7: when the difference lists are non-empty, append
  `replaced:`, `renamed:`, `excluded:` lines to `ORIGIN` (grouped, sorted, contracts/origin-record.md)
  and the sentence of research R6 to the commit message; with empty lists, write both exactly as
  today. Keep the existing private-location guard over `ORIGIN` and the message (it now also covers
  the listed paths)

**Checkpoint**: `--rules` is parsed and refused correctly; the record can carry differences.

---

## Phase 3: User Story 1 - Replace a review concern in the copy (Priority: P1) 🎯 MVP

**Goal**: replace rules change text-file contents before the scan; the summary and record show it.

**Independent Test**: spec.md User Story 1.

### Tests first

- [X] T007 [US1] Add cases to `tools/import/tests/import_test.sh`: a rule whose string is in two text
  files replaces every occurrence, preserving a missing final newline and CRLF endings byte for
  byte; the file list shows `[replaced N]` per file; the whole `ORIGIN` equals the expected text
  (the four keys and the two `replaced:` lines, nothing else: FR-011); the message has the research
  R6 sentence; a rule whose string equals the project name produces the warning of
  contracts/import-cli.md "Output"; rules apply in file order; a rule matching nothing, a string shorter
  than 3 bytes, and a value containing its own string are refused by `rule N`
  (data-model.md "Rules", replace.string and replace.value); a string remaining after all rules
  (reintroduced by a later rule) is refused; a private source whose README names its location,
  with a rule replacing it, has no `names-source` marker; declining leaves the target unchanged;
  `assert_no_leak` on every case with rules. See them fail

### Implementation

- [X] T008 [US1] In `tools/import/import.sh`, between staging and the private-location matching:
  apply replace rules to every staged text file with `perl` in byte mode (literal strings read from
  the rule files under `$tmp`, never from the command line), counting replacements per file and per
  rule (research R3 steps 2–3, R4); refuse rules with zero matches, invalid rules, and strings
  remaining in the result; warn when a rule's string equals `--name`; mark replaced files
  `replaced N` in `markers_of`; fill the `replaced` list for T006. T007 passes

**Checkpoint**: the heptapedal location case works for file contents.

---

## Phase 4: User Story 2 - Replace a secret-scan finding in the copy (Priority: P1)

**Goal**: the scan judges the result; findings the rules removed are reported, without values.

**Independent Test**: spec.md User Story 2.

### Tests first

- [X] T009 [US2] Add cases to `tools/import/tests/import_test.sh` with the fake gitleaks
  (`FAKE-SECRET`): without rules the import stops; with a rule replacing the secret it continues, the
  summary lists `file:line rule` under "Scan findings in the unchanged copy, removed by the rules",
  and the result's scan is clean; a rule removing only part of the secret still stops the import;
  gitleaks runs twice only when the copy differs and once otherwise (`gitleaks.log`); no prompt text
  mentions rotation; `assert_no_leak`. See them fail

### Implementation

- [X] T010 [US2] In `tools/import/import.sh`: when the copy differs from the source, stage the
  unchanged copy separately (including entries later excluded that are files), scan it with the same
  hardened flags, and keep only `file:line rule` lines with paths mapped through the rules (research
  R3 step 4, R7); print them in the summary; the decisive scan stays the one on the result. T009
  passes

**Checkpoint**: secrets can be replaced in the copy.

---

## Phase 5: User Story 3 - Leave out what cannot be published (Priority: P1)

**Goal**: exclude rules and the former stoppers leave entries out, listed and recorded.

**Independent Test**: spec.md User Story 3.

### Tests first

- [X] T011 [US3] Change the four 005 refusal cases in `tools/import/tests/import_test.sh` ("A submodule
  at the commit is refused, listed", "A Git LFS pointer at the commit is refused, listed", the two
  escaping-symlink cases, "A top-level ORIGIN in the source is refused") to assert exclusion: the
  import continues, the entry is absent, "Left out" lists it with its reason, `ORIGIN` lists it as
  `excluded:`. Add: an exclude rule leaves the file out (data-model.md "Rules", exclude.path); an
  exclude rule naming a symlink, and one naming a submodule, are accepted and recorded; an exclude
  path that does not exist, or names a directory, is refused by `rule N`; excluding every
  file is refused; a scan finding in an excluded file is listed as removed. See them fail

### Implementation

- [X] T012 [US3] In `tools/import/import.sh`, steps 4–5: turn the refusals for submodules, LFS
  pointers, escaping symlinks and a top-level `ORIGIN` into exclusions with reasons; apply exclude
  rules on source paths, to any entry that is not a directory; refuse a missing or directory
  exclude path and an empty result; print the
  "Left out" block (contracts/import-cli.md "Output"); fill the `excluded` list for T006 (research
  R2). T011 passes

**Checkpoint**: every concern without a string can be handled on the import side.

---

## Phase 6: User Story 4 - Strings in names and binary files (Priority: P2)

**Goal**: paths and link targets are rewritten; binary matches are left out.

**Independent Test**: spec.md User Story 4.

### Tests first

- [X] T013 [US4] Add cases to `tools/import/tests/import_test.sh`: a path containing a rule's string
  is copied under the rewritten path, a reference to it in another text file rewritten too, listed
  `[renamed]` and recorded as `renamed:` by its new path; a file both renamed and replaced appears
  under both keys; two paths colliding after rules get `~2` for the later one in source path order
  (and `~3` for a third), before the extension; a rewritten path equal to a file copied under its
  own name, to a directory of the copy, or to the top-level `ORIGIN` gets the suffix while the other
  keeps its name; an excluded entry whose recorded name equals a copied file is recorded with `~2`,
  and the import's `ORIGIN` passes `check_projects.sh`; a rewritten path with an empty component,
  `..` or a leading `/` is refused by `rule N`; a symlink target
  containing the string is rewritten and recorded as `replaced:`; a rewritten target that leaves the
  project is excluded; a binary file containing the string is excluded with the reason "binary,
  matches rule N"; an excluded path is shown and recorded with the rules applied; a path containing
  a newline is refused with `\n` shown; `assert_no_leak` on paths too. See them fail

### Implementation

- [X] T014 [US4] In `tools/import/import.sh`, the tree walk: rewrite each path and symlink target with
  the replace rules in bash (quoted patterns, rebuilt around each occurrence: research R4), refuse an invalid rewritten path, assign
  free names in two passes with the `~N` suffix (research R2, "Taken names"; also for recorded
  excluded names), re-run `link_escapes` on rewritten targets, exclude binary files whose
  content contains a string (the `binary` test of `markers_of`), refuse paths with a newline, and
  fill the `renamed` and `excluded` lists (research R2, R3). T013 passes

**Checkpoint**: no rule string survives anywhere in the copy.

---

## Phase 7: User Story 5 - Readers can tell the copy is not the source verbatim (Priority: P2)

**Goal**: the record check validates the new keys; imports without differences are unchanged.

**Independent Test**: spec.md User Story 5.

### Tests first

- [X] T015 [P] [US5] Add cases to `tools/repo/projects_check_test.sh` (contracts/origin-record.md
  "Check"): a valid record with all three keys passes; each key in a created-here record fails; an
  empty value, a value repeated within its key, a path outside the project and `replaced:`/`renamed:`
  naming `ORIGIN` each fail, naming the project; a `replaced:` path removed and an `excluded:` path
  added after the import pass; `source`, `commit`,
  `imported`, `history` still may not repeat. See them fail
- [X] T016 [P] [US5] Add a case to `tools/import/tests/import_test.sh`: an import without `--rules`
  of a source 005 accepted produces the same `ORIGIN` (no new key), message and output as before
  (compare with the expected texts of the 005 contracts); the imported record passes
  `check_projects.sh`

### Implementation

- [X] T017 [US5] In `tools/repo/check_projects.sh`: accept repeatable `replaced`, `renamed`,
  `excluded` keys in an imported record and apply the checks of contracts/origin-record.md (format
  only; the paths are not compared with the project's files). T015 and T016 pass

**Checkpoint**: every story is complete and checked.

---

## Phase 8: Polish & Cross-Cutting Concerns

- [X] T018 [P] Update `README.md` "Importing a project": `[--rules <file>]` in the command, the rule
  file in brief with a pointer to specs/007-import-replacement/contracts/import-cli.md, the finding
  bullet (replace or exclude in the copy; drop "remove the material in the source" and "always
  matches one source commit"), submodules and LFS pointers left out and recorded, the `ORIGIN` bullet
  naming the three keys (FR-014)
- [X] T019 [P] Update `AGENTS.md` "Decisions and how to find them": a line in a file listed as
  `replaced` or `renamed` in `ORIGIN` continues in the source at the recorded commit, where it may
  differ by the replaced strings or name; an `excluded` file is not here (FR-014)
- [X] T020 Run `tools/import/tests/portability_test.sh` through `bazel test //tools/import/...`
  and fix any bash 4 or GNU-only construct the changes introduced
- [X] T021 Run `bazel test //...` and `bazel build --config=lint //...`; confirm tasks.md matches
  what was implemented
- [X] T022 Manual check on the host with the real gitleaks: quickstart.md "Manual" holds one block
  to paste in a terminal at the root of a checkout, which runs the scenario in a temporary directory
  and prints ok/FAIL per check; the maintainer runs it and the result is recorded in the pull
  request

---

## Dependencies & Execution Order

- **Setup (T001–T003)**: no dependencies. T003 (constitution) comes first so that every commit on
  the branch matches the principle it implements (analysis I1).
- **Foundational (T004–T006)**: after T002; blocks all stories.
- **US1 (T007–T008)**: after Phase 2. MVP.
- **US2 (T009–T010)**: after US1 (needs replacement to remove a finding).
- **US3 (T011–T012)**: after Phase 2; independent of US1/US2 (exclusions need no replace rule), but
  edits the same file: run after US1 to avoid conflicts.
- **US4 (T013–T014)**: after US1 (uses the replace rules) and US3 (binary matches are exclusions).
- **US5 (T015–T017)**: T015 and T017 after Phase 2 only (different file); T016 after US3 (the 005
  baseline must reflect the changed refusals).
- **Polish (T018–T022)**: after all stories; T018 and T019 in parallel.

All `import.sh` tasks touch one file, so they run in sequence; tests in `import_test.sh` likewise.

## Parallel Example

```text
T001 (header comments)  ‖  T002 (test helpers)  ‖  T003 (constitution)
T015 (check tests, tools/repo)  ‖  any import.sh story work
T018 (README)  ‖  T019 (AGENTS.md)
```

## Implementation Strategy

1. Setup and Foundational: the amended principle, the option and the record.
2. US1: content replacement — enough for heptapedal's location in text files.
3. US2, US3: secrets and exclusions — everything else that the import may meet.
4. US4: names and binaries.
5. US5 and Polish: the check, the documents, the full test run.

Each story ends with its tests passing; stop and fix before moving on.
