# Contract: `tools/agent/claude.sh`, `tools/agent/codex.sh`

```
tools/agent/claude.sh [-C <dir>] [--] [claude args...]
tools/agent/codex.sh  [-C <dir>] [--] [codex args...]
```

Run on the host, inside any worktree of this repository.

| Step | Behaviour |
|---|---|
| prerequisites | `docker` and `devcontainer` on `PATH`, otherwise exit 1 with a pointer to the README |
| find container | containers labelled with this worktree's path (symlinks resolved); prefer a running one |
| start | if none is running: `devcontainer up --workspace-folder <worktree>`; failure → exit 1 |
| branch | `AGENT_BRANCH` = `git branch --show-current` of the worktree (empty when detached) |
| directory | `-C <dir>` if given, otherwise the host's current directory relative to the worktree root |
| open | `devcontainer exec … ` → `cd /workspaces/monorepo-public/<dir>` → `claude --permission-mode auto <args>` or `codex <args>` |
| not set up | if the clone does not exist yet and `<dir>` is not the root: exit 1, "run at the root and ask for setup" |
| missing dir | if `<dir>` does not exist in the clone: exit 1, "may be on another branch" |
