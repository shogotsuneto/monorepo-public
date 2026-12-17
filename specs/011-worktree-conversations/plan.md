# Implementation Plan: Return to a Worktree's Own Conversation from `claude.sh`

**Branch**: `feature/011-worktree-conversations` | **Date**: 2026-12-17 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/011-worktree-conversations/spec.md`

## Summary

`claude.sh` parses its own options and turns them into one of three modes (new, last, list), which the
shared `run.sh` carries into the container (research.md R1). At launch, `run.sh` gives Claude Code a
hook, through its `--settings` option, that writes the conversation's ID to a small file on the
container's own volume (R2, R3). `-c` reads that file and resumes by ID (R4). New conversations get the
worktree's name and the start time as their name (R5). Nothing in the image changes, so existing
containers work as they are (R6).

## Technical Context

**Language/Version**: Bash. The host part runs on macOS's bash 3.2; the container part on Debian's bash 5

**Primary Dependencies**: Claude Code 2.1.346 (pinned in `.mise.agent.toml`): `--settings`, `--name`,
`--resume`, and the `SessionStart` and `UserPromptSubmit` hooks. `jq`, already in the image

**Storage**: one tab-separated file per container, on its cache volume ([data-model.md](data-model.md))

**Testing**: `bazel test //...`: `//tools/agent:run_test` and `portability_test`, without Docker or Claude
Code (fakes). With the real ones: by hand, [quickstart.md](quickstart.md)

**Target Platform**: the maintainer's host (macOS) and the agent container (Linux)

**Project Type**: command-line launcher

**Performance Goals**: no noticeable delay at launch or when sending a message

**Constraints**: host scripts without bash 4 features; `codex.sh` unchanged (FR-009); no new container
image (FR-011)

**Scale/Scope**: 2 scripts, 1 test file, the README

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle / rule | Status | Notes |
|---|---|---|
| I. Bazel | Pass | Tests run as existing Bazel targets |
| II. One Version | Pass | No new dependency |
| III. Projects self-contained | Pass | Root agent tooling only |
| IV. Publishable | Pass | Records stay on the person's machine; tests use made-up names and IDs |
| V. Generated code / lockfiles | Pass | None |
| VI. Test first | Pass | Cases are added to `run_test.sh` and seen to fail first |
| Roles of People and Agents | Pass | Names and records are automatic; the person types one option |

Re-check after Phase 1: unchanged, all pass. No Complexity Tracking entries.

## Project Structure

### Documentation (this feature)

```text
specs/011-worktree-conversations/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/claude-launch.md   # options of claude.sh, and what reaches Claude Code
├── checklists/requirements.md
└── tasks.md                     # /speckit-tasks
```

### Source Code (repository root)

```text
tools/agent/claude.sh            # usage, option parsing, default name
tools/agent/run.sh               # container part: modes, hook, record
tools/agent/tests/run_test.sh    # new cases; the old `-- -c` cases change
README.md                        # Daily use; Worktrees in parallel, step 4
```

**Structure Decision**: what a person can type is all in `claude.sh`; what happens inside the container
stays in `run.sh`, which already holds that part for both agents.
