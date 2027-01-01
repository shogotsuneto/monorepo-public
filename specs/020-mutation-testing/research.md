# Research: Mutation testing for the Rust unit tests

Measured in the agent container (linux-arm64, 12 cores, 17 GB) on 2027-01-01, at `origin/main`
ef0ce42.

## R1. The tool: cargo-mutants

- **Decision**: cargo-mutants 27.1.0, the latest release on crates.io.
- **Rationale**: it is the maintained mutation testing tool for Rust. It reads the Cargo workspace as
  it is, needs no change to the crates, can limit a run to the lines a diff touches (`--in-diff`), and
  writes its results as text files (`missed.txt`, `caught.txt`, ...) that are easy to quote.
- **Alternatives considered**: cargo-schemata (builds every mutant at once; new, with few users yet);
  mutagen (needs an attribute on every function to mutate, and is no longer maintained).

## R2. Installing it: the `cargo:` backend of mise

- **Decision**: pin `"cargo:cargo-mutants" = "27.1.0"` in `.mise.toml`. mise builds it from
  crates.io with the pinned Rust toolchain.
- **Rationale**: one version for the whole repository, where the other tools are pinned
  (constitution II), and Renovate's mise manager proposes its updates. Building it took 27 s in the
  container. crates.io is already on the container's allowlist; nothing new is downloaded from
  GitHub. mise reads the work tree's `.mise.toml`, so `mise install` installs it without rebuilding
  the container. The next image build installs it too. CI does not run `mise install`, so CI is
  unaffected.
- **Alternatives considered**: the `github:` backend with the project's release binaries (the same
  version, but one more download source for a tool that builds in half a minute); `.mise.agent.toml`
  (rejected: a person on the host runs it too).

## R3. It runs through Cargo, outside Bazel

- **Decision**: run it with `cargo mutants`. It is not a Bazel target, is not part of
  `bazel test //...` or `--config=lint`, and does not decide whether a change is done.
- **Rationale**: no mutation testing tool drives Bazel for Rust. Constitution I says a change is
  complete when Bazel's tests and lint pass. A report that decides nothing does not compete with that.
  Bazel stays the only check of "done" (spec FR-005).
- **Alternatives considered**: a Bazel rule that rebuilds each mutant. It does not exist, and it
  would also be slow and make `bazel test //...` non-hermetic.

## R4. Getting every crate in scope to build and test under Cargo

Measured with `cargo test -p <crate>` for each crate with unit tests:

| Crate | Result under Cargo | Time (cold build + tests) |
|---|---|---|
| hepta-agent-auth | 44 passed, 5 ignored | 38 s |
| hepta-core | 6 passed | 13 s |
| hepta-jwks | 1 passed | 10 s |
| hepta-server | 33 passed | 67 s |
| hepta-smoke | 9 ignored (needs a running server); no code to mutate (0 mutants) | 11 s |
| talknavi-app | did not build: `gemm-f16` | — |
| talknavi-capture | 8 passed | 1 s |
| talknavi-core | 43 passed (the tests take 11 s) | 11 s |
| talknavi-recognize | did not build: `gemm-f16`; afterwards, 2 tests need Bazel's files | — |
| talknavi-view | 10 passed | 2 s |

- **Decision (a), the build failure**: add a Cargo profile `mutants` (`inherits = "dev"`) that
  optimises the ten crates that Bazel optimises (`candle-*`, `gemm*`, root `MODULE.bazel`). Select it
  with `profile = "mutants"` in the tool's configuration. With it, talknavi-app (37 passed) and
  talknavi-recognize build and pass.
  - **Rationale**: `gemm-f16` does not compile unoptimised on arm64 Linux, with Cargo as well
    (specs/014-talknavi-transcript/research.md, R3). A separate profile changes no one else's Cargo
    build.
  - **Alternatives considered**: the same overrides on the `dev` profile (it works, but changes every
    Cargo dev build, for example talknavi's macOS check); `RUSTFLAGS` with the `fp16` target feature
    (only for arm64, and it changes the build hash of every crate).
- **Decision (b), the Bazel-only tests**: skip them by name in every mutation run:
  `whisper::tests::the_tokens_that_are_not_speech_are_found_in_the_tokenizer` and `jfk.rs`'s
  `the_known_sentence_comes_out_and_silence_gives_nothing`. With both skipped, talknavi-recognize runs
  12 unit tests.
  - **Rationale**: they read the model files through Bazel's runfiles (`TEST_SRCDIR`), which Cargo
    does not provide. The second is also the slow speech recognition test the spec excludes. Changing
    how the tests find their files is outside this feature.
  - **Alternatives considered**: excluding talknavi-recognize completely (it would lose its 12 unit
    tests, which run in milliseconds).

## R5. The configuration: `.cargo/mutants.toml`

- **Decision**: the tool's default configuration file, committed, holding:
  - `exclude_globs`: the crates out of scope: those with no unit tests (heptapedal `app`, `cli`,
    `frontend`; talknavi `shell`, `ui`), `smoke` (only tests against a running server, no code of its
    own), `tools/**`, and `projects/talknavi/crates/capture/src/macos.rs` (below);
  - `additional_cargo_test_args`: the two `--skip`s of R4 (b);
  - `profile = "mutants"` (R4 a);
  - `test_workspace = false`: a mutant in a crate runs that crate's tests only. This is the "unit
    tests" of the request, and much faster than testing the whole workspace.
- **Rationale**: scope lives in the repository, not in people's memory (spec FR-004). A new crate is
  in scope by default. The check of R7 makes its author decide: either it has unit tests, or it is
  listed as excluded.
- **Finding behind the `macos.rs` exclusion**: the trial run on talknavi-capture missed 8 mutants,
  and all of them were in `macos.rs`. That module is compiled only on macOS, so no test on Linux can
  catch a mutant there. The tool does not evaluate `#[cfg]`, so a mutant inside a smaller
  `#[cfg(target_os = "macos")]` block of a file that is otherwise built is also always missed on
  Linux. The documentation says to read such entries as "not built here", not as a gap.

## R6. The two commands, and the report

- **Decision**:
  - a whole crate: `cargo mutants -p <crate> -j 4`;
  - only what a branch changed: `git diff origin/main... > /tmp/changes.diff`, then
    `cargo mutants --in-diff /tmp/changes.diff -j 4` (every in-scope crate the diff touches).
  - The summary line (`N mutants tested in T: M missed, C caught, U unviable, X timeouts`) and
    `mutants.out/missed.txt` (one `file:line:column: change` per line) are what the agent reports.
  - `mutants.out*/` goes into `.gitignore`.
- **Rationale**: the tool's own commands need no wrapper script to maintain. `-j 4` ran the trial
  with 4 parallel builds in 17 GB without pressure. `origin/main...` compares against where the
  branch left `main`, so changes on `main` since then are not counted.
- **Measured**: talknavi-capture, whole crate: 43 mutants in 39 s (29 caught, 8 missed, 4 unviable,
  2 timeouts). The two timeouts are mutants that make a retry loop run forever: the tool stopped
  them at its automatic 20 s limit and reported them as timeouts, as the spec's edge case asks.
  Mutants listed per crate (`--list`): agent-auth 285, core 172, jwks 6, server 216, talknavi-app 135,
  capture 43, talknavi-core 231, recognize 236, view 32: 1356 in all. The time of every crate is
  measured in the baseline (R8).
- **Alternatives considered**: a script under `tools/` that works out the crates from the diff (the
  tool already does this with `--in-diff`).

## R7. A Bazel check that keeps the configuration in step

- **Decision**: a new test, `//tools/repo:mutants_config_test`, written before the configuration
  (constitution VI). It fails when:
  1. the crates optimised by `[profile.mutants.package.*]` in `Cargo.toml` differ from those
     annotated `-Copt-level=3` in `MODULE.bazel`;
  2. a crate directory in `exclude_globs` does not exist;
  3. a member of the Cargo workspace under `projects/` is neither excluded nor has a `#[test]`;
  4. `.mise.toml` does not pin `cargo:cargo-mutants`, or `.gitignore` does not ignore `mutants.out`.
- **Rationale**: the lists are written twice (Bazel and Cargo), and a new crate must fall on one side
  or the other. Each of these would otherwise break silently, only when someone runs the tool.
  It reads four files and takes well under a second. It tests the configuration, not mutation
  testing itself, so `bazel test //...` still runs no mutants (spec SC-003).
- **Alternatives considered**: no check (the lists drift); running the tool in CI (later stage, own
  spec).

## R8. The baseline and the issues

- **Decision**: during implementation, run `cargo mutants -p <crate> -j 4` for each in-scope crate.
  Record counts and time per crate in this file (table added under "Baseline"). Open one issue per
  project, `Mutation testing baseline: <project>`, with the missed mutants grouped by crate as
  `file:line: change`. Leave out the entries R5 explains as not built on Linux, with a line saying
  so. Link each issue from the pull request.
- **Rationale**: spec FR-009 and the clarification: record, then add tests later, crate by crate.

## R9. Where the rules are written

- **Decision**: `AGENTS.md` "Build and test" gets the rule of spec FR-008: on every change that
  touches an in-scope crate, run the diff command, report the summary and the missed mutants in the
  conversation and under "Verified" in the pull request, and add no tests for them until the person
  decides. It says that the result does not decide "done". The README's "Common commands" gets the
  two commands and how to read the result. `.github/pull_request_template.md` is not changed: the
  report goes under its existing "what was verified".
- **Rationale**: one place each (spec SC-004). `AGENTS.md` holds the procedure, the README the commands.
