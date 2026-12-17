# Tasks: Return to a Worktree's Own Conversation from `claude.sh`

**Input**: Design documents from `specs/011-worktree-conversations/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/claude-launch.md, quickstart.md

**Tests**: required (constitution VI). In each phase the test task comes first and is seen to fail.

**Format**: `[ID] [P?] [Story?] Description`. [P]: can run in parallel (different files, no open dependency).

## Phase 1: Setup

None: the scripts, the tests and their Bazel targets exist.

## Phase 2: Foundational

**Purpose**: the split between `claude.sh` (options) and `run.sh` (modes) that every story uses (R1).

- [X] T001 In `tools/agent/tests/run_test.sh`, change the `claude.sh -C apps/web -- -c` cases to an argument that stays allowed after `--`, and add cases: options in any order reach the container part as mode, value and remaining arguments; `-C` works before and after the others; `codex.sh` calls are exactly as before (FR-009). See them fail
- [X] T002 Parse the options in `tools/agent/claude.sh` and call `run.sh claude [-C <dir>] -- <mode> <value> [args...]`; interpret the modes new, last and list in the container part of `tools/agent/run.sh` per the table "What runs in the container" in contracts/claude-launch.md (last: without a record yet, only its error; new without `-n`: no `--name` until T010). Bash 3.2 syntax, including empty arrays under `set -u`

**Checkpoint**: `claude.sh`, `-n`, `-r` and `-C` work; `-c` always reports that there is no record.

## Phase 3: User Story 1 - Continue this worktree's conversation (P1) 🎯 MVP

**Goal**: `-c` opens the conversation last opened in this worktree.

**Independent Test**: the cases of T003 and T004; with real containers, quickstart.md steps 1 and 2.

- [X] T003 [US1] In `tools/agent/tests/run_test.sh`, add cases that take the `--settings` value the fake `claude` received and run its hook commands with sample input, covering each row of "When a line is added" in data-model.md, no output and exit 0 also when the file cannot be written, and the directory written as data-model.md says. See them fail
- [X] T004 [US1] In `tools/agent/tests/run_test.sh`, add cases for `-c`: last line wins; with `-C`, the last line of that directory; opened in the recorded directory, also when run from another host directory or one missing in the clone; no file, no line for the directory, and transcript gone each give exit 1, name `claude.sh -r`, and do not start `claude` (FR-007); alternating between two worktrees' records 10 times, each `-c` opens its own (SC-001). See them fail
- [X] T005 [US1] In `tools/agent/run.sh`, build the hook settings with `jq` and pass them with `--settings` on every Claude Code launch; write the lines of data-model.md to `~/.cache/claude-conversations.tsv` (R2, R3), with a comment naming `specs/011-worktree-conversations/research.md`
- [X] T006 [US1] In `tools/agent/run.sh`, implement the last mode (R4)

**Checkpoint**: the reported problem is solved.

## Phase 4: User Story 2 - Know how to use the script from the script (P2)

**Goal**: the script explains itself and refuses what it does not know.

**Independent Test**: the cases of T007; quickstart.md step 4.

- [X] T007 [US2] In `tools/agent/tests/run_test.sh`, add cases: `-h` prints the comment at the top of `claude.sh` and works without `docker`; every row of the host errors in contracts/claude-launch.md gives exit 2, the message and the usage, and calls neither `docker` nor `devcontainer`; other arguments after `--` arrive unchanged, spaces included. See them fail
- [X] T008 [US2] In `tools/agent/claude.sh`, put the usage of contracts/claude-launch.md at the top, print it for `-h`, and add the host errors (FR-002, FR-003, FR-004)

## Phase 5: User Story 3 - Recognize conversations in the list (P3)

**Goal**: names tell the worktree and the start time.

**Independent Test**: the cases of T009; quickstart.md step 3.

- [X] T009 [US3] In `tools/agent/tests/run_test.sh`, add cases: the default name is the worktree's directory name and `MM-DD HH:MM`, also from a subdirectory and outside the repository; `-n` with spaces arrives as one argument; `-c` and `-r` pass no `--name`. See them fail
- [X] T010 [US3] In `tools/agent/claude.sh`, compute the default name on the host (FR-005, R5)

## Phase 6: Polish

- [X] T011 [P] In `README.md`, update "Daily use" (the command list; that conversations are shared by all containers while the last one is remembered per worktree) and step 4 of "Worktrees in parallel" (FR-010)
- [X] T012 Run `bazel test //...` and `bazel build --config=lint //...`, and the launch inside the agent container with the real Claude Code and a fake `devcontainer`: open, send a message, `/clear`, quit, `-c`. Confirm that the conversation files that existed before are still there (FR-008)
- [ ] T013 Ask the maintainer to run quickstart.md "On the host, with real containers", without recreating containers (FR-011), and that older conversations still open (SC-003); record the result in the pull request

## Dependencies

- T001 → T002 → everything else.
- US1 (T003–T006), US2 (T007–T008) and US3 (T009–T010) do not depend on each other, but edit the same files: do them in order.
- T011 can be written any time after T002. T012 after all of it; T013 after T012.

## Parallel opportunities

Only T011: the stories share `claude.sh`, `run.sh` and `run_test.sh`.

## Implementation strategy

MVP: phases 2 and 3. The other two stories are small, so all go in one pull request.
