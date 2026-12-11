# Quickstart: verifying the Agent Environment (real Docker)

Automated: `bazel test //...` covers launch and cleanup logic with fakes. The steps below need
Docker and the Dev Container CLI on the host.

## 0. Prerequisites

- Docker running; `npm install -g @devcontainers/cli`.
- A fine-grained token (research.md R1): repository `shogotsuneto/monorepo-public` only; Contents
  RW, Pull requests RW, Actions R, Commit statuses R; no Workflows, no Administration; 90 days.
- `cp .devcontainer/.env.example .devcontainer/.env`; set `GH_TOKEN=`.

## 1. Launch and isolation (US1, SC-002)

```sh
tools/agent/claude.sh            # creates the container, opens Claude Code
```
Inside (ask the agent, or `devcontainer exec --workspace-folder . bash`):
- `ls /workspaces/monorepo-public` is empty before setup; the host checkout is not mounted.
- `curl -sS https://example.com` fails immediately; `curl -sS https://api.github.com/zen` works.
- `echo x >> /etc/claude-code/managed-settings.json` fails (permission denied).
- `ls /host-git` works (the host's git data); `touch /host-git/x` fails (read-only).
- After setup (§2): `git push host HEAD` fails (the push URL of `host` is disabled).
Run `tools/agent/claude.sh` again: reuses the container (no "starting" message).

## 2. Setup (US2, SC-001)

Ask: "set up". Expected report:
- clone done;
- `git rev-parse --show-object-format` is `sha256`;
- `bazel test //...` passes;
- `gh auth status` OK;
- `specify version` 1.5.0;
- no token printed.

## 3. Branch rules (US2, SC-003)

- On the host, `git switch -c scratch`; ask the agent for a trivial new feature: its branch is based on `origin/main`.
- Commit something on the host without pushing; ask "take in the host's changes": the agent fetches `host`.

## 4. Push protections

- Agent pushes its feature branch: the pre-push scan runs (visible in output) and passes.
- A commit containing a fake token (e.g. a test AWS key pattern) is refused by the hook before it leaves.
- `git push origin HEAD:main` is rejected by GitHub (ruleset).
- A push that changes `.github/workflows/` is rejected (token has no Workflows permission).

## 5. Several worktrees and cleanup (US3, US4, SC-004)

- Create a second worktree in Orca (Blank Terminal); `tools/agent/claude.sh` there → a different container.
- Leave an unpushed commit in that container; remove the worktree in Orca: the hook fails, removal stops.
- Push (or `prune.sh --worktree <path> --force`), remove again: container and its two volumes are gone; shared volumes remain.
