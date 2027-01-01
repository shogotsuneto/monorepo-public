# Implementation Plan: Mutation testing for the Rust unit tests

**Branch**: `feature/020-mutation-testing` | **Date**: 2027-01-01 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/020-mutation-testing/spec.md`

## Summary

Pin cargo-mutants in `.mise.toml` and commit its configuration (`.cargo/mutants.toml`). The
configuration holds the excluded crates, the two Bazel-only tests to skip, a Cargo profile that
optimises the speech arithmetic crates as Bazel does, and "run only the mutated crate's tests". Add a
Bazel test that keeps the configuration in step with the workspace and `MODULE.bazel`. Document two
commands (whole crate, branch diff) and the agent's rule to run the diff command on every change to
an in-scope crate. Then run the baseline on every in-scope crate, record it, and open one issue per
project listing the missed mutants. Nothing of this runs in `bazel test //...` or fails a pull
request ([research.md](research.md), R3).

## Technical Context

**Language/Version**: Rust 1.96.0 (Cargo, from `.mise.toml`); Bash for the check

**Primary Dependencies**: cargo-mutants 27.1.0 (mise `cargo:` backend, R1–R2)

**Storage**: N/A. Results go to `mutants.out/`, ignored by git.

**Testing**: `bazel test //...`, including the new `//tools/repo:mutants_config_test` (R7)

**Target Platform**: the agent container (linux-arm64) and a person's host (Linux or macOS)

**Project Type**: repository tooling and documentation

**Performance Goals**: the diff command on a one-function change under 10 minutes (SC-002). The
trial ran a whole small crate (43 mutants) in 39 s (R6).

**Constraints**: no change to `bazel test //...` beyond one sub-second check; no change to
`.github/workflows/`; no change to project code. The two tests that run only under Bazel are skipped
by name, not modified (R4).

**Scale/Scope**: 9 crates in scope, 1356 mutants in all (R6)

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- **I. Bazel is the source of truth**: passes. Mutation testing runs through Cargo as a report only.
  It is not a completion criterion, and `AGENTS.md` says so (R3, R9). The only new thing in Bazel is
  a check on configuration files.
- **II. One version rule**: passes. The tool is pinned once, in `.mise.toml`. The optimised crate
  list is written in both `MODULE.bazel` and `Cargo.toml`, and the new check keeps the two equal (R7).
- **III. Projects self-contained**: passes. The configuration is at the root, with the other
  repository-wide tooling. No project depends on another.
- **IV. Publishable by design**: passes. Nothing private is added. Reports hold only paths and code
  already public, and stay out of git.
- **V. Generated code is not committed**: passes. `mutants.out*/` is ignored.
- **VI. Test first**: passes. `mutants_config_test` is written and seen to fail before the
  configuration exists (R7).

Re-checked after Phase 1: no change.

## Project Structure

### Documentation (this feature)

```text
specs/020-mutation-testing/
├── plan.md
├── research.md          # decisions R1–R9; the baseline table is added during implementation
├── data-model.md
├── quickstart.md
├── contracts/
│   └── commands.md      # the two commands, the configuration keys, the report
└── tasks.md             # /speckit-tasks
```

### Source Code (repository root)

```text
.mise.toml                      # + "cargo:cargo-mutants" = "27.1.0"
.gitignore                      # + /mutants.out*/
.cargo/mutants.toml             # new: exclusions, skipped tests, profile, test_workspace = false
Cargo.toml                      # + [profile.mutants] and its ten package overrides
tools/repo/mutants_config_test.sh  # new check (R7)
tools/repo/BUILD.bazel          # + mutants_config_test
AGENTS.md                       # "Build and test": the agent's rule (R9)
README.md                       # "Common commands": the two commands and reading the result
```

**Structure Decision**: root-level tooling only, as the constitution places it; no project files
change.

## Complexity Tracking

No violations.
