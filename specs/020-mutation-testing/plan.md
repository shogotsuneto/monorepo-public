# Implementation Plan: Mutation testing for the Rust unit tests

**Branch**: `feature/020-mutation-testing` | **Date**: 2027-01-01 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/020-mutation-testing/spec.md`

## Summary

cargo-mutants, pinned in `.mise.toml`, lists the mutants (for a crate, or for the lines a branch
changed). A script of ours, `tools/mutants/mutants.sh`, tests each one with `bazel test` on the
mutated crate's test targets, puts the file back, and writes the report: text lists, and a
machine-readable `report.json` naming the commit measured, pasted into the pull request description
so that a later CI job can check it by sampling (R10). The tests that decide "done"
also judge the mutants, and Cargo never builds the crates ([research.md](research.md), R3).
Exclusions are committed: files in `.cargo/mutants.toml`, slow tests as the Bazel tag `no-mutants`.
Bazel tests check the script with fakes and the configuration. `AGENTS.md` and the README give the two
commands and the agent's rule to run the diff command on every change to an in-scope crate. Then the
baseline runs on every in-scope crate and is recorded, with one issue per project listing the missed
mutants. No mutant runs in `bazel test //...`, and nothing fails a pull request.

## Technical Context

**Language/Version**: Bash (compatible with macOS's 3.2), `jq`, `patch`; cargo-mutants 27.1.0 with
Rust 1.96.0 for the list only

**Primary Dependencies**: cargo-mutants (mise `cargo:` backend, R1–R2); Bazel, as for every test

**Storage**: N/A. Results go to `mutants.out/`, ignored by git.

**Testing**: `sh_test` with fakes for `bazel` and `cargo` (R7), under `bazel test //...`

**Target Platform**: the agent container (linux-arm64) and a person's host (Linux or macOS)

**Project Type**: repository tooling and documentation

**Performance Goals**: the diff command on a one-function change under 10 minutes (SC-002); measured
about 8–10 s for each mutant in hepta-server (R3)

**Constraints**: `bazel test //...` runs no mutants, and its added checks take under a second each
(SC-003); mutants run one at a time, in the work tree, which must be clean; no change to
`.github/workflows/`; no change to project code (one Bazel tag on `jfk_test` only)

**Scale/Scope**: 9 crates in scope, 1356 mutants listed (R8)

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- **I. Bazel is the source of truth**: passes. Each mutant is judged by `bazel test`. The result is
  still a report that does not decide "done" (R9).
- **II. One version rule**: passes. cargo-mutants is pinned once, in `.mise.toml`. No second build
  configuration exists to drift.
- **III. Projects self-contained**: passes. The tooling is under `tools/mutants/`. The only project
  change is a tag on one test target.
- **IV. Publishable by design**: passes. Nothing private is added. Reports hold only paths and code
  already public, and stay out of git.
- **V. Generated code is not committed**: passes. `mutants.out/` is ignored.
- **VI. Test first**: passes. The script's tests and the configuration check are written and seen to
  fail before the script and configuration exist (R7).

Re-checked after Phase 1: no change.

## Project Structure

### Documentation (this feature)

```text
specs/020-mutation-testing/
├── plan.md
├── research.md          # decisions R1–R10; the baseline table is added during implementation
├── data-model.md
├── quickstart.md
├── contracts/
│   └── commands.md      # the commands, the exclusions, the report and report.json, the exit status
└── tasks.md             # /speckit-tasks
```

### Source Code (repository root)

```text
.mise.toml                          # + "cargo:cargo-mutants" = "27.1.0"
.gitignore                          # + /mutants.out/
.cargo/mutants.toml                 # new: exclude_globs
tools/mutants/mutants.sh            # new: list, test with Bazel, restore, report (R4)
tools/mutants/BUILD.bazel           # new: mutants_test, portability_test, config_test
tools/mutants/tests/                # new: the tests and their fakes (R7)
projects/talknavi/crates/recognize/BUILD.bazel  # jfk_test: + tags = ["no-mutants"]
AGENTS.md                           # "Build and test": the agent's rule (R9)
README.md                           # "Common commands": the commands and reading the result
```

**Structure Decision**: repository tooling under `tools/`, as the constitution places it. The
project side has only the tag.

## Complexity Tracking

No violations.
