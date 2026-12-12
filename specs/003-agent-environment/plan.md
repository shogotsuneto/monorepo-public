# Implementation Plan: Agent Environment

**Branch**: `feature/003-agent-environment` | **Date**: 2026-12-11 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/003-agent-environment/spec.md`

## Summary

Port the per-worktree agent container of the reference setup (the maintainer's private GitLab
monorepo; overview in [research.md R0](research.md)) to GitHub, rewritten in English:
- the Dev Container definition: image, firewall, managed settings and instructions, Codex
  configuration, git and Bazel configuration;
- the launch and cleanup scripts, with their Docker-free tests;
- the Orca archive hook;
- the documentation.

Changes from the reference:
- a fine-grained token limited to this repository (R1);
- a SHA-256-capable git, from a Debian trixie base (R2);
- agent CLI versions pinned in `.mise.agent.toml`, where Renovate updates them (R3);
- a pre-push secret scan, because pushes here are publications (R4);
- names distinct from the GitLab repository's (R6).
Details: [research.md](research.md).

## Technical Context

**Language/Version**: Bash (scripts; must run on macOS bash 3.2 and Linux bash 5), Dockerfile, JSON, TOML, Markdown

**Primary Dependencies**:
- host: Docker, the Dev Container CLI (`@devcontainers/cli`), git ≥ 2.45;
- container: Debian trixie, mise, gitleaks, gh, Claude Code, Codex CLI, iptables/ipset;
- tests: `rules_shell` only.

**Storage**: Docker volumes (R6)

**Testing**: `bazel test //...`: `//tools/agent:{run,prune,config,portability}_test`, with
fakes for docker and devcontainer. Real-Docker checks follow quickstart.md.

**Target Platform**:
- host: macOS on Apple silicon (the maintainer's), and Linux;
- container: linux/arm64 and linux/amd64.

**Project Type**: Developer environment (root tooling)

**Performance Goals**: A relaunch of a running container opens the agent in seconds. The first
build is dominated by the image build and the toolchain downloads.

**Constraints**:
- public repository, so a pre-push scan, and no secrets in images or logs;
- SHA-256 repository;
- the agent cannot change its own limits;
- English.

**Scale/Scope**: about 25 files, ported, plus documentation

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Status | Notes |
|---|---|---|
| I. Bazel is the source of truth | Pass, with a marked exception | Scripts and configuration are tested under Bazel. The image is built by the Dev Container CLI (R9), justified below |
| II. One Version Rule | Pass | New tool versions live in `.mise.agent.toml` (R3). Renovate updates them, and nothing is pinned in the Dockerfile |
| III. Projects self-contained | Pass | Root tooling only (`.devcontainer/`, `tools/agent/`) |
| IV. Publishable by design | Pass | The token never enters the image or the repository. `.env` is ignored and unreadable by agents. A pre-push scan runs before publication (R4). No workflow changes |
| V. Generated code / lockfiles | Pass | `MODULE.bazel.lock` changes only if `rules_shell` targets need nothing new (expected: unchanged) |
| VI. Test first | Pass | Each script's tests are ported or written before the script and seen failing |
| Development workflow | Pass | Spec → plan → review before implementation |

Post-design re-check: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/003-agent-environment/
├── spec.md
├── plan.md
├── research.md          # R1–R9
├── data-model.md        # containers, volumes, remotes, branch rules
├── quickstart.md        # manual checks with real Docker
├── contracts/
│   ├── launch.md        # tools/agent/claude.sh, codex.sh
│   └── prune.md         # tools/agent/prune.sh
├── checklists/requirements.md
└── tasks.md
```

### Source Code (repository root)

```text
.devcontainer/
├── Dockerfile                 # trixie base; mise (+ .mise.agent.toml); managed files; hooks
├── Dockerfile.dockerignore
├── devcontainer.json          # mounts (R6), NET_ADMIN, env file, postStartCommand
├── initialize.sh              # host: .env link for worktrees, .host-git link
├── init-firewall.sh           # allowlist (R5)
├── managed-settings.json      # Claude Code managed settings (R7)
├── agent-bootstrap.md         # setup and branch rules (→ /etc/claude-code/CLAUDE.md, Codex)
├── codex-config.toml
├── codex-requirements.toml
├── gitconfig                  # credential helper (GH_TOKEN), safe.directory, hooksPath
├── git-hooks/pre-push         # gitleaks on outgoing commits (R4)
├── bazel.bazelrc              # sandbox fallback, shared caches
└── .env.example               # GH_TOKEN=, OPENAI_API_KEY= (optional)
.mise.agent.toml               # node, Claude Code, Codex (R3)
tools/agent/
├── BUILD.bazel
├── run.sh  claude.sh  codex.sh  prune.sh
└── tests/  lib.sh  run_test.sh  prune_test.sh  config_test.sh  pre_push_test.sh  portability_test.sh
orca.yaml                      # archive hook → prune.sh --worktree
BUILD.bazel                    # + agent_config filegroup
.gitignore                     # + .devcontainer/.host-git
README.md, AGENTS.md           # setup, daily use, worktrees, cleanup; "Where to run"
```

**Structure Decision**: same layout as the reference, so the port can be compared file by file.

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| The container image is built outside Bazel (Dev Container CLI) | The image is the environment Bazel runs in, built before Bazel is available inside it | Building it with rules_oci re-implements the Dev Container lifecycle (mounts, features, post-start) and needs Bazel on the host first. Everything executable around it is tested under Bazel |
