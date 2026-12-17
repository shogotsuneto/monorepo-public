# Data Model: Last-conversation record

`~/.cache/claude-conversations.tsv` in the agent container, on the volume
`monorepo-public-agent-cache-<id>`. One line per opening, the newest last:

| Field | Content | Example |
|---|---|---|
| ID | the conversation's ID, from the hook's input | `0b6c…` |
| directory | where `claude.sh` opened it, relative to the clone; `.` for the root | `projects/foo` |
| transcript | path of the conversation's file, from the hook's input | `/home/dev/.claude/projects/…/0b6c….jsonl` |

Separated by tabs.

**When a line is added**

| Event | Line added |
|---|---|
| a conversation is resumed, from the command line or inside Claude Code | always |
| a message is sent | only if the file has no line with this ID: a new conversation, or a new one after `/clear` |
| a conversation is opened without sending anything | none |

**Reading**: `-c` takes the last line; `-C <dir> -c` the last line whose directory is `<dir>`, compared
after removing a leading `./` and trailing `/`. A line is usable if its transcript exists.

**Lifetime**: kept when the container is recreated; removed with the volume by `prune.sh`. Never trimmed:
a line is under 250 bytes, and only openings add one.
