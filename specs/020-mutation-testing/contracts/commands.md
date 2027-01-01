# Contract: commands and configuration

## Commands

Run from the repository root, after `mise install`.

| Purpose | Command |
|---|---|
| A whole crate | `cargo mutants -p <crate> -j 4` |
| Only what the branch changed | `git diff origin/main... > /tmp/changes.diff && cargo mutants --in-diff /tmp/changes.diff -j 4` |
| List the mutants without running them | `cargo mutants --list -p <crate>` |

`<crate>` is a package name from the crate's `Cargo.toml`, for example `talknavi-core`.

Exit status is the tool's: 0 when nothing is missed, non-zero when a mutant is missed or times out.
The agent reports the result either way. Nothing treats a non-zero status as a failed change (spec
FR-005).

## Configuration: `.cargo/mutants.toml`

| Key | Value | Why |
|---|---|---|
| `exclude_globs` | out-of-scope crate directories, `tools/**`, `projects/talknavi/crates/capture/src/macos.rs` | research.md, R5 |
| `additional_cargo_test_args` | `--`, then `--skip <name>` for the two tests that need Bazel's files | R4 (b) |
| `profile` | `"mutants"` | R4 (a) |
| `test_workspace` | `false` | R5 |

## Cargo profile: `[profile.mutants]` in `Cargo.toml`

`inherits = "dev"`, and `opt-level = 3` for exactly the crates annotated `-Copt-level=3` in
`MODULE.bazel`. `//tools/repo:mutants_config_test` fails when the two lists differ.

## Report

`mutants.out/` in the repository root, ignored by git; a new run moves the previous one to
`mutants.out.old/`. See [data-model.md](../data-model.md).
