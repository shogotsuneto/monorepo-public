---

description: "Tasks for Draft Rule Files for the Import"
---

# Tasks: Draft Rule Files for the Import

**Input**: Design documents from `specs/008-import-rule-drafts/`

**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md),
[data-model.md](data-model.md), [contracts/import-cli.md](contracts/import-cli.md),
[quickstart.md](quickstart.md)

**Tests**: Required by constitution VI and FR-012. Each test case is written before the code it
checks and is seen to fail (`bazel test //tools/import:import_test` or `//tools/import:draft_test`;
note the failure). Every case asserts with `assert_no_leak` that no drafted or rule string appears
in the output of the draft or the import, or in the target's new commit (SC-003). The real-gitleaks
check and the deny-rule check are manual ([quickstart.md](quickstart.md)).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: the user story in spec.md the task serves

## Phase 1: Setup

**Purpose**: Pointers, the test target and the test helpers the stories build on.

- [X] T001 [P] Update the header comments of `tools/import/import.sh` and `tools/import/BUILD.bazel`
  to name specs/008-import-rule-drafts for the draft mode and several rule files, beside 005 and 007
  (FR-010)
- [X] T002 [P] In `tools/import/tests/lib.sh`: the fake gitleaks reports the matched token as
  `Secret` unless `--redact` is given (research R12); `run_import` keeps passing extra arguments
  (several `--rules`, `--draft-rules`); add `draft_dir` (a fresh directory outside the target) and
  `assert_mode FILE 600`. Existing `import_test` cases still pass
- [X] T003 Add `tools/import/tests/draft_test.sh` (sourcing `lib.sh`, no cases yet) and the
  `draft_test` `sh_test` target in `tools/import/BUILD.bazel`, same data as `import_test`; add the
  new file to the portability test's sources (glob already covers `tests/*.sh`: check)

---

## Phase 2: Foundational (blocking prerequisites)

**Purpose**: Several rule files and rule names with the file name, which both drafts and imports use.

**⚠️ CRITICAL**: No user story work can begin until this phase is complete.

### Tests first

- [X] T004 In `tools/import/tests/import_test.sh`: change every expectation naming `rule N` or
  `rule file line N` to `<base name> line N` (SC-005, FR-011); add cases: two rule files whose rules
  both match apply in the order given (a rule in the second file acting on the first file's result);
  a rule in the second file matching nothing is refused naming the second file's base name and line;
  a malformed line in the second file is named the same way; the same file given twice, and two
  files with the same base name in different directories, are refused naming the base name; each
  check of contracts/import-cli.md "Several rule files" runs across files (a string remaining after
  a later file's rule reintroduces it); `assert_no_leak`; refusals leave the target unchanged. See
  them fail

### Implementation

- [X] T005 In `tools/import/import.sh`: make `--rules` repeatable (usage text updated); check each
  file as in 007; refuse two files with the same base name; read the rules of all files into the
  temporary rule directory in file order, keeping `<base name> line N` as each rule's name, and use
  that name in every message (research R7). T004 passes

**Checkpoint**: an import takes several rule files; messages name `<file> line N`.

---

## Phase 3: User Story 1 - Draft the rules, correct a few lines, import (Priority: P1) 🎯 MVP

**Goal**: `--draft-rules <dir>` writes `secrets.tsv` and `rules.tsv`; an import with both unchanged
succeeds.

**Independent Test**: spec.md User Story 1.

### Tests first

- [X] T006 [US1] Add cases to `tools/import/tests/draft_test.sh` for the mode itself
  (contracts/import-cli.md "Draft mode", "Refusals, additions"): `--draft-rules` with `--reviewed` is
  a usage error (exit 2); the same preconditions as an import; without `perl` refused naming the
  tool; the directory a symlink, inside the checkout, or holding `secrets*.tsv` or `rules*.tsv` is
  refused before anything is written, the existing files unchanged; a missing directory is created
  with mode 700; scan findings and `names-source` files do not stop it; the review list is printed;
  no prompt is shown; the target is unchanged (`assert_target_unchanged`); exit 0; a source with
  nothing to draft prints `Nothing to draft (no file was written).` and writes no file. See them fail
- [X] T007 [US1] Add cases to `tools/import/tests/draft_test.sh` for the files (data-model.md "Secret
  file", "Non-secret file"; research R2–R4, R6, R9, R11): a secret found in two files gives one rule
  in `secrets.tsv`, value `REDACTED`, after one comment per finding (`# <path>:<line> <rule>`),
  mode 600; no secret file without a finding; a private source given as a URL whose https form
  (with `.git` in one file, without in another) and bare form occur gives one rule per form that
  occurs, longest first, with this repository's URL (`.git` kept; bare value for the bare form),
  after `# location (<form>): <paths>`; a public source and a bare-path private source give no
  location rule; a `credentials?` and a `personal-data?` file are excluded in force by source path
  after `# <reason>`; a given `--rules` file named `rules.tsv` makes the draft `rules-2.tsv`, and the
  draft covers only what remains after it; a secret in a binary file is drafted, and the import
  then leaves the file out (spec Edge Cases); a file whose path holds the bare location form is
  shown in the draft block under its rewritten path (FR-005); the output block lists each drafted line by file, line,
  kind and what it covers, ending with `Import with: --rules <dir>/secrets.tsv --rules
  <dir>/rules.tsv`; then the import with both files unchanged (answering `yes`) succeeds with a
  clean scan, `ORIGIN` lists the replaced and excluded files, and `assert_no_leak` holds for the
  secret, every location form and the single names in both runs. See them fail
- [X] T008 [US1] Add a case to `tools/import/tests/import_test.sh`: the refusal on scan findings
  ends with "Draft rules with --draft-rules <dir>, or replace or exclude them with --rules."
  (FR-009). See it fail

### Implementation

- [X] T009 [US1] In `tools/import/import.sh`: parse `--draft-rules` (usage text, the usage error with
  `--reviewed`); at step 1 check the directory (research R9); require `perl` in draft mode; in draft
  mode do not stop on scan findings or `names-source`, run the scan of the result without
  `--redact` into the temporary directory created under `umask 077`, and after the review list go
  to the drafting step instead of the prompt (research R1, R2). Change the scan-finding refusal text
  (T008)
- [X] T010 [US1] In `tools/import/import.sh`, the drafting step: one perl process (core `JSON::PP`)
  reads the unredacted report and the staged copy and writes `secrets.tsv` and `rules.tsv` under
  `umask 077`, in the order of data-model.md, simulating the import's order (secret rules longest
  first, then location forms longest first) so that every drafted rule matches (research R3, FR-003);
  location forms and values from a constant next to a pointer comment to research R4; marker
  exclusions (research R6); numbered names (R9); no string passes through a shell variable, an
  argument or the output. Print the draft block with paths after the simulation (research R11). T006, T007 pass

**Checkpoint**: the draft → import flow works for secrets, the location and marked files (SC-001).

---

## Phase 4: User Story 2 - Several rule files: a rule matching only inside excluded entries (Priority: P1)

**Goal**: accepting a drafted exclusion never requires editing the secret file (FR-008, SC-002).
Repeatable `--rules` and its messages are in Phase 2.

**Independent Test**: spec.md User Story 2, scenario 3.

### Tests first

- [X] T011 [US2] Add cases to `tools/import/tests/import_test.sh`: a replace rule whose string occurs
  only in a file an exclude rule leaves out is accepted, and that file is recorded as `excluded:`
  only, not `replaced:`; the same for a string occurring only in the excluded entry's path; a rule
  that matches nowhere, excluded entries included, is still refused (spec Assumptions);
  `assert_no_leak`. Add to `tools/import/tests/draft_test.sh`: a secret in a file the draft also
  excludes (a `credentials?` file) is still drafted, and the import with both drafts unchanged
  succeeds (spec Edge Cases). See them fail

### Implementation

- [X] T012 [US2] In `tools/import/import.sh`: when a replace rule matches nothing in the copy, search
  the entries left out by exclude rules (paths, and blob contents from the bare clone) before
  refusing; record such entries as excluded only (research R8). T011 passes

**Checkpoint**: drafted exclusions can be kept or deleted without touching `secrets.tsv`.

---

## Phase 5: User Story 3 - What the draft cannot settle (Priority: P2)

**Goal**: single names and findings that cannot be rules are left to the agent or person, visibly.

**Independent Test**: spec.md User Story 3. (Scenario 3, marker exclusions, is covered by T007.)

### Tests first

- [X] T013 [US3] Add cases to `tools/import/tests/draft_test.sh`: a private source whose owner name
  occurs alone in `LICENSE` gives `# a single name of the source occurs in: LICENSE` and no rule; a
  name contained in this repository's URL is not noted (research R5); a finding of two bytes, one
  holding a newline, and one occurring inside `REDACTED` each give an exclusion of its file after
  `# a scan finding that cannot be a rule: <path>:<line> <rule>`, and no rule in `secrets.tsv`; the
  output lists them as `exclude` and `note`; `assert_no_leak` for the names and the findings. See
  them fail

### Implementation

- [X] T014 [US3] In the drafting step of `tools/import/import.sh`: after the simulation, note the
  files where a single name of the private location still occurs as a whole word, leaving out names
  in this repository's URL (research R5); exclude the files of findings that cannot be rules
  (research R2, R6). T013 passes. Done: this code was written with T010; T013 was seen to
  fail with it disabled

**Checkpoint**: every story is complete and checked.

---

## Phase 6: Polish & Cross-Cutting Concerns

- [X] T015 [P] In `.claude/settings.json`, add the deny rules `Read(//**/secrets*.tsv)` and
  `Edit(//**/secrets*.tsv)` next to the existing one (FR-009a, research R10)
- [X] T016 [P] Update `README.md` "Importing a project": the draft mode, the two files and their
  roles, the order draft → correct → import, the final import run by the person in their own
  terminal from one line an agent may prepare (secret file first), several `--rules`, with a pointer
  to specs/008-import-rule-drafts/contracts/import-cli.md (FR-009)
- [X] T017 [P] Update `AGENTS.md`: agents never open, print or edit a draft secret file
  (`secrets*.tsv`) by any means; agents never pass `--reviewed` or answer the import's prompt for the
  person; the import's final run is the person's (FR-009)
- [X] T018 Run `bazel test //tools/import/...` (the portability test included) and fix any bash 4 or
  GNU-only construct the changes introduced
- [X] T019 Write the manual block in `quickstart.md` "Manual, with the real gitleaks" (the scenario
  described there, ok/FAIL per check, `KEEP=1` keeps the temporary directory) and run it as written
  in the agent container with the pinned gitleaks; fix until `All checks passed.`
- [X] T020 Run `bazel test //...` and `bazel build --config=lint //...`; confirm tasks.md matches what
  was implemented
- [X] T021 Manual checks on the host by the maintainer: the T019 block, and the deny-rule check
  (quickstart.md "Manual: the deny rule"); record the results in the pull request

---

## Dependencies & Execution Order

- **Setup (T001–T003)**: no dependencies; T003 after T002 (the test file sources the helpers).
- **Foundational (T004–T005)**: after Setup; blocks all stories (the draft names its files in rule
  names, and its import takes two files).
- **US1 (T006–T010)**: after Phase 2. MVP. T009 before T010.
- **US2 (T011–T012)**: after Phase 2 for the import cases; its draft case after US1.
- **US3 (T013–T014)**: after US1 (extends the drafting step).
- **Polish (T015–T021)**: T015–T017 in parallel, any time after Phase 2; T018–T020 after all
  stories; T021 after T019 is pushed.

All `import.sh` tasks touch one file, so they run in sequence; cases in one test file likewise.

## Parallel Example

```text
T001 (header comments)  ‖  T002 (test helpers)
T015 (settings)  ‖  T016 (README)  ‖  T017 (AGENTS.md)  ‖  story work in tools/import
```

## Implementation Strategy

1. Setup and Foundational: several rule files and their names.
2. US1: the draft for secrets, the location and marked files: enough for heptapedal's import.
3. US2: exclusions that leave a secret rule matching nothing.
4. US3: notes and findings that cannot be rules.
5. Polish: settings, documents, the manual block, the full test run.

Each story ends with its tests passing; stop and fix before moving on.
