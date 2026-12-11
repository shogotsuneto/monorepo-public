# AGENTS.md

Working rules for coding agents. For layout and background, see `README.md`.
Principles, and the reasons behind them, are in `.specify/memory/constitution.md`.

## This repository is public

Everything you push — commits, branches, pull requests, comments — is public immediately and cannot
be fully withdrawn. Write all of it in English. Never put secrets, personal data, or content from
private sources into it.

## Where to run

- Until the agent Dev Container lands (planned), run agents on the host in a mode that asks for
  confirmation on each action. Bypass mode is disabled in `.claude/settings.json`.

## Development workflow (Spec Kit)

Every change follows [Spec Kit](https://github.com/github/spec-kit) (on trial: no exceptions,
relaxed if it proves too heavy). Documentation fixes and dependency updates go through it too;
their spec and plan can be short.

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
6. Mark the pull request ready for review, linking the spec and stating what was and was not verified.

- When `AGENTS.md` and the constitution disagree, ask a human.
- `specs/` is a per-feature record: do not rewrite it after merge; a changed requirement gets a new spec.
- Use only the Spec Kit extensions and presets bundled with the CLI (such as `git`). Ask a human
  before adding one from the catalog.
- Do not use the git extension's auto-commit (`auto_commit` in `.specify/extensions/git/git-config.yml`),
  and do not run `/speckit-git-commit` when offered as an optional hook. Commit by the rules under "Git and pull requests".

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
- Tools: pin in `.mise.toml`. Bazel modules and toolchains: `MODULE.bazel`.
- The Rust version is written twice, in `.mise.toml` (IDE/cargo) and `MODULE.bazel` (Bazel); a test keeps them equal.
- Finish with `bazel build //...` to refresh `MODULE.bazel.lock`, and commit every lockfile.
- Never commit generated code.

## Git and pull requests

- Never push to `main`. Branches are `feature/NNN-<slug>` as created by `/speckit-specify`
  (use the same form when creating one by hand).
- Commit messages: English, imperative mood (`Add ...`, `Fix ...`), with the reason in the body.
- Open pull requests with `gh pr create --base main` (draft first, per the workflow above). Title and body in English:
  what changed, what was verified, and what was not.
- A human merges. Check that the pull request's CI passed (`gh pr checks`) and report it.
