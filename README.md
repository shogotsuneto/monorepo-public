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
4. **Publishable by design.** Everything here, history included, is public. Imported histories are
   scanned first; workflows a pull request can trigger hold no secrets.
5. **Generated code is not committed; lockfiles are.**
6. **Test first.**

## Layout

```
projects/<name>/          one directory per project, imported with its history
tools/repo/               checks of repository-level invariants
MODULE.bazel              Bazel modules and toolchains (one version each)
.mise.toml                developer tool versions
.specify/                 Spec Kit: constitution, templates, scripts
specs/NNN-<slug>/         spec, plan and tasks per change (created by Spec Kit)
.github/workflows/        ci.yml (required check, no secrets), renovate.yml
.github/pull_request_template.md   every pull request links its spec
.git-blame-ignore-revs    bulk mechanical commits that blame skips
renovate.json5            dependency update policy
AGENTS.md                 working rules for coding agents (CLAUDE.md points here)
```

Language-level dependency roots (`Cargo.toml`, `pnpm-workspace.yaml`, `go.mod`, ...) are added at
the root with the first project that needs them.

## Setup

```sh
mise install   # bazelisk, rust, uv, gitleaks, specify (Spec Kit CLI)
```

## Common commands

```sh
bazel test //...                   # all tests
bazel build --config=lint //...    # clippy + rustfmt
gitleaks git . --log-opts="--all"  # the secret scan CI runs
```

## How changes are made

Every change goes through Spec Kit — specify → clarify → plan → tasks → analyze → implement — on a
`feature/NNN-<slug>` branch, with the spec and plan reviewed in a draft pull request before
implementation. A person merges. Details are in [`AGENTS.md`](AGENTS.md).

## Where decisions are recorded

There are no ADRs. Each change's spec and plan under `specs/NNN-<slug>/` record what was decided,
why, and what was rejected. To find the decision behind a piece of code, start from the code:
`git blame` → commit → pull request (merged with a merge commit, so it stays in the history) → spec.
The most recent change is the current decision. Details are in [`AGENTS.md`](AGENTS.md)
("Decisions and how to find them").

## Roadmap

| Phase | Content | Status |
|---|---|---|
| 0 | Foundation: principles, Spec Kit, Bazel skeleton, CI, Renovate | done |
| — | Decision records without ADRs ([specs/001-decision-records](specs/001-decision-records/)) | done |
| 1 | Agent environment: isolated Dev Container, worktree threads, Orca integration | planned |
| 2 | Import procedure: history rewrite into `projects/<name>/`, pre-import scan, tag prefixes | planned |
| 3 | First project: heptapedal (Rust / Leptos) — import, Bazel build, images, release | planned |
| … | Further projects, each through its own import spec | — |

## License

Unless a project's directory contains its own `LICENSE`, the contents of this repository are
licensed under the [MIT License](LICENSE).
