# Research: Mutation testing for the Rust unit tests

Measured in the agent container (linux-arm64, 12 cores, 17 GB) on 2027-01-01, at `origin/main`
ef0ce42.

## R1. Generating the mutants: cargo-mutants

- **Decision**: cargo-mutants 27.1.0, the latest release on crates.io. It is used **only to list the
  mutants** (`cargo mutants --list --json --diff`, with `--in-diff` for a branch). This needs Cargo's
  view of the workspace (`cargo metadata`), not a Cargo build.
- **Rationale**: it is the maintained mutation testing tool for Rust. Its list gives each mutant's
  file, line, description and a patch that makes the change, and `--in-diff` limits the list to the
  lines a diff touches.
- **Alternatives considered**: cargo-schemata (builds every mutant at once; new, with few users yet);
  mutagen (needs an attribute on every function to mutate, and is no longer maintained).

## R2. Installing it: the `cargo:` backend of mise

- **Decision**: pin `"cargo:cargo-mutants" = "27.1.0"` in `.mise.toml`. mise builds it from
  crates.io with the pinned Rust toolchain.
- **Rationale**: one version for the whole repository, where the other tools are pinned
  (constitution II), and Renovate's mise manager proposes its updates. Building it took 27 s in the
  container. crates.io is already on the container's allowlist. mise reads the work tree's
  `.mise.toml`, so `mise install` installs it without rebuilding the container. The next image build
  installs it too. CI does not run `mise install` and does not run mutation testing.
- **Alternatives considered**: the `github:` backend with the project's release binaries (one more
  download source for a tool that builds in half a minute); `.mise.agent.toml` (rejected: a person on
  the host runs it too).

## R3. Testing each mutant: with `bazel test`, not `cargo test`

cargo-mutants can run the tests only with `cargo` or `nextest` (`--test-tool`). The first plan ran
everything through Cargo. The maintainer asked for a real comparison, so both were tried on the same
crate.

- **Decision**: a script of ours takes cargo-mutants' list and, for each mutant in turn, applies the
  patch, runs `bazel test` on the test targets of the mutated crate, records the outcome and puts the
  file back.
- **Rationale**:
  - The mutants are tested by the same build and the same tests that decide "done" (constitution I).
    Nothing needs to be kept in step between two build systems.
  - Running through Cargo needed workarounds that this way does not:
    - `talknavi-app` and `talknavi-recognize` did not build under Cargo. `gemm-f16` does not compile
      unoptimised on arm64 Linux (specs/014-talknavi-transcript/research.md, R3), and it needed a
      Cargo profile copying the optimised crates of `MODULE.bazel`, plus a check that the two lists
      stay equal.
    - Two talknavi-recognize tests read model files through Bazel's runfiles and fail under Cargo.
      They would have had to be skipped. One of them is the only test of `non_speech` and
      `first_suppressed`, so every mutant there would have shown as missed although it is tested.
  - Same results: on talknavi-capture, both ways gave the same outcome for every one of the 43 mutants
    (29 caught, 8 missed, 2 timeouts, 4 unviable).
- **Cost, measured**:

  | | talknavi-capture (43 mutants) | hepta-server (5 random mutants) |
  |---|---|---|
  | Cargo, cargo-mutants `-j 4` | 39 s | — |
  | Bazel, one at a time (prototype) | 106 s | 37 s (about 8–10 s for each one that builds) |

  A diff of one function (10–20 mutants) takes about 2–3 minutes in the larger crates, inside the
  spec's 10 minutes (SC-002). The whole baseline of 1356 mutants is estimated at 2–3 hours, and is
  measured in R8.
- **Alternatives considered**:
  - Cargo with cargo-mutants alone (the first plan): faster (parallel, R3 table), but needs the
    workarounds above and measures a build that is not the one deciding "done".
  - Parallel Bazel runs in copies of the tree: each copy has its own Bazel output base and would
    first rebuild everything. Not needed for diff runs. It can be added later if the baseline is too
    slow to repeat.

## R4. The script: `tools/mutants/mutants.sh`

- **Decision**: a Bash script, with `jq` to read the list and `patch` to apply each mutant. Its
  behaviour, from the prototype:
  1. Refuse to start when the work tree has uncommitted changes to tracked files, or when a source
     file still carries cargo-mutants' marker (`~ changed by cargo-mutants ~`, left by a run that was
     killed). Say which file to restore with `git checkout`.
  2. List the mutants with cargo-mutants (`-p <crate>`, or `--in-diff <file>`).
  3. For each crate in the list, find its test targets: `tests(//<crate dir>/...)` minus targets tagged
     `no-mutants`.
  4. Baseline: run those targets unmutated. If they fail, stop before any mutant.
  5. For each mutant: apply, `bazel test` its crate's targets with a test timeout of five times the
     baseline and at least 20 s, put the file back, classify from Bazel's exit status: 0 missed; 1
     unviable (the build failed); 3 caught, or timeout when Bazel reports `TIMEOUT`; anything else
     stops the run with Bazel's output.
  6. Put the file back also on Ctrl-C or `kill` (a trap). Only `kill -9` can leave a mutant behind:
     step 1 catches that on the next run.
  7. Write `mutants.out/{caught,missed,timeout,unviable}.txt` and print the summary line.
- **Rationale**: the repository's scripts are Bash, tested with `sh_test` and fakes
  (`tools/agent/`, `tools/import/`). `jq` and `patch` are present in the container, on GitHub's
  runners and on macOS. It works in the work tree itself, so that Bazel's cache of the tree is reused.
  A copy would rebuild from nothing.
- **Alternatives considered**: Python (the prototype's language; no other tool here is in Python, and
  Bazel has no Python rules set up); `cargo mutants --in-place` with a Bazel test tool (the tool has
  no such option).
- **Portability**: a person runs it on the host, so it keeps to macOS's Bash 3.2, as `tools/agent/`'s
  portability test checks for the host scripts there.

## R5. What is excluded, and where that is written

- **Decision**:
  - Files and crates with no mutants worth testing: `exclude_globs` in `.cargo/mutants.toml`, which
    cargo-mutants applies to its list: the crates without unit tests (heptapedal `app`, `cli`,
    `frontend`; talknavi `shell`, `ui`), `smoke` (only tests against a running server, no code of its
    own), `tools/**`, and `projects/talknavi/crates/capture/src/macos.rs`.
  - Tests too slow to run for every mutant: the tag `no-mutants` on the Bazel target. `jfk_test`
    (speech recognition on a real recording) gets it.
- **Rationale**: scope lives in the repository, not in people's memory (spec FR-004), in the file each
  tool reads. A tag sits on the target itself, so a new slow test is excluded where it is written.
- **Finding behind the `macos.rs` exclusion**: both trial runs missed 8 mutants on talknavi-capture,
  all in `macos.rs`. That module is compiled only on macOS, so no test on Linux can catch a mutant
  there. cargo-mutants does not evaluate `#[cfg]`, so a mutant inside a smaller
  `#[cfg(target_os = "macos")]` block of a file that is otherwise built is also always missed on
  Linux. The documentation says to read such entries as "not built here", not as a gap.

## R6. The two commands, and the report

- **Decision**:
  - a whole crate: `tools/mutants/mutants.sh -p <crate>`;
  - only what the branch changed: `tools/mutants/mutants.sh --diff origin/main...`; the script writes
    the diff and passes it to cargo-mutants' `--in-diff`.
  - The summary line (`N mutants tested in T: C caught, M missed, X timeout, U unviable`) and
    `mutants.out/missed.txt` (one `file:line:column: change` per line) are what the agent reports.
  - `mutants.out/` goes into `.gitignore`. Exit status: 0 when the run completed, whatever it found;
    non-zero only when it could not run (dirty tree, failing baseline, Bazel error).
- **Rationale**: a run that finds missed mutants has worked. Nothing should read that as a failure
  (spec FR-005). `origin/main...` compares against where the branch left `main`.
- **Seen**: cargo-mutants' list on a diff with no Rust change prints `Diff changes no Rust source
  files` and exits 0. The script then reports 0 mutants.

## R7. Tests of the script and of the configuration

- **Decision**: written before the script (constitution VI):
  - `//tools/mutants:mutants_test`: the script with fakes for `bazel` and `cargo` (as `tools/agent/`
    fakes Docker). Cases: each Bazel exit status gives its outcome; the file is back after each
    mutant and after an interrupt; a dirty tree or a leftover marker stops it before any change; a
    failing baseline stops it; targets tagged `no-mutants` are not run; the report files and the
    summary line.
  - `//tools/mutants:portability_test`: no Bash 4 features.
  - `//tools/mutants:config_test`: every member of the Cargo workspace under `projects/` is either
    excluded in `.cargo/mutants.toml` or has a `#[test]`; every excluded directory exists;
    `.mise.toml` pins `cargo:cargo-mutants`; `.gitignore` ignores `mutants.out`.
- **Rationale**: the behaviour is checked in CI without Bazel inside Bazel and without running real
  mutants. `bazel test //...` still runs no mutation testing (spec SC-003). These tests take well
  under a second each.

## R8. The baseline and the issues

- **Decision**: during implementation, run `tools/mutants/mutants.sh -p <crate>` for each in-scope
  crate. Record counts and time per crate in this file (a "Baseline" table). Open one issue per
  project, `Mutation testing baseline: <project>`, with the missed mutants grouped by crate as
  `file:line: change`. Leave out the entries R5 explains as not built on Linux, with a line saying
  how many. Link each issue from the pull request.
- **Rationale**: spec FR-009 and the clarification: record, then add tests later, crate by crate.
- **Mutants listed per crate** (`cargo mutants --list`, before exclusions): agent-auth 285, core 172,
  jwks 6, server 216, talknavi-app 135, capture 43, talknavi-core 231, recognize 236, view 32: 1356
  in all.

## R9. Where the rules are written

- **Decision**: `AGENTS.md` "Build and test" gets the rule of spec FR-008: on every change that
  touches an in-scope crate, run the diff command, report the summary and the missed mutants in the
  conversation and under "Verified" in the pull request, and add no tests for them until the person
  decides. It says that the result does not decide "done", and that files must not be edited while a
  run is going (it changes them in place). The README's "Common commands" gets the two commands and
  how to read the result. `.github/pull_request_template.md` is not changed: the report goes under its
  existing "Verified".
- **Rationale**: one place each (spec SC-004). `AGENTS.md` holds the procedure, the README the commands.

## R10. A report a later CI job can check by sampling

The maintainer asked whether the agent could run mutation testing locally and record the report,
with CI only checking part of it. Agreed direction: this feature makes the report checkable; the CI
job is a later spec.

- **Decision**: each run also writes `mutants.out/report.json`:
  `{"version": 1, "tool": "cargo-mutants 27.1.0", "commit": "<HEAD>", "base": "<merge base, or null>",
  "scope": "-p <crate>" | "--diff <range>", "mutants": [{"name": "<file:line:column: change>",
  "outcome": "caught|missed|timeout|unviable"}]}`, and `mutants.out/report.md`, the summary, the missed
  mutants, and the JSON in a collapsed `<details>` block marked `<!-- mutants-report v1 -->`, ready to
  paste into the pull request description under "Verified".
- **Rationale**: the later CI job needs three things from a report, and the JSON holds each. It
  checks that the list is complete by comparing the names with cargo-mutants' list for the pull
  request's diff (seconds, no build). It checks that the outcomes hold by re-running a random few with
  `bazel test`, about 10 s each. It checks that the report is current through `commit`, the pull
  request's head. The name is cargo-mutants' own, so it is stable for a given commit. A mismatch would
  fail the pull request because the report does not hold, never because mutants were missed.
  Timeouts vary with the machine, so a later job should not fail on them.
- **Alternatives considered**:
  - committing the report as a file: it is reviewable in the diff, but it piles up on `main`,
    conflicts when parallel pull requests write the same file, and is stale after the next change;
  - a commit message trailer: too long for a commit message;
  - CI running every mutant: minutes to hours on every push, the cost the sampling avoids.
- **Limit**: a pull request description holds up to 65,536 characters, about 500 mutants at about
  120 characters each. Diff runs stay far below that. A baseline run is bigger and goes to its issues
  (R8), not to a pull request description.

## Baseline

Measured in the agent container with `tools/mutants/mutants.sh`, one mutant at a time.

| Run | Commit | Mutants | Caught | Missed | Timeout | Unviable | Time |
|---|---|---|---|---|---|---|---|
| `-p talknavi-capture` (quickstart step 3) | 9b49ef0 | 35 | 29 | 0 | 2 | 4 | 95 s |
| `--diff origin/main...`, one comparison changed in talknavi-core (quickstart step 6) | 4f8e819 (scratch) | 6 | 6 | 0 | 0 | 0 | 77 s (91 s with the baseline) |
| `-p hepta-agent-auth` | bd2273e | 285 | 164 | 76 | 10 | 35 | 1445 s |
| `-p hepta-core` | bd2273e | 172 | 31 | 120 | 0 | 21 | 419 s |
| `-p hepta-jwks` | bd2273e | 6 | 1 | 1 | 0 | 4 | 9 s |
| `-p hepta-server` | bd2273e | 216 | 81 | 118 | 0 | 17 | 6192 s |
| `-p talknavi-app` | bd2273e | 135 | 80 | 34 | 3 | 18 | 573 s |
| `-p talknavi-capture` | bd2273e | 35 | 29 | 0 | 2 | 4 | 100 s |
| `-p talknavi-core` | bd2273e | 231 | 173 | 25 | 6 | 27 | 5415 s |
| `-p talknavi-recognize` | bd2273e | 236 | 147 | 81 | 0 | 8 | 717 s |
| `-p talknavi-view` | bd2273e | 32 | 31 | 1 | 0 | 0 | 28 s |
| **All nine** | bd2273e | 1348 | 737 | 456 | 21 | 134 | 14898 s (about 4 h 8 min) |

- Quickstart step 4: `replace / with *` at `capture/src/lib.rs:212` by hand makes
  `whole_numbers_become_fractions_of_full_scale` fail, as `caught.txt` says.
- Quickstart step 5: SIGINT to the run's process group (what Ctrl-C does) stopped it with status 130,
  and no file was left changed. A `kill -INT` to a background job does nothing: a shell starts
  background jobs with SIGINT ignored.
- Quickstart step 6: the names in `report.json` were exactly those of
  `cargo mutants --list --in-diff` on the same diff (SC-006); `commit` was the scratch branch's head
  and `base` its merge base with `origin/main`. On this feature's branch, which changes no Rust code,
  the same command reported 0 mutants and exited 0.
- The baseline (T019), all nine crates one after another at bd2273e, on 2027-01-01 and 2027-01-02:
  1348 mutants in about 4 hours. It took longer than the estimate of R3 (2–3 hours): a mutant of
  hepta-server took about 29 s (the five sampled while planning took 8–10 s), and one of talknavi-core
  about 23 s, its tests alone taking 11 s. Repeating the whole baseline is an overnight job; the diff
  runs of everyday changes are not affected.
- Two missed mutants are in code compiled only on macOS (R5), both in
  `talknavi/crates/recognize/src/whisper.rs`: line 174 (`device`) and 189 (`probe`). They are left out
  of the issues.
- On a macOS host (run by the maintainer on 2027-01-02, after the pull request was ready):
  `tools/mutants/mutants.sh -p talknavi-view` gave the same result as in the container, mutant for
  mutant in the summary: 32 mutants, 31 caught, 1 missed (`state.rs:123:39`), 0 timeout, 0 unviable, in
  30 s after a 51 s baseline. So the script works with macOS's Bash and `patch`, not only by the static
  portability check.
