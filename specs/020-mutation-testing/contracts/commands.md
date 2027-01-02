# Contract: commands, exclusions and report

## Commands

Run from the repository root, after `mise install`, with no uncommitted changes to tracked files
(commit first: the diff run measures the branch's commits).
Do not edit files while a run is going: it changes them in place and puts them back.

| Purpose | Command |
|---|---|
| A whole crate | `tools/mutants/mutants.sh -p <crate>` |
| Only what the branch changed | `tools/mutants/mutants.sh --diff origin/main...` |
| List the mutants without testing them | `cargo mutants --list -p <crate>` |

`<crate>` is a package name from the crate's `Cargo.toml`, for example `talknavi-core`.

**Exit status**: 0 when the run completed, whatever it found. Non-zero only when it could not run,
with the reason on stderr:

- tracked files have uncommitted changes;
- a source file still holds a mutant from a killed run (`~ changed by cargo-mutants ~`); restore it
  with `git checkout -- <file>`;
- the unmutated tests fail (the baseline);
- Bazel ended with a status other than 0, 1 or 3.

## What decides each outcome

For each mutant, `bazel test` runs on the test targets of the mutated crate (`tests(//<crate dir>/...)`
without those tagged `no-mutants`). The test timeout is five times the baseline's time, and at least
20 s.

| Bazel exit status | Outcome |
|---|---|
| 0 | missed |
| 1 (build failed) | unviable |
| 3, with a `TIMEOUT` test | timeout |
| 3 | caught |

## Exclusions

| What | Where | Now |
|---|---|---|
| Files and crates not mutated | `exclude_globs` in `.cargo/mutants.toml` | crates without unit tests, `smoke`, `tools/**`, `capture/src/macos.rs` |
| Tests not run for each mutant | `tags = ["no-mutants"]` on the Bazel target | `jfk_test` |

`//tools/mutants:config_test` fails when a workspace crate under `projects/` is neither excluded nor
has a `#[test]`, or when an excluded directory does not exist.

## Report

`mutants.out/` in the repository root, ignored by git, replaced by each run:

- `caught.txt`, `missed.txt`, `timeout.txt`, `unviable.txt`: one `file:line:column: change` per line;
- the last line printed: `N mutants tested in Ts: C caught, M missed, X timeout, U unviable`;
- `report.json`: the machine-readable report (below);
- `report.md`: the block for the pull request description: the summary line, the missed (and timed
  out) mutants, and `report.json` inside `<details>`, after the marker `<!-- mutants-report v1 -->`.

### `report.json`, version 1

| Field | Value |
|---|---|
| `version` | `1` |
| `tool` | `cargo-mutants <version>` |
| `commit` | the full ID of `HEAD` when the run started |
| `base` | for `--diff`, the full ID of the merge base; otherwise `null` |
| `scope` | `-p <crate>` or `--diff <range>`, as given |
| `mutants` | every mutant tested, in the tool's order: `{"name": "<file:line:column: change>", "outcome": "caught" \| "missed" \| "timeout" \| "unviable"}` |

A later CI job (its own spec) finds the block by its marker and checks it against the pull request
(research.md, R10).

See [data-model.md](../data-model.md).
