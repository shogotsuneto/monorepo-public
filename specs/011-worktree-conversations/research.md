# Research: Return to a Worktree's Own Conversation

Behaviour of Claude Code stated here was observed on 2026-12-17 with version 2.1.346 in the agent
container, in a throwaway configuration directory, interactively unless noted.

## R1. Where options are handled

**Decision**: `claude.sh` parses the options on the host, before any container is touched, and calls
`run.sh claude [-C <dir>] -- <mode> <value> [args...]`. `run.sh` interprets the mode in its container part.

**Rationale**: reading `claude.sh` is then enough to know the uses, and mistakes and `-h` need no Docker.
`run.sh` keeps finding and starting the container for both agents, unchanged.

**Alternatives considered**: parsing in `run.sh` (shared with Codex, whose options differ); passing
options through and only changing the meaning of `-c` (the meaning would differ from Claude Code's own
without the script saying so).

## R2. How the conversation is known

**Decision**: hooks given at launch with `--settings`:

- `SessionStart` with source `resume`: record the conversation;
- `UserPromptSubmit`: record it if this container's file does not have its ID yet.

Both write nothing to their output and always succeed, so they neither add to the conversation nor block it.

**Rationale**: a hook receives the session's ID and transcript path as documented input, and also runs
when the person switches conversation inside Claude Code. Observed:

- `/clear` starts a new ID (source `clear`) and keeps the name;
- a conversation in which nothing was sent sometimes leaves no transcript, so that resuming its ID fails,
  and sometimes an empty one. Recording at start would make `-c` fail, or return to an empty conversation,
  after merely opening and closing Claude Code; hence the first message;
- settings given with `--settings` apply to that launch only: a `claude` started by an agent inside the
  container is not recorded.

**Alternatives considered**:

- *By name* (`--resume <name>`): with several matches Claude Code shows a list (and fails when
  non-interactive) instead of taking the latest; `/rename` would break it.
- *Choosing the ID ourselves* (`--session-id`): `/clear` and `/resume` inside Claude Code go unnoticed.
- *Reading the transcripts*: their format is internal, and they do not say which worktree they are from.
- *A conversation store per container* (a volume over `~/.claude/projects`): hides existing conversations
  and loses them with the worktree; the maintainer preferred to keep them.
- *Hooks in the managed settings*: baked into the image, so every container must be recreated, and agents'
  own `claude` runs would be recorded too.

## R3. Where the record is kept

**Decision**: `~/.cache/claude-conversations.tsv`, appended to; the last matching line counts.

**Rationale**: `~/.cache` is a volume of this container only; it survives recreating the container and
goes when `prune.sh` removes the worktree's volumes, as FR-006 and the edge cases ask. Losing it costs one
`-r`. Appending keeps the last conversation of each directory without rewriting the file.

**Alternatives considered**: inside the clone's `.git` (does not exist during the first conversation, the
one that does the setup, and creating it would break the clone); on the shared volume under a key for
the worktree (shared with other containers, and left behind when the worktree goes).

## R4. Continuing

**Decision**: take the last line (with `-C`: the last line for that directory), check that its transcript
file exists, change to its directory, and run `claude --resume <id>`. Otherwise print what is wrong and
`claude.sh -r`, and exit 1.

**Rationale**: the check gives our own message instead of Claude Code's "No conversation found". Without
`-C`, `claude.sh` opens at the root rather than the host's current directory, so a directory that is
missing in the clone does not get in the way.

**Alternatives considered**: falling back to an earlier line when the transcript is gone (opens a
conversation the person did not mean; the spec asks for an error).

## R5. Names

**Decision**: `claude --name "<worktree directory name> <MM-DD HH:MM>"`, computed on the host. `-n`
replaces it.

**Rationale**: the host knows the worktree's name and the person's time zone. A given name also stops
Claude Code from titling the conversation by its content, so the list shows the worktree and time instead;
the maintainer asked for the worktree's name.

After `/clear` the new conversation keeps the name, with the first one's start time. Accepted: `-c` does
not depend on it, and the list shows when each was last used.

## R6. Existing containers

**Decision**: no change to `.devcontainer/`.

**Rationale**: `run.sh` sends the container part with each launch, and `jq` is already in the image. To be
confirmed on the host with the quickstart.

## R7. Arguments after `--`

**Decision**: appended after the script's own arguments. `-c`, `--continue`, `-r`, `--resume` and
`--resume=…` among them are refused on the host, naming the script's option.

**Rationale**: Claude Code accepts subcommands after its options (`--name x mcp list` was observed to
work), so one rule covers both options and subcommands.
