# Data Model: Agent Environment

## Worktree and container

| Entity | Identity | Lifetime | Notes |
|---|---|---|---|
| Worktree (on the host) | its path on the host | until removed | reused across features |
| Agent container | Docker label `devcontainer.local_folder` = worktree path | created on first launch, reused | one per worktree |
| `<id>` | Dev Container CLI's `${devcontainerId}` for the worktree path | same as the path | the same path again reuses old volumes |

## Volumes (R6)

| Volume | Scope | Mounted at | Removed by prune |
|---|---|---|---|
| `monorepo-public-agent-workspace-<id>` | per container | `/workspaces/monorepo-public` (the clone) | yes |
| `monorepo-public-agent-cache-<id>` | per container | `/home/dev/.cache` (Bazel output base) | yes |
| `monorepo-public-agent-shared-cache` | shared | `/home/dev/.cache-shared` (Bazel repository and disk caches, pnpm store) | never |
| `monorepo-public-agent-claude` | shared | `/home/dev/.claude` (Claude Code login and settings) | never |
| `monorepo-public-agent-codex` | shared | `/home/dev/.codex` (Codex login) | never |

## Remotes in the container's clone

| Remote | URL | Fetch | Push |
|---|---|---|---|
| `host` | `/host-git` (read-only bind mount of the host's common `.git`) | yes | disabled (`pushurl = DISABLED`) |
| `origin` | `https://github.com/shogotsuneto/monorepo-public.git` | yes | yes, with `GH_TOKEN` via the credential helper; `main` rejected by the ruleset |

## Branch rules (bootstrap document)

| `AGENT_BRANCH` (host branch) | First setup | New feature | Continuation |
|---|---|---|---|
| empty (detached) / `main` / anything not `feature/*` | check out `origin/main` | from latest `origin/main` | stay on the container's current branch |
| `feature/NNN-<slug>` without `specs/NNN-<slug>/` | check out that branch (host copy, else GitHub, else new from `origin/main`) | use this branch for the spec (prepared by a person) | — |
| `feature/*` differing from the container's branch | — | from latest `origin/main` | ask which branch first |

## Pending-work check (prune, FR-016)

Refuse, unless `--force`, when the clone has any of:
- uncommitted changes (`git status --porcelain` not empty);
- commits not on any `origin/*` ref (`git log --branches --not --remotes=origin`);
- stashes.
The check runs in a throwaway container from the same image: no network, no `.env`, volumes read-only.
