# Feature Specification: Mutation testing for the Rust unit tests

**Feature Branch**: `feature/020-mutation-testing`

**Created**: 2027-01-01

**Status**: Draft

**Input**: User description: "I want to introduce mutation testing, mainly for unit tests. Could you
look into it first?" (translated from Japanese). The agent surveyed the repository and shared a
picture in the conversation: start with the Rust crates (the only code with unit tests), run it by
hand on the crates a change touches, report only (never fail a pull request), keep it out of
`bazel test //...`, and move to a CI job on a pull request's diff later. The maintainer answered
"let's go with the recommended direction first" (2027-01-01, translated).

## Who Does What *(mandatory)*

| Step | Who | By hand or automatic |
|---|---|---|
| Install the mutation testing tool at the pinned version | Tool (the repository's tool manager, in the agent container and on the host) | Automatic |
| Run mutation testing on the crates a change touches, with the documented command | Agent in the container, or a person | One command, typed or run by the agent |
| Change one spot of the code at a time, run the crate's unit tests, and record whether they caught it | Tool | Automatic |
| Read the list of changes the tests did not catch and decide which deserve a test | Person, with the agent's summary | By hand (reading) |
| Add the tests that were decided on | Agent or person | As for any change (constitution VI) |

**Worked example**: a change edits `projects/talknavi/crates/core`. The agent runs the documented
command for that crate. The tool makes, one at a time, changes such as replacing `>` with `>=` at
`src/segment.rs:42` or making a function return its default value, and runs the crate's unit tests
after each. The output ends with a summary such as "120 mutants tested in 900s: 95 caught, 18 missed,
2 timeout, 5 unviable", followed by the missed ones, each with file, line and the change made, for
example `projects/talknavi/crates/core/src/segment.rs:42:17: replace > with >= in Segment::is_empty`. The agent writes this summary in the
conversation (and, when it ran on a pull request's change, in the pull request description under what
was verified). The person sees where the tests are missing and says which to cover.

**Manual work left to a person**: reading the list of missed changes and deciding which deserve a
test. This stays manual: whether a missed change matters (a real gap, or an equivalent change that no
test can tell apart) is a judgement. Confirmed as the direction by the maintainer in the conversation
(2027-01-01).

**Secrets and private strings**: none. The tool runs only the crates' unit tests on local source; the
output holds file paths inside the repository and code snippets, which are already public. The output
directory is not committed.

## Clarifications

### Session 2027-01-01

- The viewpoints on manual work, generated or typed inputs, and secrets were settled in the picture
  shared before the spec; "Who Does What" records them. Who operates is settled by the question below.
- Q: Should the agent run the diff-only mutation testing on its own on every change that touches an
  in-scope crate, or only when asked? → A: On every such change, on its own, and report the result
  in the conversation and the pull request (translated).
- Q: What happens to the missed mutants found when every in-scope crate is run once during this
  feature? → A: Record the counts and durations, and open one issue per project with missed mutants,
  listing them; adding tests comes later.
- Q (while planning, after the first plan ran the tests through Cargo): should the mutants be tested
  with Cargo or with Bazel? → A: With Bazel, after a prototype on the same crate gave the same outcomes
  (research.md, R3) (translated).
- Q (while planning): could CI check the agent's reports by sampling, instead of running all mutants?
  → A: Yes, later: this feature makes the report machine-readable and tied to the commit it measured,
  and the agent puts it in the pull request description; a CI job that checks the list is complete
  and re-runs a random sample is a later spec (translated).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - See where a crate's tests are missing (Priority: P1)

A person or an agent working on a Rust crate runs one documented command and gets the list of code
changes that the crate's unit tests do not catch.

**Why this priority**: this is the whole value of mutation testing: it shows, line by line, where the
tests would not notice a bug. Everything else builds on being able to run it.

**Independent Test**: on a clean checkout in the agent container, run the documented command for one
in-scope crate and check that it finishes, prints the caught / missed counts and lists each missed
change with file and line.

**Acceptance Scenarios**:

1. **Given** the agent container with the tools installed, **When** the documented command is run for
   an in-scope crate, **Then** it finishes without a manual step and lists every missed change with
   file, line and the change made.
2. **Given** a crate whose tests catch a deliberately inserted change, **When** the command is run,
   **Then** that change is counted as caught and not listed as missed.
3. **Given** the run finished, **When** `git status` is checked, **Then** no output file of the run
   shows as a change to commit.

---

### User Story 2 - Run it only on what a change touched (Priority: P2)

On a change that touches only some lines, the person or agent runs mutation testing only on the
changed code, so the run takes minutes rather than the time of a whole crate.

**Why this priority**: a full run on a larger crate can take long; limiting it to the diff makes it
cheap enough to run on every change, and it is the same mode a later CI job would use.

**Independent Test**: on a branch that changes a few lines of one crate, run the documented diff
command and check that only changes inside the changed lines are tested.

**Acceptance Scenarios**:

1. **Given** a branch that edits one function, **When** the documented diff command is run against
   `origin/main`, **Then** only mutants inside the changed lines are tested.
2. **Given** a branch that changes no Rust code, **When** the diff command is run, **Then** it reports
   that there is nothing to test and exits without error.

---

### User Story 3 - Know it is a report, not a gate (Priority: P3)

Anyone reading the repository's rules knows that mutation testing is a reference measurement: a change
is still done when `bazel test //...` and the lint build pass, and missed mutants never block a pull
request.

**Why this priority**: without this, a reader may treat the score as a completion criterion, which the
constitution (I) does not allow for a check outside Bazel.

**Independent Test**: read `AGENTS.md` and the README section: they say when to run it, how to read the
result, and that it does not decide "done".

**Acceptance Scenarios**:

1. **Given** the documentation, **When** a reader looks up how to check a Rust change, **Then** they
   find the mutation testing command next to the Bazel checks, marked as a report that does not
   decide "done".
2. **Given** `bazel test //...`, **When** it runs, **Then** it does not run mutation testing.

### Edge Cases

- A test that takes minutes (the speech recognition test `jfk_test` in `talknavi/crates/recognize`)
  would multiply the run time by the number of mutants: it is excluded from mutation runs.
- A mutant makes a test hang: the tool's time limit stops it and counts it as a timeout, not as caught
  or missed silently.
- A crate with no unit tests: every mutant would be missed, which says nothing new; such crates are
  out of scope until they have tests.
- Code compiled only on another platform (macOS-only code, tested on Linux): its mutants are always
  missed there. Whole files of it are excluded; smaller blocks are documented as "not built here", not
  a gap.
- A run is stopped halfway: the mutated file is put back. If it cannot be (the process was killed), the
  next run refuses to start and names the file to restore.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The mutation testing tool MUST be pinned to one version for the whole repository in
  the repository's tool manager file, so that the agent container and a person's host get the same
  version (constitution II).
- **FR-002**: There MUST be one documented command to run mutation testing on a chosen in-scope crate,
  and one to run it only on the code a branch changed against `origin/main`.
- **FR-003**: The run MUST list each missed mutant with file, line and the change made, and print the
  counts of caught, missed, timed-out and unviable mutants.
- **FR-004**: The in-scope crates are the Rust crates with unit tests under `projects/talknavi/` and
  `projects/heptapedal/`. Crates without unit tests, the build helper crates under `tools/`, and
  tests too slow for repeated runs (`jfk_test`) MUST be excluded by configuration committed to the
  repository, not by each person remembering.
- **FR-005**: Mutation testing MUST NOT be part of `bazel test //...` or the lint build, and MUST NOT
  fail a pull request.
- **FR-006**: The run's output directory MUST be ignored by git.
- **FR-007**: `AGENTS.md` and the README MUST describe when to run it, how to read the result, and
  that it is a reference measurement, not a completion criterion.
- **FR-008**: On every change that touches an in-scope crate, the agent MUST run the diff command on
  its own, without being asked, and report the counts and the missed mutants in the conversation and
  in the pull request description under what was verified. `AGENTS.md` states this as a step of the
  checks before a change is called done, separate from the Bazel checks that decide it. The agent
  does not add tests for missed mutants until the person decides which.
- **FR-009**: This feature MUST run every in-scope crate once (the baseline), record each crate's
  counts and duration in the plan's research, and open one issue in this repository per project that
  has missed mutants, listing them with file, line and change. It MUST NOT add tests for them; that
  is later work tracked by those issues.
- **FR-010**: Each run MUST also write a machine-readable report that names the commit measured, the
  base of the diff (for a diff run), the tool version, and every mutant with its outcome, plus a
  block ready to paste into the pull request description. The agent MUST put that block in the pull
  request description with its summary, so that a later CI job can check the list against the pull
  request's diff and re-run a sample.

### Key Entities

- **Mutant**: one small change the tool makes to the code (file, line, the change). Its outcome is
  caught (a test failed), missed (all tests passed), timeout, or unviable (did not build).
- **Mutation report**: the counts and the list of missed mutants from one run; in machine-readable
  form, also the commit measured and every mutant's outcome.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: For every in-scope crate, the documented command finishes in the agent container without
  a manual step, and its counts and duration are recorded in the plan's research so that a reader
  knows the cost.
- **SC-002**: The diff command on a branch that changes one function finishes in under 10 minutes in
  the agent container.
- **SC-003**: `bazel test //...` runs no mutants; the checks this feature adds to it take under a
  second each.
- **SC-004**: A reader finds, in `AGENTS.md` and the README, the command and the statement that the
  result does not decide "done", in one place each.
- **SC-005**: Every missed mutant from the baseline appears in one of the per-project issues, and the
  pull request description links each issue.
- **SC-006**: For a diff run, the mutants in the machine-readable report are exactly those the tool
  lists for the same diff, and the report names the commit that was measured.

## Assumptions

- Scope is the Rust crates only. The Next.js project `projects/heptapedal/web` has no unit tests (only
  end-to-end tests and a type check) and is out of scope; JavaScript mutation testing can follow once it
  has unit tests.
- Shell-based tests under `tools/` are out of scope.
- Each mutant is tested with `bazel test`, the same tests that decide "done"; the tool is used only to
  list the mutants. Running the tests through Cargo instead was tried and compared during planning
  (research.md, R3).
- First stage only: the run is manual (a person or an agent). A CI job that checks the agent's report
  by sampling (the list matches the pull request's diff; a few mutants re-run give the same outcome)
  is a later change, with its own spec; it needs a `.github/workflows/` change that a person pushes.
  It would fail a pull request for a report that does not hold, never for missed mutants.
- The report is not committed: it goes in the pull request description, which a CI job can read; a
  committed file would pile up on `main` and conflict between parallel pull requests.
- No target score is set: the first runs are for learning where the gaps are.
