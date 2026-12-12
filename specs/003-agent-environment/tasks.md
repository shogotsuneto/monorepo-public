---

description: "Tasks for Agent Environment"
---

# Tasks: Agent Environment

**Input**: Design documents from `specs/003-agent-environment/`

**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/](contracts/), [quickstart.md](quickstart.md)

**Tests**: Yes, test first (constitution VI). Each script's test is ported or written first and seen failing. Real-Docker behaviour is checked with quickstart.md.

**Porting rule**: every file ported from the GitLab monorepo is rewritten in English, with GitLab
replaced by GitHub and names following research.md R6. Behaviour is kept unless research.md says otherwise.

## Phase 1: Setup

- [X] T001 Create `.mise.agent.toml` with `node`, `npm:@anthropic-ai/claude-code` and `npm:@openai/codex` pinned to current releases, plus `gh` (research.md R3). Comment that only the image reads it.
- [X] T002 [P] Add `/.devcontainer/.host-git` to `.gitignore`. Add `.devcontainer/.env.example` with `GH_TOKEN=` and an optional `OPENAI_API_KEY=`, with comments on the token's scope (research.md R1).

## Phase 2: Foundational

- [X] T003 Port `tools/agent/tests/lib.sh`: the fake `docker` and `devcontainer` on `PATH`, which record calls and serve canned containers and volumes. Create `tools/agent/BUILD.bazel` with the `test_lib` `sh_library`.
- [X] T004 Add an `agent_config` filegroup to the root `BUILD.bazel`, visible to `//tools/agent`, holding `.claude/settings.json`, `orca.yaml` and the `.devcontainer/` configuration files.

**Checkpoint**: Test scaffolding ready.

## Phase 3: User Story 1 - Start an isolated agent for a worktree (P1) 🎯 MVP

**Independent Test**: quickstart.md §1.

### Tests (first, failing)

- [X] T005 [US1] Write `tools/agent/tests/config_test.sh` and its `sh_test`. It asserts:
  - `managed-settings.json` disables connectors and bypass and sets auto mode;
  - its `soft_deny` covers other repositories, pushing to `main`, bypassing the pre-push hook, internals in web queries, and catalog installs (research.md R7);
  - `init-firewall.sh` lists no `gitlab.com`;
  - `gitconfig` sets `core.hooksPath` and the credential helper for `https://github.com`, with no secret in it;
  - `codex-requirements.toml` limits sandbox modes and approvals, and turns off apps and plugins;
  - `.claude/settings.json` disables bypass and denies reading `.devcontainer/.env`;
  - `orca.yaml` runs `tools/agent/prune.sh --worktree`.
- [X] T006 [US1] Port `tools/agent/tests/run_test.sh` and its `sh_test`, following contracts/launch.md:
  - missing prerequisites;
  - create versus reuse;
  - symlinked paths;
  - `-C` and `--`;
  - `AGENT_BRANCH`, including empty when detached;
  - the not-set-up and missing-directory errors.
  Run `bazel test //tools/agent/...`: both tests fail.

### Implementation

- [X] T007 [P] [US1] Create `.devcontainer/Dockerfile` and `Dockerfile.dockerignore`:
  - base `debian:trixie-slim`, plus `build-essential` and the firewall tools;
  - user `dev`, allowed only `sudo init-firewall.sh`;
  - managed files copied root-owned;
  - mise installing `.mise.toml` and `.mise.agent.toml` (as global configurations), with `DISABLE_AUTOUPDATER=1`;
  - `gh` and gitleaks available;
  - volume mount points owned by `dev`.
  (research.md R2, R3, R7)
- [X] T008 [P] [US1] Create `.devcontainer/devcontainer.json`: mounts per data-model.md "Volumes", the read-only `/host-git` bind, `NET_ADMIN`/`NET_RAW`, `--env-file`, `WORKSPACE_DIR=/workspaces/monorepo-public`, and `postStartCommand` for the firewall.
- [X] T009 [P] [US1] Port `.devcontainer/initialize.sh`: link a worktree's `.env` to the main worktree's, create an empty one otherwise (mode 600), and link `.devcontainer/.host-git` to the common git directory.
- [X] T010 [P] [US1] Port `.devcontainer/init-firewall.sh` with the allowlist of research.md R5. Keep it idempotent and keep the self-check.
- [X] T011 [P] [US1] Write `.devcontainer/managed-settings.json` per research.md R7.
- [X] T012 [P] [US1] Port `.devcontainer/codex-config.toml` and `codex-requirements.toml`: profile `monorepo_public_agent`, write access to `/workspaces/monorepo-public` and the caches only, network off in the profile, cached web search, no apps, plugins or MCP.
- [X] T013 [P] [US1] Write `.devcontainer/gitconfig` (credential helper reading `GH_TOKEN` for `https://github.com`; `safe.directory=/host-git`; `core.hooksPath=/etc/git-hooks`) and `.devcontainer/git-hooks/pre-push`, which runs gitleaks on the outgoing range and blocks on a finding (research.md R4). Test first: `tools/agent/tests/pre_push_test.sh` (fake gitleaks; new, updated and deleted branches; a finding; gitleaks missing).
- [X] T014 [P] [US1] Port `.devcontainer/bazel.bazelrc`: processwrapper sandbox fallback, shared repository and disk caches under `/home/dev/.cache-shared`.
- [X] T015 [US1] Port `tools/agent/run.sh`, `claude.sh` and `codex.sh` per contracts/launch.md, with the path `/workspaces/monorepo-public`. `run_test` and `config_test` now pass, except the parts for `orca.yaml` (T019).

**Checkpoint**: A container can be launched and is isolated.

## Phase 4: User Story 2 - First-time setup and starting a feature (P2)

**Independent Test**: quickstart.md §2–4.

- [X] T016 [US2] Write `.devcontainer/agent-bootstrap.md`. It covers:
  - first setup: check that `GH_TOKEN` is set without printing it; clone from `/host-git` with remotes per data-model.md, falling back to GitHub; confirm the clone is `sha256`; choose the branch per data-model.md "Branch rules"; run `bazel test //...`; check `gh auth status` and `specify version`;
  - new-feature and continuation rules;
  - taking in host changes;
  - the pre-push scan and what to do on a finding;
  - pushes being public;
  - asking for allowlist additions;
  - web query hygiene;
  - GitHub use limited to this repository.
  The Dockerfile from T007 installs it for both agents.

## Phase 5: User Story 4 - Clean up after a worktree is removed (P4)

**Independent Test**: quickstart.md §5, second part.

- [X] T017 [US4] Port `tools/agent/tests/prune_test.sh` and its `sh_test` per contracts/prune.md. It covers:
  - removed and existing worktrees;
  - `--worktree`, `--volumes` and `--force`;
  - refusal for uncommitted, unpushed and stashed work;
  - shared volumes never removed;
  - unknown clones only listed.
  See it fail.
- [X] T018 [US4] Port `tools/agent/prune.sh` with the volume names of research.md R6 and the pending-work check of data-model.md. `prune_test` passes.
- [X] T019 [US4] Create `orca.yaml` with the `archive` hook `bash tools/agent/prune.sh --worktree "$PWD"`, commented. The `config_test` parts for it pass.

## Phase 6: User Story 3 - Reuse worktrees across features (P3)

**Independent Test**: quickstart.md §5, first part.

- [X] T020 [US3] Update `README.md` with a section "Coding agents in containers". It covers:
  - what is isolated and how;
  - first setup: Docker, the Dev Container CLI, creating the token per research.md R1, `.env`, the first launch, "set up", and the Codex login;
  - daily launch;
  - reusing worktrees across features with Orca (Blank Terminal; Agent Permissions set to Manual);
  - receiving work;
  - cleanup and its limits;
  - rebuilding after `.devcontainer/` or `.mise.agent.toml` changes.
  Add the new paths to the Layout section, and mark Phase 1 in the Roadmap.
- [X] T021 [US3] Update `AGENTS.md`:
  - "Where to run" becomes: in the agent container, with host runs only in a confirm-each-action mode;
  - add `.devcontainer/.env` to the never-read rule;
  - point to `.devcontainer/agent-bootstrap.md` for container-specific rules.

## Phase 7: Polish

- [X] T022 Port `tools/agent/tests/portability_test.sh` (no bash-4-only syntax in `tools/agent/*.sh` and `.devcontainer/*.sh`) and its `sh_test`.
- [X] T023 Run `bazel test //...` and `bazel build --config=lint //...` on the host. `MODULE.bazel.lock` is unchanged or committed.
- [X] T024 Run quickstart.md §1–5 with real Docker. Record what passed and what needed the maintainer (token creation, logins) in the pull request.
  Done on 2026-12-11 (macOS, Docker 28, arm64), in a temporary worktree:
  - image build;
  - `devcontainer up` with the firewall self-check (example.com refused, api.github.com reachable);
  - work tree empty before setup; `/host-git`, managed settings and firewall not writable;
  - clone from `/host-git` is `sha256`; push to `host` refused;
  - the pre-push hook lets a clean push through and refuses a commit with a token-like string;
  - Claude Code reads the managed settings (`claude auto-mode config`);
  - `prune.sh --worktree` refuses with unpushed work, `--force` removes the container and its two volumes, shared volumes stay.
  Found and fixed: npm 12 skips Claude Code's install script (now run in the Dockerfile).
  Then checked by the maintainer with the token and logins, in a worktree based on this branch:
  Claude Code and Codex start in the container; a push from the container to GitHub succeeds, and
  one that changes `.github/workflows/` is refused; removing the worktree in Orca runs `prune.sh`.
- [X] T025 Confirm tasks.md matches the implementation. Mark the pull request ready, with the description per the template.

## Dependencies & Execution Order

- T001–T002 → T003–T004 → US1 tests (T005–T006) → US1 implementation (T007–T015).
- T007–T014 touch different files and can run in parallel. T015 needs T003.
- US2 (T016) needs T007, which installs the document.
- US4 (T017–T019) needs T003; it is independent of US1's implementation apart from shared names.
- US3 (T020–T021) is documentation, written after US1, US2 and US4.
- T024 needs everything, plus the maintainer's token and logins.

## Implementation Strategy

1. MVP: US1, an isolated container that launches.
2. US2: setup and branch rules, which make it usable.
3. US4: cleanup, which makes it safe to keep using.
4. US3: documentation for reusing worktrees.
5. Real-Docker verification, then ready for review.
