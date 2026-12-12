# Research: Agent Environment

## R0. The reference setup

"The reference" in this feature is the maintainer's private GitLab monorepo: an experimental
repository where the practices this repository adopts were tried first. It is private, so its
files cannot be linked from here. What matters is restated below and in the rest of this document.

**What it is**: a small multi-language monorepo, Rust gRPC service, TypeScript BFF and Solid web
app sharing protobuf contracts, built with Bazel. It is used to try out:
- spec-driven development with Spec Kit, with the same workflow and constitution structure as here;
- coding agents working on it in isolated containers.

**What is ported from it** in this feature: the agent environment only.
- `.devcontainer/`: the agent image and its firewall, the managed settings for Claude Code and
  Codex, the setup document the agents read, and git and Bazel configuration.
- `tools/agent/`: the launch scripts (`claude.sh`, `codex.sh`, shared `run.sh`), the cleanup
  script (`prune.sh`), and their Docker-free tests.
- `orca.yaml`: the Orca archive hook that runs the cleanup.

**How it evolved there**, in two specs whose conclusions are restated in this spec and
data-model.md:
1. *Reusing worktrees across features*: one container per worktree, kept across features;
   cleanup on removal, refusing when work has not been pushed.
2. *Branch rules*: new features start from the latest `main` whatever the host worktree has
   checked out; the host's `feature/*` branch means continuation.

**How it differs from this repository**:

| | Reference | Here |
|---|---|---|
| Hosting | GitLab, merge requests, `glab` | GitHub, pull requests, `gh` |
| Agent identity | a GitLab service account (Developer role) | a fine-grained token on the maintainer's account (R1) |
| Visibility | private | public: every push is a publication (R4) |
| Object format | SHA-1 | SHA-256 (R2) |
| Language of docs | Japanese | English |

Below are the decisions where this repository differs or where a choice was made again.
Everything not listed carries over unchanged in behaviour, rewritten in English.

## R1. GitHub credential (spec clarification, FR-007)

- **Decision**: A fine-grained personal access token on the maintainer's account:
  - **Repository access**: only `shogotsuneto/monorepo-public`.
  - **Permissions**: Contents read/write, Pull requests read/write, Actions read, Commit statuses
    read, Metadata read (mandatory). **No Workflows** (pushes that touch `.github/workflows/` are
    rejected) and **no Administration**.
  - **Expiry**: 90 days.
  - Passed as `GH_TOKEN` in `.devcontainer/.env`. `gh` reads that variable, and a git credential
    helper for `https://github.com` in `/etc/gitconfig` supplies it to git.
  - Commits made in the container carry a `Co-Authored-By` trailer naming the agent, so agent
    commits can be told apart even though the account is the maintainer's.
- **Rationale**: the single-repository scope and the `main` ruleset bound what the token can do.
  Leaving out Workflows keeps an agent from changing CI. A workflow change is then pushed by a
  person, which suits a public repository whose CI runs on pull requests.
- **Alternatives considered**:
  - *Machine account*: a fine-grained token cannot target a personal repository owned by another
    account, so it would need a classic token, and a second account to manage.
  - *GitHub App*: needs a private key to mint tokens, which is either a long-lived secret in the
    container or one-hour tokens that break long sessions.
  - *Classic token on the maintainer's account*: reaches every repository.

## R2. Base image and SHA-256 (FR-010)

- **Decision**: `debian:trixie-slim` (git 2.47). Setup verifies with `git rev-parse --show-object-format` after cloning.
- **Rationale**: Debian bookworm's git 2.39, the reference's base, supports SHA-256 only
  experimentally. Trixie's git handles SHA-256 repositories for clone, fetch and push.
- **Alternatives considered**:
  - *Keep bookworm and install git from backports or source*: adds a build step and a second git.
  - *git from mise*: mise does not package git reliably.

## R3. Agent CLIs and their versions (constitution II)

- **Decision**: A second mise configuration, `.mise.agent.toml`. It pins `node`, `gh` and the
  agents as npm-backend tools (`npm:@anthropic-ai/claude-code`, `npm:@openai/codex`). The image
  copies it next to `.mise.toml` as a global mise configuration (`~/.config/mise/conf.d/`) and runs
  `mise install`. Nothing else reads it: mise reads `.mise.<env>.toml` only with `MISE_ENV=<env>`,
  which nothing sets. (Setting `MISE_ENV=agent` in the image was planned first; it would also make
  the clone's copy apply, so a bump would ask for a version the image does not have before the
  container is rebuilt.) Claude Code's self-updater is disabled in the container
  (`DISABLE_AUTOUPDATER=1`), so updating means bumping the pin and rebuilding.
- **Rationale**: the agents' versions are written once, at the root, in a mise file as the
  constitution requires for developer tools. Renovate's mise manager reads `.mise.*.toml` by
  default and supports the npm backend, so the agents get update pull requests like everything
  else. Keeping them out of `.mise.toml` means a host `mise install` does not install a second
  Claude Code that would shadow the maintainer's own.
- **Alternatives considered**:
  - *Pins as Dockerfile `ARG`s* (the reference): a second place for versions, invisible to Renovate.
  - *Native installers*: unpinned by default.
  - *Adding the agents to `.mise.toml`*: shadows the host's own CLI.

## R4. Secret scan before every push (FR-014)

- **Decision**: a `pre-push` hook in a root-owned directory set as `core.hooksPath` in
  `/etc/gitconfig`. It runs gitleaks on the commits being pushed (`<remote-sha>..<local-sha>`, or
  the whole branch for a new one) and blocks the push on a finding. gitleaks comes from
  `.mise.toml`, the same version CI uses. The managed classifier rules add a soft deny on bypassing
  it (`--no-verify`, overriding `core.hooksPath`).
- **Rationale**: the repository is public, so CI's scan runs after publication. The hook runs before.
- **Alternatives considered**:
  - *An instruction to scan manually*: easy to forget.
  - *A server-side check*: GitHub push protection covers known token formats only, and needs no
    work here; it complements, not replaces, the hook.

## R5. Network allowlist (FR-004)

- **Decision**: the reference's list minus `gitlab.com`; GitHub's published IP ranges plus the
  release-asset hosts (already in the reference), the agent providers, Bazel, Rust, npm, mise,
  PyPI. The rules are re-applied on every start (`postStartCommand`). The firewall's self-check
  confirms `example.com` is refused and `api.github.com` reachable.
- **Rationale**: same method as the reference and Anthropic's reference Dev Container.
- **Alternatives considered**: *an HTTP proxy with a domain allowlist*: more precise for CDNs,
  but one more component to run.

## R6. Names, volumes and paths

- **Decision**: prefix `monorepo-public-agent-`.
  - Volumes per container: `…-workspace-<id>` (the clone at `/workspaces/monorepo-public`) and
    `…-cache-<id>` (Bazel output base).
  - Shared volumes: `…-shared-cache` (Bazel repository and disk caches, pnpm store), `…-claude`
    and `…-codex` (logins).
  - `<id>` is the Dev Container CLI's per-folder ID.
- **Rationale**: distinct from the GitLab monorepo's containers on the same machine, so the two
  repositories' cleanup commands never touch each other's volumes.

## R7. Settings and instructions the agent cannot change (FR-005, FR-008, FR-009)

- **Decision**: as in the reference, copied root-owned into the image:
  - `/etc/claude-code/managed-settings.json` and `/etc/claude-code/CLAUDE.md` (the bootstrap document);
  - `/etc/codex/config.toml` and `/etc/codex/requirements.toml`, with the bootstrap document
    inlined as Codex's additional instructions;
  - `/usr/local/bin/init-firewall.sh`, which the agent may only re-run via sudo.
  The classifier text is rewritten for GitHub:
  - **environment**: the trusted repository and its remotes, the token's scope, the caches, the
    public nature of pushes;
  - **soft_deny**: GitHub API, `gh` or pushes against any other repository; pushing to `main`;
    bypassing the pre-push hook; repository internals in web queries; Spec Kit installs from catalogs.
- **Rationale**: unchanged design; only the facts it states change.

## R8. Tests without Docker (FR-019)

- **Decision**: port the reference's `tools/agent/tests/` to `//tools/agent`. They use a fake
  `docker` and `devcontainer` on `PATH` that record calls and serve canned state:
  - `run_test`: launch and reuse, directory mapping, `AGENT_BRANCH`;
  - `prune_test`: refusal on uncommitted, unpushed or stashed work; shared volumes kept; other clones only listed;
  - `config_test`: managed settings, bypass disabled, `orca.yaml` hook present;
  - `portability_test`: no bash-4-only syntax, since macOS ships bash 3.2.
  `pre_push_test` (added during implementation) runs the pre-push hook against a real repository
  with a fake gitleaks: the ranges scanned for new, updated and deleted branches, and refusal on a
  finding or without gitleaks.
  `config_test` also checks the new rules: no GitLab in the allowlist, the soft deny for pushing
  to `main`, and the hook path in the git config.
- **Rationale**: CI and the container have no Docker. Real-Docker behaviour is checked by hand
  (quickstart.md).

## R9. Image build outside Bazel (constitution I)

- **Decision**: the Dev Container CLI builds the image from `.devcontainer/Dockerfile`. It is not
  a Bazel target.
- **Rationale**: the image is the environment Bazel runs in, not a product of the build. Building
  it with Bazel (rules_oci) would need Bazel on the host before the container exists, for no
  reviewable gain. Everything executable around it (launch, cleanup, configuration) is tested under Bazel.
- **Alternatives considered**: *rules_oci image*: possible, but it re-implements what the Dev
  Container CLI does (features, mounts, lifecycle commands).
