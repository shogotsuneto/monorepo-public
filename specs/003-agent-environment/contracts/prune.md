# Contract: `tools/agent/prune.sh`

```
tools/agent/prune.sh [--worktree <path>] [--volumes] [--force]
```

| Mode | Targets |
|---|---|
| default | containers of this repository whose worktree path no longer exists |
| `--worktree <path>` | the container of that worktree (used by the Orca archive hook) |
| `--volumes` | also orphaned per-container volumes (no container uses them); listed only without it |
| `--force` | remove even with pending work |

| Outcome | Exit | Output |
|---|---|---|
| removed (or nothing to do) | 0 | one line per container/volume removed |
| pending work in a target (without `--force`) | 1 | the target and the reason (uncommitted / unpushed / stash); nothing of that target removed |
| `--worktree` target with pending work (Orca hook) | 1 | same; Orca stops the removal |

Never removed: shared volumes (`…-shared-cache`, `…-claude`, `…-codex`), containers whose path
exists, containers of worktrees not listed by this repository (listed as "possibly another clone").
