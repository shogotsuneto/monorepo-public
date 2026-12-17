# Feature Specification: Return to a Worktree's Own Conversation from `claude.sh`

**Feature Branch**: `feature/011-worktree-conversations`

**Created**: 2026-12-17

**Status**: Draft

**Input**: A maintainer's request in the conversation with the agent on 2026-12-17 (translated,
summarized): "When I run `claude.sh -- -c`, can it return to the conversation that was open in the same
worktree? Now it seems to open the latest conversation of the repository, whatever the worktree." Then:
"I would rather keep existing conversations. Can the worktree's name be the default name of a
conversation? And could `claude.sh` handle its own options instead of passing them on? Then reading the
script would be enough to know how it is meant to be used."

## Background

Each host worktree has its own agent container, but all containers share one store for Claude Code's
login, settings and conversations, and the work tree has the same path in every container. Claude Code
groups conversations by path, so it sees one group for all worktrees, and "continue the last
conversation" opens whichever was used last in any of them.

## Who Does What *(mandatory)*

| Step | Who | By hand or automatic |
|---|---|---|
| Start, continue or pick a conversation | Person, on the host | By hand: one `claude.sh` command |
| Name a new conversation | `claude.sh` | Automatic; the person may give a name instead |
| Remember the worktree's last conversation | `claude.sh` | Automatic |
| Pick a conversation older than this change once, to make it the worktree's last | Person | By hand: once for each worktree where it is wanted |
| Take in the change on the host | Person | By hand: update the worktree's checkout, as for any change |

**Worked example**: in the worktree `amphipod`, `claude.sh` starts a conversation named
`amphipod 12-17 18:20`. Another conversation is then held in the worktree `leatherback`. Back in
`amphipod`, `claude.sh -c` opens `amphipod 12-17 18:20`, not the one from `leatherback`.

**Manual work left to a person**: none beyond the commands above. Picking an older conversation once
was confirmed on 2026-12-17: nothing records which worktree it belongs to.

**Secrets and private strings**: none. The conversation's identifier and the worktree's name stay on
the person's machine, apart from the name being visible to Claude Code as the conversation's name.

## Clarifications

### Session 2026-12-17 (in the conversation; translated)

- Q: Separate the stored conversations per worktree, or keep them shared? → A: Keep them shared;
  existing conversations should stay, also when a worktree is removed.
- Q: Does `claude.sh` pass options through or handle its own? → A: It handles its own, with the usage
  listed in the script: none, `-c`, `-r [name]`, `-n <name>`, `-C <dir>`, `-h`, and `--` for anything else.
- Q: What is the default name? → A: The worktree's name with the start date and time. The worktree's
  name alone would repeat, and Claude Code does not choose between conversations of the same name.
- Q: How does `-c` find the conversation? → A: By a record made at each start, not by name.
- Q: What does `-c` do without a record? → A: It opens nothing, points to `-r`, and exits.
- Q: What happens to the old form `claude.sh -- -c`? → A: An error that points to `claude.sh -c`.
- Q: Is `codex.sh` changed too? → A: No.
- Q: Are the defaults listed under Assumptions right? → A: Yes, all of them as listed.
- Fixed viewpoints: who operates each step, how much is manual, and what is generated or typed were
  confirmed above. Where secrets pass does not apply: this change handles none.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Continue this worktree's conversation (Priority: P1)

A person works in several worktrees in parallel. In any of them, `claude.sh -c` brings back the
conversation last opened there, whatever happened in the others.

**Why this priority**: this is the problem reported; opening another worktree's conversation puts the
agent in the wrong context.

**Independent Test**: open conversations in two worktrees, then run `claude.sh -c` in the first.

**Acceptance Scenarios**:

1. **Given** a conversation in worktree A and a later one in worktree B, **When** the person runs
   `claude.sh -c` in A, **Then** A's conversation opens.
2. **Given** the conversation was renamed, **When** the person runs `claude.sh -c`, **Then** it still opens.
3. **Given** a worktree with no record, **When** the person runs `claude.sh -c`, **Then** no conversation
   opens, the message points to `claude.sh -r`, and the exit code is not zero.
4. **Given** a conversation from before this change, **When** the person picks it once with
   `claude.sh -r`, **Then** the next `claude.sh -c` in that worktree opens it.

---

### User Story 2 - Know how to use the script from the script (Priority: P2)

A person opens `claude.sh`, or runs it with `-h`, and sees every intended use. A mistyped option is
refused rather than handed on.

**Why this priority**: asked for explicitly; it also makes the meaning of `-c` the script's own.

**Independent Test**: compare the list at the top of the script with the output of `-h`, and try each entry.

**Acceptance Scenarios**:

1. **Given** no container is running, **When** the person runs `claude.sh -h`, **Then** the usage is
   printed and no container starts.
2. **Given** an option not in the list, **When** it is used, **Then** the script names it, shows the
   usage, and exits without starting anything.
3. **Given** the old form `claude.sh -- -c`, **When** it is used, **Then** the script says to use
   `claude.sh -c` and exits without opening a conversation.
4. **Given** arguments after `--` that the script has no option for, **When** it runs, **Then** Claude
   Code receives them unchanged.

---

### User Story 3 - Recognize conversations in the list (Priority: P3)

In the list opened with `claude.sh -r`, the person can tell which worktree a conversation was started
in, and when.

**Why this priority**: helps when going back further than the last conversation; `-c` works without it.

**Independent Test**: start conversations in two worktrees and open the list.

**Acceptance Scenarios**:

1. **Given** `claude.sh` with no option in worktree `amphipod`, **When** the conversation starts,
   **Then** its name is the worktree's name followed by the start date and time.
2. **Given** `claude.sh -n review`, **When** the conversation starts, **Then** its name is `review`.
3. **Given** `claude.sh -r review`, **When** exactly one conversation has that name, **Then** it opens.

---

### Edge Cases

- **Several conversations at once in one worktree**: the one opened last is the one `-c` returns to.
- **A conversation is cleared (`/clear`) or another is resumed from inside Claude Code**: the one the
  person was then in counts as the last opened.
- **A conversation in which nothing was said** (opened and closed, or just cleared): it does not
  count, and `-c` returns to the one before it. There is nothing in it to return to, and Claude Code
  does not always keep it.
- **The recorded conversation no longer exists** (Claude Code deletes old ones by its own retention
  setting): `-c` says so and points to `-r`, as without a record.
- **The last conversation was opened in another directory of the worktree**: `-c` alone opens it in the
  directory it belongs to; with `-C <dir>`, `-c` returns to the last one opened in that directory.
- **`-c`, `-r` and `-n` used together**: an error; they contradict each other.
- **The container is recreated**: the record stays. **The worktree is removed with `prune.sh`**: the
  record goes; the conversations stay and can be picked with `-r` from another worktree.
- **An agent in the container runs Claude Code itself**: this does not change the record.

## Requirements *(mandatory)*

### Functional Requirements

**Options**

- **FR-001**: `claude.sh` MUST handle these options itself, in any order:

  | Form | Meaning |
  |---|---|
  | (none) | new conversation with the default name |
  | `-c` | return to the conversation last opened in this worktree |
  | `-r [name]` | choose from the list of conversations of all worktrees, or open the one with that name |
  | `-n <name>` | new conversation with that name |
  | `-C <dir>` | directory to open, as before; can be combined with the others |
  | `-h` | print the usage |
  | `-- <args>` | hand anything else to Claude Code unchanged |

- **FR-002**: The same list MUST stand at the top of `claude.sh` and be what `-h` prints. `-h` MUST work
  without Docker.
- **FR-003**: An unknown option, a missing value, or more than one of `-c`, `-r` and `-n` MUST be an
  error that shows the usage, before any container starts.
- **FR-004**: Claude Code's own options for continuing or resuming, given after `--`, MUST be an error
  that names the script's option to use instead.

**Conversations**

- **FR-005**: The default name MUST be the host worktree's directory name followed by the start date and
  time on the host, as in `amphipod 12-17 18:20`.
- **FR-006**: Each conversation opened through `claude.sh` MUST be recorded as the last one of its worktree
  and directory, in a place that other worktrees' containers do not share: a resumed one when it opens, a
  new one when the first message is sent.
- **FR-007**: `-c` MUST use that record and nothing else. It MUST NOT open another conversation when the
  record is missing or its conversation is gone; it MUST point to `-r` and exit with a non-zero code.
- **FR-008**: The change MUST NOT move, rename or delete existing conversations. Removing a worktree
  MUST NOT remove conversations.

**Scope**

- **FR-009**: `codex.sh` MUST behave as before. The login, settings and memory stay shared by all containers.
- **FR-010**: The README and the other documents that mention `claude.sh -- -c` MUST describe the new options.
- **FR-011**: Existing containers SHOULD NOT need to be recreated. If that turns out to be impossible,
  the pull request MUST say so and give the steps.

### Key Entities

- **Conversation**: a Claude Code session, kept in the store shared by all containers; has an identifier
  and a name.
- **Last-conversation record**: which conversation was opened last, by worktree and directory. Belongs to
  one worktree's container and is removed with it.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: With conversations alternating between two worktrees, `claude.sh -c` opens the right one in
  10 of 10 tries.
- **SC-002**: Returning to a worktree's last conversation takes one command and no choice from a list.
- **SC-003**: Every conversation that existed before the change can still be opened after it.
- **SC-004**: Every form in the usage list does what its line says, and every other option is refused.
- **SC-005**: For a conversation started with the default name, the list alone tells its worktree and
  start time.

## Assumptions

Defaults the agent chose without asking; confirmed by the maintainer on 2026-12-17:

- `-c` without `-C` looks at the whole worktree, also when run in a subdirectory; with `-C <dir>` it
  looks at that directory only.
- "Last opened" goes by when a conversation was started or resumed, not by when it was last written to.
- After `/clear`, `-c` returns to the new conversation, not the cleared one, once something was said in it.
- `--resume` and `--continue` (and `-r`) after `--` are refused like `-c`.
- Conversations started with extra arguments after `--` also get the default name and are recorded.
- Only the short options listed exist; there are no long forms.
- Claude Code's own deletion of old conversations is left as it is.
- The list shown by `-r` is Claude Code's own, with its own grouping by directory.
