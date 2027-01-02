# monorepo-public

A public monorepo that gathers otherwise unrelated projects — applications, infrastructure,
libraries, coursework — under one build, one dependency policy and one way of working.

It is also an experiment in running such a monorepo: Bazel across languages, a single version of
every dependency for the whole repository, spec-driven development with
[Spec Kit](https://github.com/github/spec-kit), and coding agents working in parallel worktrees.

## Principles

The full text, with the reasons, is in [`.specify/memory/constitution.md`](.specify/memory/constitution.md). In short:

1. **Bazel is the source of truth.** A change is done when `bazel test //...` and the lint build pass.
2. **One version rule, repository-wide.** Each external dependency has one version for the whole
   repository, written only at the root. An update reaches every project at once, and a project
   that lags behind is the one that moves.
3. **Projects are self-contained in code, shared in versions.** Project code stays under
   `projects/<name>/` and is private to that project in Bazel unless deliberately shared.
4. **Publishable by design.** Everything here, history included, is public. The files of an
   imported project are scanned before they are copied in; workflows a pull request can trigger
   hold no secrets.
5. **Generated code is not committed; lockfiles are.**
6. **Test first.**

## Layout

```
projects/<name>/          one directory per project; an imported one holds the files of one source
                          commit, and every project has an ORIGIN record (see "Importing a project")
tools/import/             the import procedure (import.sh) and its tests
tools/repo/               checks of repository-level invariants, and repin.sh (every lockfile)
tools/lint/               lint aspects that are not a ruleset's own (ESLint)
tools/agent/              launch and cleanup of the agent containers, and their tests
.devcontainer/            the agent container: image, firewall, managed settings, setup document
orca.yaml                 Orca's archive hook (cleans up a removed worktree's container)
MODULE.bazel              Bazel modules and toolchains (one version each)
Cargo.toml                the Cargo workspace: every Rust crate, and every external crate's version
Cargo.lock, cargo-bazel-lock.json   its lockfiles, for Cargo and for Bazel
Cargo.wasm.lock, cargo-bazel-lock-wasm.json   the same for crates built for the browser (copied, not edited)
pnpm-workspace.yaml       the npm workspace: every JavaScript package, and every npm version (its catalog)
package.json, pnpm-lock.yaml   the workspace's root package (ESLint only) and its lockfile
.bazelignore              directories Bazel skips: projects imported whose integration has not started
REPO.bazel                directories Bazel never loads, by pattern (node_modules)
.mise.toml                developer tool versions
.mise.agent.toml          agent tool versions (Node, gh, Claude Code, Codex), read by the agent image only
.specify/                 Spec Kit: constitution, templates, scripts
specs/NNN-<slug>/         spec, plan and tasks per change (created by Spec Kit)
.github/workflows/        ci.yml (required check, no secrets), renovate.yml, heptapedal-publish.yml and
                          heptapedal-release.yml (main and release tags only)
.github/pull_request_template.md   every pull request links its spec
.git-blame-ignore-revs    bulk mechanical commits that blame skips
renovate.json5            dependency update policy
AGENTS.md                 working rules for coding agents (CLAUDE.md points here)
```

Other language-level dependency roots (`go.mod`, `uv.lock`, ...) are added at the root with the first
project that needs them.

## Setup

```sh
mise install   # bazelisk, rust, uv, gitleaks, specify (Spec Kit CLI), ibazel
```

For coding agents, see "Coding agents in containers" below.

## Common commands

```sh
bazel test //...                   # all tests (browser tests included)
bazel build --config=lint //...    # clippy + rustfmt + ESLint
gitleaks git . --log-opts="--all"  # the secret scan CI runs
```

Mutation testing of the Rust unit tests (a report, not a check; `AGENTS.md` says when agents run it):

```sh
tools/mutants/mutants.sh --diff origin/main...  # only the lines the branch changed (commit first)
tools/mutants/mutants.sh -p talknavi-core       # every mutant of one crate (its package name)
```

cargo-mutants (pinned in `.mise.toml`: `mise install`) lists small changes to the code, the mutants.
The script applies each one in turn, runs that crate's tests with `bazel test`, and puts the file back.
Do not edit files while it runs. Each mutant is **caught** (a test failed), **missed** (every test
passed: the tests would not notice that change), **timeout** (the tests ran too long and were stopped)
or **unviable** (it did not build). The results are in `mutants.out/` (not committed): one list per
outcome, `report.json`, and `report.md` for a pull request description. Crates and files that are not
mutated are in `.cargo/mutants.toml`; tests too slow to run for every mutant have the Bazel tag
`no-mutants`. Why it works this way: `specs/020-mutation-testing/`.

### Updating a crate

Every external crate's version is in the root `Cargo.toml`, and nowhere else. After changing a
version there, or a crate's dependencies in its own `Cargo.toml`:

```sh
tools/repo/repin.sh   # refreshes Cargo.lock, Cargo.wasm.lock and both cargo-bazel-lock files
```

Commit the lockfiles with the change; CI fails on a stale one.

Crates built for the browser (heptapedal's `frontend` and its `app` without `ssr`; talknavi's `ui`
and `view`) take their
external crates from a crate universe of their own, because macros run on the build machine and
would otherwise carry the server's features. Its dependencies are named again in `MODULE.bazel`
(`crate_wasm.spec`, names and features only); its versions are those of `Cargo.lock`, which the script
copies to `Cargo.wasm.lock`. Tests check both. Why:
[research.md](specs/012-heptapedal-site-bazel/research.md) (R1).

**Renovate's crate pull requests need this too.** Renovate updates `Cargo.toml` and `Cargo.lock` but
cannot run Bazel, so CI fails until a person or an agent runs the script on the pull request's
branch and pushes the lockfiles. Why:
[research.md](specs/009-heptapedal-bazel-build/research.md) (R1).

### Updating an npm package

Every npm version is in the catalog of the root `pnpm-workspace.yaml`, and nowhere else: a
package's `package.json` writes `"catalog:"`. After changing the catalog, or a package's
dependencies:

```sh
tools/repo/repin.sh   # also refreshes pnpm-lock.yaml, with the pnpm Bazel provides
```

`//tools/repo:npm_versions_test` fails while the catalog or a package's dependencies differ from
what `pnpm-lock.yaml` records, or when a `package.json` writes a version.

A new JavaScript package (for example `projects/foo/web`) needs three more lines, then `repin.sh`:

- its directory under `packages:` in `pnpm-workspace.yaml` (one entry per package, no patterns);
- its `package.json` in `args` and `data` of `npm_versions_test` in `tools/repo/BUILD.bazel` (the
  test fails on a `packages:` entry left out);
- `npm_link_all_packages(name = "node_modules")` in its `BUILD.bazel`, with
  `load("@npm//:defs.bzl", "npm_link_all_packages")`, as in `projects/heptapedal/web/BUILD.bazel`.

Node, pnpm and the packages come with the Bazel build; nothing is installed by hand. Two versions
live outside the catalog and are kept in step by a test: Tailwind's standalone command
(`MODULE.bazel`, used by heptapedal's Leptos side; `//tools/repo:tailwind_version_test`) and the
headless browser of heptapedal's browser tests (`MODULE.bazel`; `//projects/heptapedal/web:e2e`
checks it first). Why: [research.md](specs/017-heptapedal-nextjs-scaffold/research.md).

## Coding agents in containers

Claude Code and Codex CLI run in a container isolated from the host (`.devcontainer/`), one per
host worktree. Their working rules are in [`AGENTS.md`](AGENTS.md). If you run an agent on the
host instead, use a mode that asks before each action. Why it is built this way:
[specs/003-agent-environment](specs/003-agent-environment/).

- **Own clone.** The container never sees your checkout: it clones into a volume, and you receive
  its work through pull requests. Your branches are not switched under you, and `bazel-bin` or
  `node_modules` are not overwritten with Linux builds.
- **Network allowlist.** Outbound connections are limited to the list in
  `.devcontainer/init-firewall.sh` (Anthropic, OpenAI, GitHub, Bazel, crates, npm, mise, PyPI,
  Hugging Face, Google's container registry, Chrome for Testing downloads on
  `storage.googleapis.com`);
  anything else is refused at once. Add hosts there when a build needs one. The list is applied by
  address, resolved when the container starts: a host on shared front ends opens what else they serve
  (`storage.googleapis.com`: all of Google Cloud Storage and other `*.googleapis.com` APIs).
- **Connectors off.** claude.ai connectors (Gmail and the like, tied to the account you log in
  with) are disabled in `.devcontainer/managed-settings.json`; their traffic goes through
  Anthropic, so the firewall would not stop it. WebSearch works, and its queries reach Anthropic
  whatever the firewall says. WebFetch runs in the container, so it fails outside the allowlist.
- **Secrets.** They come from your own `.devcontainer/.env` (never committed; template
  `.env.example`) as environment variables. Your `~/.ssh` and other credentials are not mounted.
  git and `gh` use `GH_TOKEN`, a fine-grained token limited to this repository.
- **Every push is scanned.** A root-owned pre-push hook runs gitleaks on the outgoing commits and
  refuses the push on a finding. The repository is public, so this runs before publication; CI's
  scan comes after.
- **Limits the agent cannot change.** The firewall, the managed settings and instructions, the
  Codex requirements and the git hooks are root-owned in the image.
- **Tools.** Versions come from `.mise.toml` plus `.mise.agent.toml` (Node, `gh`, Claude Code,
  Codex), which only the image reads. Bazel uses the processwrapper sandbox (`/etc/bazel.bazelrc`),
  because the linux-sandbox does not work in the container.

### First setup

1. Create a fine-grained personal access token (github.com → Settings → Developer settings →
   Fine-grained tokens):
   - Repository access: only `shogotsuneto/monorepo-public`.
   - Permissions: Contents read/write, Pull requests read/write, Actions read, Commit statuses read
     (Metadata read is added automatically). **Not** Workflows and **not** Administration: the
     agent then cannot change `.github/workflows/` or settings, and the `main` ruleset keeps it
     off `main`.
   - Expiration: 90 days. To cut access at once, revoke the token.
2. Write it, and the commit identity, into `.devcontainer/.env`:

   ```sh
   cp .devcontainer/.env.example .devcontainer/.env   # fill in GH_TOKEN= and GIT_AUTHOR_* / GIT_COMMITTER_*
   ```

   The agent pushes from your account, so use your GitHub noreply address as the email. Commits
   carry a `Co-Authored-By:` trailer naming the agent.
3. Start Claude Code. The container is created on first use (the first build takes a while). Log
   in the first time; the login stays on a volume.

   ```sh
   npm install -g @devcontainers/cli          # tools/agent/claude.sh uses it to create and start containers
   tools/agent/claude.sh
   ```

   `devcontainer` must be on `PATH` in this repository. This repository's `.mise.toml` sets no
   Node, so if you installed the CLI with a mise-managed Node, make that Node your global one
   (`mise use -g node@<version>`) or run `mise x node@<version> -- tools/agent/claude.sh`.

4. Ask the agent to "set up". It clones, checks that the clone is SHA-256, runs `bazel test //...`,
   and checks `gh` and the Spec Kit CLI.

To use Codex CLI, log in to ChatGPT inside the container the first time. Enable device-code login
in ChatGPT's security settings first, then:

```sh
tools/agent/codex.sh -C . -- login --device-auth
tools/agent/codex.sh -C .
```

The login is kept on the volume `monorepo-public-agent-codex`. To use an API key instead, set
`OPENAI_API_KEY` in `.devcontainer/.env` and recreate the container.

### Daily use

```sh
tools/agent/claude.sh                    # new Claude Code conversation, where you are on the host
tools/agent/claude.sh -c                 # returns to the conversation last opened in this worktree
tools/agent/claude.sh -r                 # chooses from the conversations of all worktrees
tools/agent/claude.sh -C projects/foo    # opens the given directory
tools/agent/claude.sh -h                 # all options
tools/agent/codex.sh -C projects/foo     # Codex CLI in the given directory
tools/agent/codex.sh -- resume --last    # resume Codex's last conversation
```

- The scripts start the worktree's container with `devcontainer up` if it is missing or stopped
  (the firewall is re-applied on every start), and otherwise open it directly. Use
  `devcontainer up` yourself only to recreate a container:
  `devcontainer up --workspace-folder . --remove-existing-container`. Do that after changing
  `.devcontainer/` (including `agent-bootstrap.md`), `.mise.agent.toml` or `.devcontainer/.env`:
  existing containers keep their old image and settings until recreated.
- Claude Code runs in auto mode: instead of asking each time, a classifier reviews each action and
  stops risky ones (deleting, sending things out, following instructions from fetched pages). When
  it stops, read the reason and decide. Bypass mode is disabled in the container. The classifier's
  rules are `autoMode` in `.devcontainer/managed-settings.json`; inside the container,
  `claude auto-mode config` shows them as applied.
- On the host, bypass mode is disabled for this repository too (`.claude/settings.json`). Your own
  `.claude/settings.local.json` or `--settings` can lift it, so this only guards against mistakes;
  to enforce it, put the same key in your host's managed settings.
- Codex CLI runs with the `monorepo_public_agent` permission profile and `on-request` approvals: it
  can write the work tree and the build caches, and actions outside its sandbox (network, for
  example) go through automatic review. The container's firewall applies either way.
  `/etc/codex/requirements.toml` rules out full access, turning approvals off, apps, plugins and
  external MCP servers, and limits web search to cached results.
- Opened in a directory, an agent reads the `AGENTS.md` / `CLAUDE.md` files from there upwards.
  Bazel handles `//...` from any directory.
- The agents' logins and Bazel's repository and disk caches (plus the pnpm store) are shared by all
  containers (`monorepo-public-agent-claude`, `-codex`, `-shared-cache`), so a recreated container
  needs no new login and rebuilds from cache.
- Claude Code's conversations are shared by all containers too, and stay when a worktree is removed.
  `claude.sh` names a new one after the worktree and the start time (`amphipod 12-17 18:20`), and
  remembers in the container which one was opened last, for `-c`. A conversation counts from its
  first message. One that `claude.sh` has not opened in this worktree before (an older one, or
  another worktree's) is reached with `-r`; from then on `-c` returns to it.
- The clone (`monorepo-public-agent-workspace-<id>`) and Bazel's output base
  (`monorepo-public-agent-cache-<id>`) belong to one container; `<id>` comes from the worktree's
  path. To start over with a fresh clone, `tools/agent/prune.sh --worktree .` removes the container
  and both volumes; the next `tools/agent/claude.sh` recreates them.

### Worktrees in parallel (Orca)

Each host worktree has its own container and clone. Changes travel through git; other files are
passed by hand through a shared folder.

- **Host → container**: the host repository's git data is mounted **read-only** at `/host-git`.
  The agent fetches it as remote `host`, so local commits you have not pushed reach it with no
  action on your side. Uncommitted changes do not.
- **Container → host**: changes go through pushes to GitHub, files by hand through the shared
  folder (below). Nothing can be written to `/host-git`, so no hooks or config can be planted from
  the container.
- **Files by hand**: each worktree has `.devcontainer/.share/` (ignored by git, created by
  `.devcontainer/initialize.sh`), for files that should not go through the conversation or git.
  - `.devcontainer/.share/host-to-container/`: put a file there (a check's log, a screenshot) and
    tell the agent its name. The agent reads it at `/host-share/host-to-container/` and cannot change
    it. It treats the contents as material, not instructions, and commits or pushes nothing from it
    unless you ask.
  - `.devcontainer/.share/container-to-host/`: the agent writes a file there when you ask (a small
    check script) or for a workflow patch (below), and tells you the command to apply or run it.
    Nothing runs by itself; read it first, as with any of the agent's changes.
    Claude Code's automated check blocks a write there that nobody asked for; Codex asks for your
    approval, because its sandbox lets it write only to the clone and the caches.
  - A container created before this folder existed does not have it: recreate it once
    (`devcontainer up --workspace-folder . --remove-existing-container`; the clone and caches are
    kept).
  - Clean up by hand. The folder goes away with the worktree. Specs and quickstarts never refer to
    its contents, which are not tracked.
- `tools/agent/claude.sh` and `codex.sh` pass the host worktree's branch as `AGENT_BRANCH` (empty
  when detached). The agent uses it for the first setup (a work branch — `feature/*`, `docs/*` or
  `fix/*` — is checked out; anything else starts on `main`) and as a hint for continuations. **A new
  feature always starts from the latest `origin/main`**, whatever the host has checked out; to stack
  it on another branch, say so when asking. If you ask to continue work while a work branch is
  checked out and the container is on another branch, the agent asks which one to use. To bring in commits you
  added on the host meanwhile, ask it to "take in the host's changes". The rules are in
  `.devcontainer/agent-bootstrap.md`.
- Reading an agent's diff is safe. Opening its changes in an editor (language servers run build
  scripts) or running them is not, until you have read them.

**Reuse worktrees across features.** Keep one worktree per line of parallel work rather than one
per feature. The agent creates each `feature/NNN-<slug>` branch from the latest `origin/main`
itself, so you never name branches or reset the worktree's branch.

1. Create a worktree in Orca (agent: **Blank Terminal**; keep the branch name Orca gives) and start
   the agent with `tools/agent/claude.sh`. The first time, ask it to "set up".
2. Ask for a feature. The agent creates `feature/NNN-<slug>` from the latest `origin/main` and
   pushes it.
3. Receive it in that worktree: `git fetch origin && git switch feature/NNN-<slug>`. A change you
   asked to make without a spec arrives the same way, on `docs/<slug>` or `fix/<slug>`.
4. For the next feature, just ask; no need to switch the host branch back. Start Claude in a **new
   conversation** (`tools/agent/claude.sh` without `-c`, which would return to the previous
   feature's).

Orca settings (per person, outside the repository):

- Settings → Agents → Agent Permissions: **Manual** (with Yolo, Orca starts Claude on the host
  with `--dangerously-skip-permissions`).
- When creating a worktree of this repository, choose **Blank Terminal** as the agent (the default
  agent is a setting shared by all repositories).

### Changing `.github/workflows/`

The agent's token has no Workflows permission, so GitHub refuses a push whose new commits change
`.github/workflows/`. This is deliberate: a workflow runs with the repository's `GITHUB_TOKEN`
(and any secret added later), so CI is changed and pushed by a person. It does not come up often:
builds and tests are Bazel targets, so `ci.yml` only calls `bazel test //...`, and action version
bumps are applied by hand too (`renovate.json5`).

1. Let the agent make the rest of the change and push it as usual. It keeps the workflow edit out
   of what it pushes and writes it as a patch in the shared folder instead
   (`.devcontainer/.share/container-to-host/`, see "Files by hand"), naming the files it changes.
2. On the host, check out the branch, read the patch, apply it
   (`git apply .devcontainer/.share/container-to-host/<name>.patch`) and push it with your own
   credentials (SSH, or a token with the `workflow` scope).
3. Ask the agent to pull the branch. It can keep pushing on top, as long as its own new commits
   leave `.github/workflows/` alone. A merge that brings in workflow changes from `main` can be
   refused too: rebase instead, or push that merge yourself.

Do not add Workflows to the agent's token: every container shares it until it expires.

### Cleanup (`tools/agent/prune.sh`)

Removing a worktree leaves its container and volumes behind.

- **Removed in Orca**: the archive hook in `orca.yaml` runs `tools/agent/prune.sh --worktree "$PWD"`
  first, removing the worktree's container and volumes. If the container's clone has uncommitted
  changes, commits not on GitHub, or stashes, the hook fails and **Orca stops the removal**. Push
  first, or, if the work can go, accept the failure in Orca and remove the container with
  `prune.sh --force`.
  - Orca reads `orca.yaml` from the main checkout, so keep the main worktree on a recent `main`.
  - Orca asks you to approve the command the first time. With Orca's CLI, pass `--run-hooks`.
  - The hook runs the `prune.sh` of the version the worktree has checked out. On a branch older
    than the cleanup script it fails; switch to a recent version first
    (`git switch --detach origin/main`).
- **Removed some other way** (`git worktree remove`, Orca's Workspace Cleanup), or forgotten: run
  from any worktree

  ```sh
  tools/agent/prune.sh              # removes containers of removed worktrees; skips those with work, with the reason
  tools/agent/prune.sh --volumes    # also removes orphaned volumes (only listed by default)
  tools/agent/prune.sh --force      # removes despite work; run without it first and read why things were skipped
  ```

Shared volumes (logins and caches) are never removed. Containers of other clones of this
repository are only listed. The volumes of other repositories' agent containers are never touched.

## Importing a project

A project comes in as **files only**: the tracked files of one commit of its source repository are
copied into `projects/<name>/` as one commit here. Its history stays in the source repository. Why,
and what was rejected: [specs/005-import-procedure](specs/005-import-procedure/).

The order matters, because a push publishes the files at once and for good:

1. **Spec first.** Each import is its own spec, on `feature/NNN-<name>-import`. It is written and
   pushed in a draft pull request without the files, and a person approves it. The approval is the
   decision to publish the project.
2. **Draft the rules on the host**, from the root of a checkout of that branch, with gitleaks and
   perl installed (`mise install`). An agent on the host (in a mode that asks before each action)
   or the person runs:

   ```sh
   tools/import/import.sh --source https://github.com/<owner>/<repo> --commit <rev> \
     --name <name> --visibility private --draft-rules <dir outside the checkout>
   ```

   It runs the import's steps up to the review list and writes no project. Instead it writes two
   rule files into the directory, and prints which file, line and location each drafted line covers,
   never a drafted string:
   - `secrets.tsv`: each secret-scan finding replaced by `REDACTED`. **No one opens it**: agents
     are denied reading it (`.claude/settings.json`, `AGENTS.md`);
   - `rules.tsv`: for a private source, its URL forms replaced by this repository's URL;
     exclusions, in force, of files named like credentials or personal data and of findings that
     cannot be a rule; notes on files where a single name of the source (host, owner, repository)
     is left. The agent or person reads it and corrects it: delete an exclusion's two lines to keep
     the file, add a rule for a concern the draft could not settle.
3. **Import on the host**: the person runs the import in their own terminal, with the rule files in
   the order the draft printed (the secret file first). An agent may prepare the command as one line
   to paste, but never passes `--reviewed` or answers the prompt:

   ```sh
   tools/import/import.sh --source https://github.com/<owner>/<repo> --commit <rev> \
     --name <name> --visibility private --rules <dir>/secrets.tsv --rules <dir>/rules.tsv
   ```

   The script makes no change until you confirm. It copies the files byte for byte from a bare
   clone, applies the rules, if any (below), and scans the result with the pinned gitleaks,
   ignoring any scanner configuration the source brings. It then lists every file with its size
   and review markers (binary, large, names that suggest credentials or personal data, inert CI
   files, agent instructions, replaced, renamed), every entry left out with the reason, and asks
   you to confirm. Only then does it write `projects/<name>/`, its `ORIGIN` record, the mark below,
   and one commit. Options and output:
   [contracts/import-cli.md](specs/005-import-procedure/contracts/import-cli.md), with the rules in
   [specs/007-import-replacement/contracts/import-cli.md](specs/007-import-replacement/contracts/import-cli.md),
   and the draft mode and several rule files in
   [specs/008-import-rule-drafts/contracts/import-cli.md](specs/008-import-rule-drafts/contracts/import-cli.md).
4. **Push** the branch from the host. Work on it continues in the agent container.
5. **Integrate** as the project's next work, in its own spec: move it onto the root dependency
   versions and build it with Bazel. Import and integration are separate pull requests, so the
   copied files can be reviewed apart from the changes that adapt them.

- **A scan finding or a review concern** is fixed in the copy, not in the source, with rule files
  kept outside the checkout and passed with `--rules` (several may be given, applied in the order
  given; the draft mode writes them). One rule per line, fields separated by a TAB:
  `replace<TAB><string><TAB><value>` replaces every occurrence of a fixed string in file contents,
  paths and symlink targets; `exclude<TAB><path>` leaves out one entry of the commit. Rules are named
  `<file name> line <N>` in the output, never by their strings; two rule files may not share a name.
  A rule whose string occurs only in entries an exclude rule leaves out is accepted. The scan and
  the review see the result.
  A binary file holding a string is left out; a rewritten path that is already taken gets a `~2`
  suffix. Fixing the source and importing a new commit remains possible.
- **Left out without a rule**: submodules, Git LFS pointer files (the commit holds pointers, not
  content), symlinks pointing outside the project and a top-level `ORIGIN`. Each is listed before
  you confirm and recorded in `ORIGIN`.
- **The source is frozen at import.** From the import commit on, the project is developed here only.
  Finish work planned in the source before importing. Afterwards, archive the source rather than
  delete it: it holds the only copy of the history. A re-import of later source changes is not
  provided; it would need a spec of its own.
- **Private sources** may be imported (`--visibility private`). Their location is never written
  here: `ORIGIN` and the commit say `not recorded: private source`, and the history is
  `not readable here`. Use `--history not-reachable` for a public source that will not be kept.
- **`ORIGIN`** names the source, the full commit ID, the import date and where the earlier history
  is. When the copy differs from that commit, it also lists every `replaced:`, `renamed:` and
  `excluded:` path (paths only: no strings, reasons or counts), and the commit message says so.
  These lines describe the copy as imported: later changes to the files do not update them, and
  `ORIGIN` is not edited after the import.
  A project created here holds only `source: created in this repository`.
  `//tools/repo:projects_test` checks every project's record:
  [contracts/origin-record.md](specs/005-import-procedure/contracts/origin-record.md) and
  [its additions](specs/007-import-replacement/contracts/origin-record.md).
- **Releases** made here are tagged `<name>/vX.Y.Z`. The source's old tags stay in the source.
  heptapedal's are published by a workflow when the tag is pushed
  ([its deploy README](projects/heptapedal/deploy/README.md#cutting-a-release)).

### Projects not yet integrated

A freshly imported project is listed here and marked by a `projects/<name>` line in `.bazelignore`.
Bazel does not load it, and the checks on file contents skip it. The secret scan and the `ORIGIN`
check still cover it.

Integration may take several pull requests. The first removes the `.bazelignore` line, so that Bazel
loads the project, and its entry here then says what is still missing (`; missing: ...`). The last
removes the entry. Until then, the project gets no changes other than its integration and fixes that
keep it publishable. `//tools/repo:projects_test` checks this list against `.bazelignore`.

<!-- not-yet-integrated:start -->
<!-- not-yet-integrated:end -->

## How changes are made

Every change goes through Spec Kit — specify → clarify → plan → tasks → analyze → implement — on a
`feature/NNN-<slug>` branch. Before the spec, the agent shares a short plain picture of the change in
the conversation; before implementing, it opens a draft pull request and asks for a go-ahead. The
go-ahead is permission to start, not approval of the documents: any decision can be changed later,
and what the agent decided without asking is recorded in the pull request. Work that can only be done
after the merge is tracked in an issue. A person merges. Two exceptions skip the spec, with the pull request as their
record: dependency updates opened by the update bot, and documentation-only changes or minor fixes a
person explicitly asks to make without a spec (on a `docs/<slug>` or `fix/<slug>` branch). Details
are in [`AGENTS.md`](AGENTS.md).

## Where decisions are recorded

There are no ADRs. Each change's spec and plan under `specs/NNN-<slug>/` record what was decided,
why, and what was rejected. To find the decision behind a piece of code, start from the code:
`git blame` → commit → pull request (merged with a merge commit, so it stays in the history) → spec.
The most recent change is the current decision. For a dependency update or a change made without a
spec, the trail ends at its pull request, which says why there is no spec. For a line of an
imported project whose last change is the import commit, the trail continues in the source
repository at the commit its `ORIGIN` names, or ends there if `ORIGIN` says the history is not
readable here. Details are in [`AGENTS.md`](AGENTS.md) ("Decisions and how to find them").

## Roadmap

| Phase | Content | Status |
|---|---|---|
| 0 | Foundation: principles, Spec Kit, Bazel skeleton, CI, Renovate | done |
| — | Decision records without ADRs ([specs/001-decision-records](specs/001-decision-records/)) | done |
| 1 | Agent environment: isolated Dev Container per worktree, Orca integration ([specs/003-agent-environment](specs/003-agent-environment/)) | done |
| 2 | Import procedure: files only into `projects/<name>/`, pre-import scan, `ORIGIN` record, tag prefixes ([specs/005-import-procedure](specs/005-import-procedure/)) | done |
| 3 | First project: heptapedal (Rust / Leptos) — import ([specs/006-heptapedal-import](specs/006-heptapedal-import/)), Bazel build, images, release | import done; built, tested and run with Bazel ([specs/009-heptapedal-bazel-build](specs/009-heptapedal-bazel-build/), [specs/012-heptapedal-site-bazel](specs/012-heptapedal-site-bazel/)); image built by Bazel, local cluster ([specs/015-heptapedal-image-bazel](specs/015-heptapedal-image-bazel/)); image and chart published, releases from tags ([specs/016-heptapedal-publish](specs/016-heptapedal-publish/)); not yet: the embeddings image |
| — | talknavi, created here: a macOS app that shows a meeting as labelled transcript lines ([specs/014-talknavi-transcript](specs/014-talknavi-transcript/)) | in progress |
| … | Further projects, each through its own import spec | — |

## License

Unless a project's directory contains its own `LICENSE`, the contents of this repository are
licensed under the [MIT License](LICENSE).
