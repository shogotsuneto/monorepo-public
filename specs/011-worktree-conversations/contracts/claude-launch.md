# Contract: `tools/agent/claude.sh`

Replaces the Claude Code part of `specs/003-agent-environment/contracts/launch.md`. Finding and starting
the container, `AGENT_BRANCH` and `codex.sh` stay as described there.

## Usage (top of the script, and the output of `-h`)

```text
Starts Claude Code inside this worktree's agent container (run on the host).

  claude.sh                  new conversation, named after the worktree and the start time
  claude.sh -c               return to the conversation last opened in this worktree
  claude.sh -r [name]        choose from the conversations of all worktrees, or open one by name
  claude.sh -n <name>        new conversation with this name
  claude.sh -C <dir>         open this directory (relative to the repository root; default: where
                             you are). Works with the others; with -c: the last one opened there
  claude.sh -h               this help
  claude.sh ... -- <args>    pass anything else to claude as it is
```

## What runs in the container

Every launch is `claude --permission-mode auto --settings <hook>` followed by:

| Form | Then |
|---|---|
| (none) | `--name "<worktree> <MM-DD HH:MM>"` |
| `-n <name>` | `--name <name>` |
| `-r` | `--resume` |
| `-r <name>` | `--resume <name>` (several matches: Claude Code shows them to choose from) |
| `-c` | `--resume <recorded id>`, in the recorded directory |

and the arguments after `--`, unchanged.

## Errors

On the host, before Docker is used; message and usage on stderr, exit 2:

| Case | Message names |
|---|---|
| unknown option or stray argument | the argument |
| `-n` or `-C` without a value | the option |
| more than one of `-c`, `-r`, `-n` | that they cannot be combined |
| `-c`, `--continue` after `--` | `claude.sh -c` |
| `-r`, `--resume`, `--resume=…` after `--` | `claude.sh -r` |

In the container, exit 1, message on stderr; Claude Code is not started:

| Case | Message |
|---|---|
| `-c` without a record (for the directory, with `-C`) | no conversation recorded; use `claude.sh -r` |
| `-c`, and the recorded conversation's file is gone | it no longer exists; use `claude.sh -r` |
| the directory is missing, or the clone is not set up | as before |

An argument after `-r` is its name unless it starts with `-`.
