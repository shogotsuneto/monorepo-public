# Quickstart: checking mutation testing works

In the agent container, from `/workspaces/monorepo-public`, on this feature's branch, with a clean
work tree.

1. **Install**: `mise install`, then `cargo mutants --version` prints `cargo-mutants 27.1.0`.
2. **Tests**: `bazel test //tools/mutants/...` passes.
3. **A whole crate** (spec US1): `tools/mutants/mutants.sh -p talknavi-capture` ends with a line like
   `35 mutants tested in …s: 29 caught, 0 missed, 2 timeout, 4 unviable`. Before exclusions it was 43
   with 8 missed, all in `macos.rs` (research.md, R3, R5). `mutants.out/missed.txt` lists any missed
   mutants as `file:line:column: change`. `git status` shows nothing changed.
4. **Caught** (US1, scenario 2): take one line of `mutants.out/caught.txt` from step 3, make that
   change by hand, and check that `bazel test //projects/talknavi/crates/capture:capture_test` fails.
   Revert it.
5. **Interrupted**: start step 3 again and press Ctrl-C during a mutant. `git status` shows nothing
   changed.
6. **Only the diff** (US2): on a scratch branch, change one comparison in
   `projects/talknavi/crates/core/src/`, commit, and run `tools/mutants/mutants.sh --diff origin/main...`.
   Only mutants on the changed lines are tested, and it finishes in under 10 minutes. On this feature's
   branch before any Rust change, the same command reports 0 mutants and exits 0.
   In the scratch branch's run, `mutants.out/report.json` has `commit` the scratch branch's `HEAD`, `base` is its
   merge base with `origin/main`, and the names in `mutants` are exactly the lines of
   `cargo mutants --list --in-diff <the same diff>` (SC-006). `report.md` holds the marker
   `<!-- mutants-report v1 -->` and the JSON. Delete the scratch branch.
7. **Not a gate** (US3): `bazel test //...` passes and runs no mutants. `AGENTS.md` "Build and test"
   and README "Common commands" hold the commands and say that the result does not decide "done".
