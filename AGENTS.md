# AGENTS.md

Working rules for coding agents. For layout and background, see `README.md`.
Principles, and the reasons behind them, are in `.specify/memory/constitution.md`.

## This repository is public

Everything you push — commits, branches, pull requests, comments — is public immediately and cannot
be fully withdrawn. Write all of it in English. Never put secrets, personal data, or content from
private sources into it.

## Where to run

- Run in the agent container: `tools/agent/claude.sh` or `tools/agent/codex.sh` from the host
  (README "Coding agents in containers"). Rules that apply only there (setup, branches, pushes)
  are in `.devcontainer/agent-bootstrap.md`, which the container installs as instructions both
  agents always read.
- On the host, run agents only in a mode that asks for confirmation on each action. Bypass mode is
  disabled in `.claude/settings.json`.
- Never read, print or commit `.devcontainer/.env` (each person's credentials). Reading it is
  denied in `.claude/settings.json`; in the container, its values are environment variables:
  never print them either.

## Development workflow (Spec Kit)

Every change follows [Spec Kit](https://github.com/github/spec-kit) (on trial; relaxed if it
proves too heavy). Documentation fixes go through it too; their spec and plan can be short.
The one exception is dependency update pull requests opened by the update bot (Renovate): the
pull request is their record. If an update needs more than the version bump (code adapting to a
breaking release), that work goes through a spec.

1. `/speckit-specify` writes the spec. It creates a `feature/NNN-<slug>` branch and `specs/NNN-<slug>/`.
   Push right away with `git push -u origin HEAD` to claim the number against parallel work.
   Put the project name in the slug when the change concerns one project (for example `004-heptapedal-import`).
2. `/speckit-clarify` asks a human about ambiguities. Never fill them in by guessing; leave
   undecided points in the spec as open.
3. `/speckit-plan` → `/speckit-tasks` → `/speckit-analyze`. Fix the inconsistencies analyze finds
   before moving on.
4. Open a draft pull request and ask a human to review the spec and plan. Do not implement before approval.
5. `/speckit-implement`. Afterwards run the checks under "Build and test", and confirm `tasks.md`
   matches what was implemented.
6. Mark the pull request ready for review. Its description follows `.github/pull_request_template.md`.

- When `AGENTS.md` and the constitution disagree, ask a human.
- `specs/` is a per-feature record: do not rewrite it after merge; a changed requirement gets a new spec.
- Use only the Spec Kit extensions and presets bundled with the CLI (such as `git`). Ask a human
  before adding one from the catalog.
- Do not use the git extension's auto-commit (`auto_commit` in `.specify/extensions/git/git-config.yml`),
  and do not run `/speckit-git-commit` when offered as an optional hook. Commit by the rules under "Git and pull requests".

## Decisions and how to find them

There are no ADRs, and specs do not keep "supersedes" links to each other.

- **Where a decision is written**: in the spec and plan of the change that makes it. The decision,
  its rationale and the alternatives rejected go in the plan's `research.md`. Specs are not edited
  after merge.
- **How to find one**: start from the implementation. The most recent change to a line is the
  current decision for it.
  1. `git blame <file>` → the commit that last changed the line.
  2. Commit → pull request:
     - on GitHub: the commit page lists it (`gh api repos/{owner}/{repo}/commits/<sha>/pulls`);
     - with git only: `git log --merges --ancestry-path --reverse <sha>..origin/main --format='%h %s' | head -1`
       prints the merge commit, whose subject names the pull request and the `feature/NNN-<slug>` branch.
  3. The branch name is the spec directory, `specs/NNN-<slug>/`, and the pull request description links it.
  A line from a dependency update ends at that update's pull request. A line from an imported
  project's history ends at that project's own records.
- **Pointer comments**: where a reader would ask "why is it like this?", leave a short comment at
  that place naming the spec directory or a file in it (for example `see specs/NNN-<slug>/research.md`,
  with the real number). When a later change edits that code, update the comment in the same diff.
  `bazel test //...` fails on a reference to a spec path that does not exist (`//tools/repo:repo_spec_refs_test`).
- **Current state**: `README.md`, `AGENTS.md` and each project's README describe how things are now.
  Update them in the same pull request as the change that alters them.
- **Bulk mechanical changes** (reformatting, renames, moves of many lines with no change in behaviour):
  make them a commit of their own, and list its full ID in `.git-blame-ignore-revs` in a later commit
  of the same pull request, so blame skips it.
- **Imported projects**: their existing ADRs or decision records stay as they are, as history. New
  decisions about them go through specs here.

## Build and test

Bazel decides. `//...` works from any directory.

```sh
bazel test //...                    # all tests
bazel build --config=lint //...     # clippy + rustfmt
```

Run at least both before calling a change done (CI runs the same).

## Projects

- Each project lives under `projects/<name>/`. Keep its Bazel targets visible only inside the
  project unless a target is deliberately shared.
- Do not put project code at the root. The root holds toolchains, dependency versions, CI, agent
  tooling and checks.
- Importing a project (bringing its history in) has its own procedure and is always its own spec.

## Dependencies and lockfiles

One version of each external dependency for the whole repository (constitution II).

- Rust: add to the root `Cargo.toml` `[workspace.dependencies]`; in crates write `foo.workspace = true`; then `cargo update -w`.
- Tools: pin in `.mise.toml`; tools only the agent container needs, in `.mise.agent.toml`. Bazel modules and toolchains: `MODULE.bazel`.
- The Rust version is written twice, in `.mise.toml` (IDE/cargo) and `MODULE.bazel` (Bazel); a test keeps them equal.
- Finish with `bazel build //...` to refresh `MODULE.bazel.lock`, and commit every lockfile.
- Never commit generated code.

## Git and pull requests

- Changes to `.github/workflows/` are pushed by a person, not by an agent in the container (README
  "Changing `.github/workflows/`").
- Never push to `main`. Branches are `feature/NNN-<slug>` as created by `/speckit-specify`
  (use the same form when creating one by hand).
- Commit messages: English, imperative mood (`Add ...`, `Fix ...`), with the reason in the body.
- Open pull requests with `gh pr create --base main` (draft first, per the workflow above). Title and body in
  English, following `.github/pull_request_template.md`: the link to the spec directory, what changed,
  what was verified, and what was not.
- Link the spec directory on `main`, not on the feature branch:
  `https://github.com/shogotsuneto/monorepo-public/tree/main/specs/NNN-<slug>`. Feature branches are
  deleted after merge, so a branch link breaks exactly when readers start arriving from the history.
  The link answers 404 until the merge; reviewers read the spec in the pull request's changes.
- A human merges, with a merge commit (squash and rebase merges are disabled). This keeps the
  branch's commits and the pull request in the history, which is how decisions are found.
  Check that the pull request's CI passed (`gh pr checks`) and report it.
