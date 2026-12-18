<!--
Sync Impact Report
- Version: 2.2.0 → 2.3.0 (MINOR: a rule of "Development Workflow" materially changed)
- Changed: Development Workflow (a human gives the go-ahead before implementation starts; it is
  permission to start, not approval of the spec or the plan)
- Templates: spec, plan and tasks templates unaffected
- Follow-up: AGENTS.md, README.md, .devcontainer/agent-bootstrap.md and the pull request template
  updated in the same change (specs/013-go-ahead-and-followups)
-->
# monorepo-public Constitution

This document states the principles every change in this repository follows, and why.
Commands and step-by-step procedures live in `AGENTS.md` (how to work) and `README.md`
(layout and background), not here.

This repository gathers otherwise unrelated projects (applications, infrastructure, coursework,
libraries) into one public monorepo. The principles below are written so that any project can be
brought in: none of them may assume that a kind of project will stay outside.

## Core Principles

### I. Bazel Is the Source of Truth

Whether a change builds and passes its tests is decided by Bazel (`//...`). Running Cargo, Go,
pnpm, uv or any other tool outside Bazel is a convenience for IDEs and local iteration; a change
that passes there but not under Bazel is not done. CI builds and tests the same targets the same way.

- A change is complete when `bazel test //...` and the lint configuration build pass.
- New code and new tools are added as Bazel targets. A procedure that exists only outside Bazel
  is never the reference.
- Where a build step cannot yet run inside Bazel's sandbox, it may run as an explicitly marked
  exception (for example a `no-sandbox` action), with the reason and the way out written in the plan.
- A freshly imported project is not yet built by Bazel: it is excluded from `//...` until its
  integration, which is that project's next work. This exception is temporary, and the projects in
  this state are listed in the README.

**Rationale**: the projects here use different languages and toolchains. Checking each with its own
tool lets "works on my machine" disagree across language boundaries. One dependency graph and one
cache give people, agents and CI a single way to check the same thing.

### II. One Version Rule, Repository-Wide

Every external dependency has exactly one version across the whole repository, not per project.
The root is the only place a version is written:

- Rust crates: the root Cargo workspace (`[workspace.dependencies]`, `Cargo.lock`)
- npm packages: the root pnpm catalog (`pnpm-workspace.yaml`, `pnpm-lock.yaml`)
- Python packages: the root uv workspace (`uv.lock`)
- Go modules: the root `go.mod`
- Bazel modules and toolchains: `MODULE.bazel`
- Developer tools: `.mise.toml`

Projects reference those versions (`foo.workspace = true`, `"catalog:"`) and never pin their own.

- Two versions of one dependency must never coexist by accident.
- Where a second version is unavoidable (a migration window, an incompatible consumer), use an
  explicit mechanism — a renamed Cargo dependency, a named pnpm catalog — and record why and until when.
- Bringing a project in means moving it onto the root versions. Conflicts are resolved in that
  project's integration spec, normally by upgrading the project. Between its import and its
  integration, a project keeps its own pins: a temporary exception, listed in the README, that ends
  with its integration, its next work.

**Rationale**: this is deliberate pressure, not an accident of tooling. One version means a single
update — usually proposed by Renovate — reaches every project at once, and a project that lags
behind is the one that has to move. Versions that drift per project are exactly the quiet decay
this repository exists to prevent. Type and behaviour mismatches surface in one full build and test
instead of at integration time, and an update is reviewed once.

### III. Projects Are Self-Contained in Code, Shared in Versions

Each project lives under `projects/<name>/` with its own README and licence. Its Bazel targets are
visible only inside the project by default. A dependency from one project to another goes through
an explicitly shared library with explicit visibility, never through reaching into another
project's internals.

- The root holds shared infrastructure only: toolchains, dependency versions, CI routing,
  agent environment, security checks. It holds no project's code.
- How a project defines its internal contracts (protobuf or otherwise) is decided per project.
  A project that uses protobuf keeps its published contracts backward compatible and versions
  breaking changes as a new package.
- A project is imported as the files of one commit of its source repository, not with its history.
  The history stays in the source, and the project records where it came from (`ORIGIN`: the source
  and the commit). Its own release tags are prefixed with its directory (`<name>/vX.Y.Z`).

**Rationale**: the projects are mostly unrelated. Keeping their code apart while sharing their
versions and tooling gives the leverage of a monorepo — one build, one update stream, one workflow —
without coupling the projects to each other. A project's boundary stays visible enough that it
could be moved out again, at the cost of re-resolving its dependencies.

### IV. Publishable by Design

This repository is public. Anything committed, including history, is published the moment it is pushed.

- Before a project is imported, the files to be copied are scanned for secrets (gitleaks) and
  reviewed for personal data and material that may not be published. What cannot be published is
  removed in the source, replaced or left out in the copy by the import procedure, or the project
  is not imported. The scan and review cover the files as they will be published, and the import
  record names every file that differs from the source.
- No design may depend on any part of the repository staying private.
- Workflows that a pull request can trigger hold no secrets and no deployment environment.
  Credentials live only in workflows that run on `main` or on release tags, behind environments
  with branch restrictions.
- Everything published on GitHub — code, documentation, specs, commit messages, pull requests —
  is written in English.

**Rationale**: a public repository with deploying projects is only safe if "a pull request cannot
change anything" is true by construction, and if nothing secret ever reaches the history, where it
cannot be withdrawn.

### V. Generated Code Is Not Committed; Lockfiles Are

Code generated from definitions (protobuf and the like) is produced by Bazel at build time and
never committed. Every lockfile — `MODULE.bazel.lock`, `Cargo.lock`, `pnpm-lock.yaml`, `uv.lock`,
`go.sum` — is committed and updated in the same change as the dependency. CI fails on a stale lockfile.

**Rationale**: committed generated code can drift from its definition and buries reviews in noise.
Committed lockfiles make every build resolve the same dependencies, and their diffs show how far a
dependency change reaches.

### VI. Test First

A change that adds or alters behaviour first adds a test for that behaviour and confirms it fails,
then implements. Acceptance criteria in a spec are written so that a test can check them.

**Rationale**: a failing test states concretely what "done" means before the implementation starts,
keeps spec and implementation traceable, and lets an agent's work be checked mechanically.

## Development Workflow

Every change goes through Spec Kit: specify → clarify → plan → tasks → analyze → implement.
Small changes are not exempt unless a human asks for the exception below; otherwise their spec and
plan are simply short.

- A human gives the go-ahead before implementation starts. It is permission to start, not approval
  of the spec or the plan: every decision in them stays open to change, and they are a record, not an
  agreement.
- Ambiguity is never filled in by guessing; what cannot be decided stays in the spec as open.
- `specs/` is a record per feature and is not rewritten after merge. A changed requirement gets a new spec.
- Only the Spec Kit extensions and presets bundled with the CLI are used.
- Decisions are recorded in the spec and plan of the change that makes them; there are no ADRs.
  Finding the decision behind something starts from the implementation and follows its history to
  the pull request and the spec. The most recent change is the current decision.
- The first exception to Spec Kit is dependency update pull requests opened by the update bot: the
  pull request (release notes and diff) is their record. Any change beyond the version bump, such
  as adapting code to a breaking release, goes through a spec.
- The second exception is a documentation-only change or a minor fix that a human explicitly asks to
  make without a spec. The pull request is its record: its description says that no spec was
  written, quotes the request, and says why the change qualifies.
  - Documentation-only: READMEs, comments, and wording or broken links in documents that hold rules
    (`AGENTS.md`, the agent container's instructions and auto-mode context, the pull request
    template, `CLAUDE.md`). Never this constitution, never merged `specs/`, and never a change to
    what a rule says: rules are decisions, and decisions are recorded in specs.
  - Minor fix: brings the code back to what a merged spec, or its evident intent, already says (a
    typo, a wrong path, an obvious bug). It changes no requirement and makes no new decision.
  - An agent never chooses this exception on its own. If the work turns out to need a decision, it
    stops and moves to a spec. The human who merges confirms that the change qualifies; one that
    does not is moved to a spec instead of being merged.

**Rationale**: agreeing on what to build before building it finds mistakes while they are cheap,
and keeping specs as history answers "why is it like this" later. The exceptions are kept few and
narrow, and each still leaves its record in a pull request a person reviews; the trial rules are
relaxed where practice shows them to be too heavy, as it did for small documentation changes and
fixes, where a spec only repeated the pull request. External extensions add steps and scripts an
agent executes, so only reviewed ones are used. Separate decision records need someone to decide
when to write one and to mark old ones as replaced, which a small repository does not keep up; a
trail that starts from the code needs no such bookkeeping. An automatic dependency bump has no
design to agree on in advance, so a spec would only repeat the pull request.

## Roles of People and Agents

- Changes enter through a working branch and a pull request. Nobody pushes directly to `main`.
- A human merges. An agent checks CI and reports the result.
- Secrets are never read, printed or committed.
- Inputs a person would otherwise write (rule files, lists, configuration) are drafted by a tool or an
  agent; the person reviews them and makes small corrections. A spec that leaves real manual work to a
  person says so as an explicit decision that a person confirmed.

**Rationale**: agents work in an isolated environment, and their output leaves it only as a pull
request a person can review. Keeping the final decision with a person lets automation grow without
letting mistakes reach `main`. Work a person does by hand is slow and easy to get wrong, and an
assumption that someone will do it is easy to miss in a formal document; a person's attention is best
spent on judging a draft.

## Governance

- This constitution takes precedence over every other convention in the repository. Where it
  disagrees with `AGENTS.md` or `README.md`, ask a human instead of silently fixing either.
- Division of roles: the constitution says what is upheld and why; `AGENTS.md` says which commands
  and steps to use. Procedural changes go to `AGENTS.md`, changes of principle to this document.
- Amendments go through a pull request with human review, like any other change.
- Versioning follows Semantic Versioning: removing or redefining a principle is MAJOR, adding a
  principle or section or materially expanding one is MINOR, wording and typo fixes are PATCH.
- The plan's Constitution Check and the pull request review confirm a change follows these
  principles. A plan that must deviate states why, and why a simpler compliant alternative was rejected.

**Version**: 2.3.0 | **Ratified**: 2026-12-11 | **Last Amended**: 2026-12-18
