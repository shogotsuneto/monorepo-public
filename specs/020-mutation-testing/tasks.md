# Tasks: Mutation testing for the Rust unit tests

**Input**: Design documents from `specs/020-mutation-testing/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/commands.md, quickstart.md

**Tests**: required by the constitution (VI. Test first): each test task is written and seen failing
before the change it checks.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies)
- **[Story]**: Which user story this task belongs to (US1, US2, US3)

## Phase 1: Setup

- [ ] T001 Pin `"cargo:cargo-mutants" = "27.1.0"` with a comment in `.mise.toml` (research R2), run `mise install`, and check `cargo mutants --version` prints `cargo-mutants 27.1.0`
- [ ] T002 [P] Add `/mutants.out/` with a comment to `.gitignore` (contracts/commands.md "Report")
- [ ] T003 Create `tools/mutants/BUILD.bazel` with the header comment (what the tests check, and that `bazel` and `cargo` are fakes in them, research R7), and `tools/mutants/tests/lib.sh` with the test helpers: a throwaway git repository with one crate directory, fakes for `cargo` (answers `mutants --version` and `mutants --list --json --diff` from a canned list) and `bazel` (answers `query` with canned targets, and `test` with an exit status chosen by the mutated file's content), `begin_case`, `fail`, `finish` as in `tools/agent/tests/lib.sh`

## Phase 2: Foundational

- [ ] T004 Write `tools/mutants/tests/config_test.sh` and add `config_test` to `tools/mutants/BUILD.bazel` (research R7). Its input is the members' sources across packages with their own BUILD files, which `data` cannot declare: like `//tools/repo:repo_spec_refs_test`, it finds the checkout root by following `//:MODULE.bazel` and has `tags = ["local", "external"]`, with a comment citing `specs/001-decision-records/research.md` (R4). It checks: every workspace member under `projects/` is either covered by `exclude_globs` in `.cargo/mutants.toml` or has a `#[test]` under its directory; every directory named in `exclude_globs` exists; `.mise.toml` pins `cargo:cargo-mutants`; `.gitignore` ignores `mutants.out`. Run it and see it fail on the exclusions (the pin and the ignore rule of T001–T002 are configuration lines and already pass)
- [ ] T005 Create `.cargo/mutants.toml` with `exclude_globs` and a comment for each entry: heptapedal `app`, `cli`, `frontend`, `smoke`; talknavi `shell`, `ui`; `tools/**`; `projects/talknavi/crates/capture/src/macos.rs` (research R5). Run `config_test`: it passes
- [ ] T006 Add `tags = ["no-mutants"]` with a comment pointing to `specs/020-mutation-testing/research.md` (R5) to `jfk_test` in `projects/talknavi/crates/recognize/BUILD.bazel`

**Checkpoint**: the tool is installed, the scope is committed and checked.

## Phase 3: User Story 1 — see where a crate's tests are missing (P1) 🎯 MVP

**Goal**: `tools/mutants/mutants.sh -p <crate>` tests every mutant of the crate with `bazel test`,
puts every file back, and writes the report.

**Independent Test**: `bazel test //tools/mutants/...`; quickstart steps 3–5.

- [ ] T007 [P] [US1] Write `tools/mutants/tests/mutants_test.sh` and add `mutants_test` (`sh_test`, data `mutants.sh`) to `tools/mutants/BUILD.bazel`, with these cases (contracts/commands.md "What decides each outcome", research R4): Bazel exit 0 → missed, 1 → unviable, 3 → caught, 3 with `TIMEOUT` in its output → timeout, any other status → the run stops with Bazel's output and a non-zero status; the mutated file has its original bytes after each mutant; after SIGINT or SIGTERM during a mutant, the file is back and the status is non-zero; uncommitted changes to tracked files, or a file holding `~ changed by cargo-mutants ~`, stop the run before any file changes, naming the file; a failing baseline stops the run before any mutant; targets tagged `no-mutants` are not passed to `bazel test`; `-p` is passed to cargo-mutants. Run it and see it fail
- [ ] T008 [P] [US1] Write `tools/mutants/tests/portability_test.sh` and add `portability_test` to `tools/mutants/BUILD.bazel`: no Bash 4 features in `mutants.sh` and the tests, and no non-ASCII character right after an unbraced variable, as `tools/agent/tests/portability_test.sh` checks (research R4). Run it and see it fail
- [ ] T009 [US1] Add report cases to `tools/mutants/tests/mutants_test.sh` (data-model.md Mutation report; contracts/commands.md "Report" and "`report.json`, version 1"): `mutants.out/{caught,missed,timeout,unviable}.txt` hold one name per line; the last line printed is `N mutants tested in Ts: C caught, M missed, X timeout, U unviable`; `report.json` has `version` 1, `tool`, `commit` equal to `HEAD`, `base` null, `scope` `-p <crate>`, and every mutant with its outcome in the tool's order; `report.md` holds the summary, the missed and timed-out names and the JSON inside `<details>` after `<!-- mutants-report v1 -->`; a second run replaces `mutants.out/`; exit status 0 when mutants were missed. Run it and see it fail
- [ ] T010 [US1] Write `tools/mutants/mutants.sh` (research R4; contracts/commands.md), with a comment on each block's role: the checks before starting; listing the mutants with `cargo mutants --list --json --diff`; finding each crate's test targets with `bazel query 'tests(//<dir>/...) except attr(tags, "no-mutants", tests(//<dir>/...))'`; the baseline and its timeout (five times the baseline, at least 20 s); for each mutant, apply with `patch`, `bazel test --test_timeout=<t>`, restore, classify; the trap that restores on SIGINT and SIGTERM; the report files. Header comment pointing to `specs/020-mutation-testing/research.md`
- [ ] T011 [US1] Run `bazel test //tools/mutants/...`: `mutants_test`, `portability_test` and `config_test` pass
- [ ] T012 [US1] Quickstart steps 3–5 in the container on talknavi-capture: the summary, no entry in `macos.rs`, one caught mutant checked by hand, Ctrl-C leaves `git status` clean. Record the time in research.md "Baseline"

**Checkpoint**: a crate can be mutation-tested with Bazel.

## Phase 4: User Story 2 — run it only on what a change touched (P2)

**Goal**: `tools/mutants/mutants.sh --diff origin/main...` tests only the mutants on the changed lines,
across the crates the diff touches.

**Independent Test**: `bazel test //tools/mutants:mutants_test`; quickstart step 6.

- [ ] T013 [US2] Add diff cases to `tools/mutants/tests/mutants_test.sh`: `--diff <range>` writes `git diff <range>` to a file and passes it to cargo-mutants as `--in-diff`; mutants of two crates are tested each against its own crate's targets; `report.json` has `base` equal to the merge base and `scope` `--diff <range>`; a list with no mutants gives `0 mutants tested …`, a report with an empty `mutants`, and status 0. Run it and see it fail
- [ ] T014 [US2] Add `--diff <range>` to `tools/mutants/mutants.sh`, and run `bazel test //tools/mutants/...`
- [ ] T015 [US2] Quickstart step 6 in the container: a scratch branch that changes one comparison in `projects/talknavi/crates/core/src/`; only its mutants are tested, in under 10 minutes (SC-002); the names in `report.json` equal `cargo mutants --list --in-diff` on the same diff (SC-006); on this feature's branch the command reports 0 mutants. Record the time in research.md "Baseline". Delete the scratch branch

**Checkpoint**: the everyday diff run works and its report can be checked later.

## Phase 5: User Story 3 — know it is a report, not a gate (P3)

**Goal**: the rules say when to run it, how to read it, and that it does not decide "done".

**Independent Test**: reading `AGENTS.md` and `README.md` against spec SC-004; `bazel test //...`.

- [ ] T016 [P] [US3] In `AGENTS.md` "Build and test", add the agent's rule (spec FR-008, FR-010; research R9): on every change that touches an in-scope crate, commit, then run `tools/mutants/mutants.sh --diff origin/main...` after the Bazel checks; report the summary and the missed mutants in the conversation; paste `mutants.out/report.md` under "Verified" in the pull request; add no tests for missed mutants until the person decides; the result does not decide "done"; do not edit files while it runs; a mutant in macOS-only code is "not built here"
- [ ] T017 [P] [US3] In `README.md` "Common commands", add the two commands with a line each, and a short paragraph on reading the result (the four outcomes, `mutants.out/`, exclusions in `.cargo/mutants.toml` and the `no-mutants` tag), pointing to `AGENTS.md` for when to run it
- [ ] T018 [US3] Run `bazel test //...` and `bazel build --config=lint //...`: both pass, and no mutant runs (SC-003)

## Phase 6: Polish

- [ ] T019 Baseline (spec FR-009, research R8): run `tools/mutants/mutants.sh -p <crate>` for each in-scope crate (hepta-agent-auth, hepta-core, hepta-jwks, hepta-server, talknavi-app, talknavi-capture, talknavi-core, talknavi-recognize, talknavi-view); add the "Baseline" table to research.md with each crate's counts and time, the date and the commit
- [ ] T020 Open the issues `Mutation testing baseline: heptapedal` and `Mutation testing baseline: talknavi` in this repository, each with the missed mutants grouped by crate as `file:line: change`, the commit measured, and the count of entries left out as not built on Linux (data-model.md Baseline issue); a project with no missed mutants gets no issue (SC-005)
- [ ] T021 Read `AGENTS.md`, `README.md` and `.cargo/mutants.toml` once more against contracts/commands.md, and tasks.md against what was implemented
- [ ] T022 Run `bazel test //...` with the changes staged

The CI job that checks reports by sampling is a later spec (spec Clarifications; research R10), not
a task here.

## Dependencies

- T001 before T012, T015, T019 (the tool is needed for real runs); T003 before T004, T007, T008.
- T004 before T005 (test first); T005 and T006 before T012 (the scope must be in place for a real run).
- US1 (T007–T012) before US2: `--diff` extends the script.
- US3 can be written once US2's commands are fixed (after T014).
- T019 after T014 (the baseline uses the final script); T020 after T019.

## Parallel Examples

- T002 while T001 installs.
- T007 and T008 (different test files).
- T016 and T017 (different documents).

## Implementation Strategy

US1 alone is usable: a person or the agent can mutation-test a crate with Bazel. US2 makes it cheap
enough for every change, and US3 writes the rule that makes the agent do it. All three, the baseline
and its issues go in one pull request.
