# Quickstart: checking mutation testing works

In the agent container, from `/workspaces/monorepo-public`, on this feature's branch.

1. **Install**: `mise install`, then `cargo mutants --version` prints `cargo-mutants 27.1.0`.
2. **Configuration check**: `bazel test //tools/repo:mutants_config_test` passes. Remove one crate from
   `[profile.mutants.package.*]` in `Cargo.toml`: it fails and names the crate. Restore it.
3. **A whole crate** (spec US1): `cargo mutants -p talknavi-capture -j 4` ends with a line like
   `43 mutants tested in 39s: … missed, … caught, … unviable, … timeouts`, with no entry in
   `capture/src/macos.rs`. `mutants.out/missed.txt` lists the missed mutants as
   `file:line:column: change`. `git status` shows nothing new.
4. **Caught** (US1, scenario 2): take one line of `mutants.out/caught.txt` from step 3, make that
   change by hand, and check that `cargo test -p talknavi-capture` fails. Revert it.
5. **Only the diff** (US2): on a scratch branch, change one comparison in
   `projects/talknavi/crates/core/src/`, commit, run the diff command from
   [contracts/commands.md](contracts/commands.md). Only mutants on the changed lines are tested, and
   it finishes in under 10 minutes. On a branch that changes no Rust code, the command prints
   `Diff changes no Rust source files` and exits 0 (seen while planning, on this branch). Delete the scratch branch.
6. **Not in Bazel** (US3): `bazel test //...` passes and runs no mutants. `AGENTS.md` "Build and test"
   and README "Common commands" hold the commands and say that the result does not decide "done".
