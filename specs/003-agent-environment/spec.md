# Feature Specification: Agent Environment

**Feature Branch**: `feature/003-agent-environment`

**Created**: 2026-12-11

**Status**: Draft

**Input**: User description: "Agent environment (roadmap Phase 1): port the coding-agent setup of the private GitLab monorepo (st-private-group/monorepo) to this GitHub repository, in English. Coding agents (Claude Code, and Codex CLI as in the reference) run in an isolated Dev Container per host worktree: the work tree is a separate clone on a Docker volume, never the host's checkout; the host's .git is mounted read-only as remote "host" so unpushed local commits can be fetched, while container → host goes only through pushes to GitHub; outbound network is limited to an allowlist (Anthropic, OpenAI, GitHub, Bazel, crates, npm, mise, PyPI; no GitLab); credentials come from a per-person .devcontainer/.env that is never committed or read by agents; Claude Code runs in auto mode with managed settings (connectors disabled, bypass disabled, classifier environment/soft_deny describing this repository) that the agent cannot change; Codex runs with a restricted permission profile. tools/agent/claude.sh and codex.sh start/reuse the container of the current worktree and pass the host branch as AGENT_BRANCH; an agent-bootstrap document (installed as managed instructions) covers first-time setup (clone, build, auth checks) and the rule that new features start from the latest origin/main, with feature/* host branches treated as continuation. Worktrees are reused as long-lived "threads" (Orca: Blank Terminal). tools/agent/prune.sh removes containers and volumes of removed worktrees, refusing when uncommitted/unpushed/stashed work remains; orca.yaml's archive hook runs it on worktree removal. Scripts are tested under Bazel with fake docker/devcontainer commands (no Docker in CI). Differences from the reference: GitHub instead of GitLab (gh, pull requests, a token limited to this repository); the repository is public (every push is published) and SHA-256 (the container needs a git that handles SHA-256 repositories); everything published is in English."

## Background

Until now agents have run on the host, asking for confirmation on every action (`AGENTS.md`,
"Where to run"). The maintainer's private GitLab monorepo (the "reference"; overview in
[research.md R0](research.md)) has a working setup in which each agent runs in its
own container. That setup isolates the agent from the host and lets several agents work in
parallel worktrees, and it was refined over two specs there (reusing worktrees across features, branch rules).
This feature brings that setup here, adapted to GitHub, to a public repository, and to SHA-256
object IDs.

Two things are different here and shape the requirements:
- **Public.** An agent's push is a publication. It cannot be taken back, and it is visible
  before any human has looked at it.
- **SHA-256.** Every git that touches this repository, including the one inside the container,
  must handle SHA-256 repositories.

## Clarifications

### Session 2026-12-11

- Q: Is a separate term ("thread", used in the input) needed for a worktree reused across features? → A: No. "Worktree" is enough, with the rule that worktrees are reused across features rather than created per feature.
- Q: Whose identity do the agent's pushes and pull requests carry? → A: The maintainer's own account, through a token limited to this repository with an expiry date. A separate machine account or a GitHub App was not worth its extra setup for one maintainer, because the ruleset already blocks what the agent must not do for everyone. It can be revisited in its own spec.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Start an isolated agent for a worktree (Priority: P1)

The maintainer runs one command in a worktree and gets Claude Code (or Codex) running in a
container that belongs to that worktree. If the container does not exist or is stopped, it is
created or started; if it is running, it is reused.

Inside the container the agent:
- works on its own clone, never on the host's files;
- can reach only the allowed network destinations;
- holds only the credentials given to it for this repository;
- runs with settings it cannot change.

**Why this priority**: isolation is the point of the feature. Without it, agents keep running on
the host with a confirmation for every action.

**Independent Test**: from a fresh worktree, run the launch command. Check each of these:
- a container is created and the agent opens in it;
- the host's working files are not visible from inside;
- a request to a destination outside the allowlist fails, while one to GitHub succeeds;
- the agent's settings file cannot be modified from inside.

**Acceptance Scenarios**:

1. **Given** no container for this worktree, **When** the maintainer runs the launch command,
   **Then** a container is created and the agent starts in the directory that corresponds to
   the maintainer's current directory.
2. **Given** a running container for this worktree, **When** the launch command runs again,
   **Then** the same container is reused and the network restrictions are still in force.
3. **Given** a running agent, **When** it tries to reach a destination outside the allowlist,
   **Then** the connection is refused immediately.
4. **Given** a running agent, **When** it tries to read the personal credentials file or change
   its own managed settings, **Then** it cannot.
5. **Given** a running agent, **When** it tries to push directly to `main` or to another
   repository, **Then** the push is rejected.

---

### User Story 2 - First-time setup and starting a feature (Priority: P2)

On first use the maintainer asks the agent to set itself up. The agent does the following:
- clones the repository from the host's read-only copy, with GitHub as the push target;
- builds and tests it;
- confirms that it can authenticate to GitHub and that the Spec Kit CLI works.

When asked for a new feature, the agent starts it from the latest `main` on GitHub, whatever
branch the host worktree has checked out.

**Why this priority**: without a documented setup, every new container needs hand-holding.
Without the start-from-main rule, features silently stack on each other.

**Independent Test**: in a new container, ask "set up". The setup completes and reports success
for:
- the clone;
- the build and tests;
- GitHub authentication;
- the Spec Kit CLI.

Then ask for a new feature: its branch starts from the latest `main`.

**Acceptance Scenarios**:

1. **Given** an empty container, **When** asked to set up, **Then** the agent:
   - clones the repository;
   - checks out `main`, or the host's `feature/*` branch if the host has one checked out;
   - completes the build and tests;
   - reports the result of the authentication and tool checks without printing any secret.
2. **Given** the host worktree is on any branch, **When** the agent is asked for a new feature,
   **Then** the feature branch starts from the latest `main` on GitHub, unless the maintainer
   names another base.
3. **Given** the host worktree is on a `feature/*` branch that differs from the container's,
   **When** the agent is asked to continue work (not a new feature), **Then** it asks which
   branch to work on before switching.
4. **Given** the maintainer committed locally on the host without pushing, **When** they ask the
   agent to take in the host's changes, **Then** the agent fetches them from the read-only host
   copy.

---

### User Story 3 - Reuse worktrees across features (Priority: P3)

The maintainer keeps a few worktrees, one per line of parallel work, for example created in Orca
with a blank terminal. Worktrees are not created per feature. Each worktree has its own container,
clone and build cache, and features pass through it one after another, with no per-feature setup
on the host. The maintainer receives a feature by fetching its branch from GitHub in that worktree.

**Why this priority**: this is the everyday mode of work once Stories 1 and 2 exist. It mostly
needs the right rules and no extra machinery.

**Independent Test**: create two worktrees and start an agent in each. They get different
containers and clones. Ask each for a feature: each feature lands on its own branch on GitHub,
and both can be fetched on the host.

**Acceptance Scenarios**:

1. **Given** two worktrees, **When** an agent is started in each, **Then** they use separate
   containers, clones and build outputs. Downloads and build caches that are safe to share
   are shared.
2. **Given** a worktree whose agent has finished one feature, **When** the maintainer asks for the next one
   in a new conversation, **Then** it starts from the latest `main`, without any change on the host.

---

### User Story 4 - Clean up after a worktree is removed (Priority: P4)

When a worktree is removed, its container and its own volumes are removed with it, unless work
in them has not reached GitHub. That covers uncommitted changes, unpushed commits and stashes.
In that case, removal stops and says why. Leftovers from worktrees removed by other means can be
cleaned up with one command.

**Why this priority**: without cleanup, containers and volumes pile up. Without the refusal,
cleanup can silently destroy work that exists only in the container.

**Independent Test**: create a worktree and start an agent, then remove the worktree.
- With nothing unpushed, the container and its volumes are gone.
- With an unpushed commit in the container, removal is refused, with the reason.

**Acceptance Scenarios**:

1. **Given** a worktree whose container has only pushed work, **When** the worktree is removed
   through Orca, **Then** the container and its two own volumes are removed before the worktree.
2. **Given** a container with uncommitted, unpushed or stashed work, **When** its cleanup is
   attempted, **Then** it is refused and the reason is shown, unless forced explicitly.
3. **Given** worktrees removed outside Orca, **When** the cleanup command runs, **Then** it removes
   the containers and volumes of worktrees that no longer exist. It skips those with remaining
   work, explaining why. It never removes shared volumes, or containers whose worktree still exists.

---

### Edge Cases

- **SHA-256**: the container's git must clone, fetch and push this repository, which uses
  SHA-256 object IDs, including fetching from the host's copy. A git too old for that must
  fail setup with a clear message, not corrupt anything.
- **Public pushes**: everything the agent pushes is published at once.
  - Before any push, the agent's changes are scanned for secrets (the same check as CI). A
    finding stops the push.
  - The agent pushes only feature branches of this repository, never `main`. The `main` ruleset
    also enforces this.
- **Worktrees and the credentials file**: the credentials file is not copied into new worktrees.
  Each worktree uses the main worktree's file, so one file serves all worktrees.
- **Allowlisted hosts change address** (CDNs): the restrictions are re-applied on every start,
  so a restart picks up new addresses.
- **The agent needs a destination that is not allowed**: it stops and asks the maintainer to add
  it to the allowlist; it never works around the restriction.
- **Search and fetch from the agent**: web search queries leave the container regardless of the
  allowlist, so the rules forbid putting repository internals into them.
- **Removing a worktree that checks out an old branch** (from before cleanup existed): the hook
  fails, and the rules say how to proceed.
- **No Docker in CI or in the container**: the scripts' tests replace Docker and the Dev Container
  CLI with fakes; real-Docker checks are a manual quickstart.

## Requirements *(mandatory)*

### Functional Requirements

**Isolation (US1)**

- **FR-001**: Each host worktree MUST get its own container, created on first launch and reused
  afterwards.
- **FR-002**: The container's work tree MUST be its own clone. The host's working files MUST NOT
  be mounted into it.
- **FR-003**: The host repository's git data MUST be available read-only inside the container as
  a fetch-only remote. Pushing to it MUST be impossible.
- **FR-004**: Outbound connections MUST be limited to an allowlist covering:
  - the agent providers (Anthropic, OpenAI);
  - GitHub;
  - the build's download sources (Bazel, Rust crates, npm, mise, PyPI).
  Other connections MUST be refused immediately. The restriction MUST be re-applied on every start.
- **FR-005**: The agent MUST NOT be able to change the network restriction, its managed settings,
  or its managed instructions.
- **FR-006**: Credentials MUST come from a per-person file next to the container definition. The
  file is never committed and never readable by the agent through its tools. Worktrees share the
  main worktree's file.
- **FR-007**: The GitHub credential given to the agent MUST be limited to this repository.
  With it the agent can:
  - push branches;
  - open and update pull requests and comment on them;
  - read CI results.
  It MUST NOT be able to change repository settings, or to push to `main` (the ruleset forbids it).
  The credential is a token on the maintainer's own account, limited to this repository and given
  an expiry date. The agent's pushes and pull requests therefore carry the maintainer's identity,
  and commits say that an agent made them.
- **FR-008**: Claude Code MUST run in auto mode with these settings managed (not changeable by
  the agent):
  - claude.ai connectors disabled;
  - bypass mode disabled;
  - a classifier description of this environment;
  - deny rules covering:
    - GitHub actions against other repositories;
    - repository internals in web queries;
    - installing Spec Kit extensions from catalogs;
    - pushing to `main`.
- **FR-009**: Codex CLI MUST run with a permission profile that can write only the work tree and
  build caches. It MUST NOT be able to turn off approvals or use apps, plugins or external MCP
  servers. Its web search MUST be limited to cached results.
- **FR-010**: The container's git MUST support SHA-256 repositories for clone, fetch and push.

**Setup and branches (US2, US3)**

- **FR-011**: A setup document MUST be installed as instructions that both agents always read.
  It covers:
  - first-time setup: clone, remotes, branch choice, build and tests, and checks of GitHub
    authentication and the Spec Kit CLI;
  - the branch rules: new features from the latest `main` unless told otherwise; continuation on
    `feature/*` with a question when the branches differ; fetching host changes on request.
- **FR-012**: The launch commands MUST pass the host worktree's current branch to the container.
  The value is empty when the worktree is detached.
- **FR-013**: The launch commands MUST open the agent in the directory corresponding to the
  host's current directory, or one given explicitly. Further arguments MUST go to the agent as is.
- **FR-014**: Before pushing, the agent MUST run the repository's secret scan on what it is
  about to push, and stop on a finding.

**Cleanup (US4)**

- **FR-015**: A cleanup command MUST remove the container and its own volumes for a given
  worktree, or for every worktree that no longer exists. It inspects the volumes without
  starting the container.
- **FR-016**: Cleanup MUST refuse, with the reason, when the container's clone has uncommitted
  changes, commits not on GitHub, or stashes, unless forced explicitly.
- **FR-017**: Cleanup MUST NOT remove shared volumes (caches, agent logins), or containers whose
  worktree still exists. Containers from other clones of the repository are only listed.
- **FR-018**: Removing a worktree through Orca MUST run the cleanup for it first. A refusal MUST
  stop the removal.

**Quality and documentation**

- **FR-019**: The launch and cleanup scripts MUST be tested under `bazel test //...` without
  Docker, using fakes, and MUST run on the host shells in use (macOS's older bash included).
- **FR-020**: `README.md` and `AGENTS.md` MUST describe:
  - first setup, including creating the credential;
  - daily launch;
  - reusing worktrees with Orca, including the Orca settings to use;
  - cleanup.
  The "Where to run" rule MUST change from "on the host" to "in the container".
- **FR-021**: Everything added MUST be in English.

### Key Entities

- **Worktree**: a host worktree, reused across features, with its own container.
- **Agent container**: the isolated environment of one worktree; built from the repository's definition.
- **Volumes**:
  - per container: the work tree clone and the build output;
  - shared: download and build caches, and the agents' logins.
- **Host copy**: the host repository's git data, mounted read-only and fetched as remote `host`.
- **Credentials file**: per person, outside version control; holds the GitHub token (maintainer's account, this repository only, with an expiry date).
- **Managed settings and instructions**: root-owned in the container; the agent's rules and limits.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: From a fresh worktree, a working agent in its own container takes one command plus
  one "set up" request. The second and later launches take one command.
- **SC-002**: From inside a container, 0 of the host's working files are visible, 0 non-allowlisted
  destinations are reachable, and 0 changes to managed settings or network rules succeed.
- **SC-003**: 100% of new-feature requests produce a branch based on the latest `main`, unless
  another base is named.
- **SC-004**: 0 cleanups remove a container holding work that is not on GitHub, unless forced.
- **SC-005**: The scripts' tests run in CI with no Docker and pass.

## Assumptions

- The maintainer runs Docker (Docker Desktop or equivalent) and the Dev Container CLI on the
  host; CI has neither.
- Orca is used for worktrees. Its per-person settings (manual agent permissions; Blank Terminal
  for this repository) are documented, not enforced.
- The structure and the decisions of the reference setup carry over unless GitHub, publicity or
  SHA-256 require otherwise. Its two specs, private and in Japanese, are not copied; what matters
  is restated here.
- Claude Code and Codex CLI logins are done once per person, inside the container, and kept in shared volumes.
- Phase 1 adds no project code and no new build dependencies beyond the tools the container needs.
