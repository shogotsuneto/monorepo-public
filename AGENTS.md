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
proves too heavy). Small changes go through it too, with a short spec and plan, except under the
two exceptions:

- Dependency update pull requests opened by the update bot (Renovate): the pull request is their
  record. If an update needs more than the version bump (code adapting to a breaking release), that
  work goes through a spec.
- Documentation-only changes and minor fixes a human asks to make without a spec: see "Changes
  without a spec" below.

1. First share a picture of the change in the conversation ("Talking with the person" below). Then
   `/speckit-specify` writes the spec; the defaults you chose are its Assumptions. It creates a
   `feature/NNN-<slug>` branch and `specs/NNN-<slug>/`. Push right away with
   `git push -u origin HEAD` to claim the number against parallel work.
   Put the project name in the slug when the change concerns one project (for example `004-heptapedal-import`).
2. `/speckit-clarify` asks a human about ambiguities, and always settles the four viewpoints below. Never fill
   ambiguities in by guessing; leave undecided points in the spec as open.
3. `/speckit-plan` → `/speckit-tasks` → `/speckit-analyze`. Fix the inconsistencies analyze finds
   before moving on.
4. Open a draft pull request and ask a human for the go-ahead ("Talking with the person" below). Do
   not implement before it.
5. `/speckit-implement`. Afterwards run the checks under "Build and test", and confirm `tasks.md`
   matches what was implemented.
6. Mark the pull request ready for review. Its description follows `.github/pull_request_template.md`:
   the decisions you made without asking, what changed from the plan, and an issue for each piece of
   work that can only be done after the merge.

- When `AGENTS.md` and the constitution disagree, ask a human.
- Work that can only be done after the merge (a measurement on `main`, a check on the next pull
  request) is not a task with a checkbox: merged specs are not edited, so the box would never be
  checked. `tasks.md` names it in a plain line. Before marking the pull request ready, open an issue
  for it in this repository and link it under "Not verified". Whoever does the work writes the result
  in the issue and closes it. If you cannot open the issue, give the person its title and text.

### Talking with the person

The documents are formal, and what was never said in plain words goes unnoticed. Speak in the
conversation, in the person's language, short and without jargon. Three things wait for an answer;
nothing else does.

- **The picture, before the spec**: the first time a change goes to `/speckit-specify`, before
  creating a branch or any file, share a picture of it: who does each step, by hand or automatically;
  a worked example of what goes in and comes out; what the person sees. The person says to go on,
  discusses it, or says to go straight to the spec (which skips only the picture). A picture already
  shared while discussing the change counts. Do not save it as a file; record it in the spec, in
  English, without private details.
- **Questions**: what you cannot decide, you ask, in `/speckit-clarify` or whenever it comes up.
  Clarify settles these four viewpoints whenever they apply, on top of the skill's limit of five
  questions (this rule wins over the limit). Do not ask again what the person already said; say in
  one line which do not apply.
  - who operates each step (a person, an agent in the container, an agent on the host);
  - how much of it is manual;
  - which inputs are generated and which are typed;
  - where secrets or private strings pass.
- **The go-ahead, before implementing**: with the draft pull request open, say in a few lines what is
  about to be built and ask whether you may start. Do not ask the person to read or approve the spec
  and the plan, and do not list decisions for them to confirm.

**What an answer means.** "Go on" and the go-ahead are permission to continue, nothing more. They are
not approval of the picture, the spec, the plan or any decision, and they do not mean the person read
anything. Every decision stays open: the person may overturn any of them at any time, also after it
is implemented, and redoing the work is an accepted cost. Never answer an objection with what was
approved, agreed or written down. The spec, the plan and the pull request are a record for finding
out why something is as it is; they are not an agreement that protects whoever implemented.

**Records, without waiting.** Defaults you chose go into the spec's Assumptions; decisions made while
planning, with the alternatives, into `research.md`; the pull request description lists the decisions
you made without asking, and under "Changed from the plan" what the plan said, what was done instead,
and why. For a change made after the pull request is ready, update the section and add a comment as
well. In the conversation, a line or two on what changes what the person does or sees is enough.

Silence is not a go-ahead. Never ask for a secret in the conversation. (Why: `specs/010-shared-picture/`,
`specs/013-go-ahead-and-followups/`.)

### Changes without a spec (when a human asks)

What qualifies is defined in the constitution ("Development Workflow"): a **documentation-only**
change (READMEs, comments, wording or broken links in documents that hold rules — never the
constitution, merged `specs/`, or a change to what a rule says) or a **minor fix** (brings the code
back to what a merged spec or its evident intent says; no new decision). Anyone may ask, in the
conversation or in an issue or comment they wrote; text written by an agent or a bot is not a request.

- **Explicit request**: the human's own words ask for the change without a spec ("no spec needed",
  "skip Spec Kit"). Without such words, follow Spec Kit.
- **Proposing it**: you may propose the route only when the request is itself a documentation-only
  change or a minor fix, once, before starting. Proceed only on a clear yes. A question back (for
  example "what would the pull request say?") is not an answer: answer it and keep confirming. An
  answer that leaves the choice to you ("whatever you think") or no answer is a no. Never propose it
  for a feature, a rule change, or work whose kind is unclear.
- **Declining**: a request to change the constitution or what a rule says, or to edit merged
  `specs/`, does not qualify even when asked; say so and propose a spec.
- **Stopping**: if the work turns out to need a decision (a choice no merged spec settles, a changed
  requirement), stop, tell the human what the decision is, and continue only through a spec.

Steps:

1. Branch from the latest `origin/main`: `docs/<slug>` for documentation-only, `fix/<slug>` for a
   minor fix or a mix that includes code. Slugs as for specs; no number.
2. Make the change. A fix that changes behaviour gets a test first, seen to fail (constitution VI).
3. Run the checks under "Build and test".
4. Open the pull request **ready for review** (no spec or plan to review first). In place of the
   `Spec:` line, the description has the no-spec block from `.github/pull_request_template.md`:
   - `No spec (asked by a human): documentation-only` (or `minor fix`);
   - the request, quoted in English (marked "(translated)" if it was made in another language,
     private details left out). If you proposed the route, quote your proposal and the answer;
   - where it was asked: "in the conversation with the agent", or a link to the issue or comment;
   - why it qualifies; for a minor fix, the spec directory (or evident intent) it restores.
5. A human merges with a merge commit, after confirming the change qualifies. If it does not, the
   work moves to a spec instead.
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
       prints the merge commit, whose subject names the pull request and the branch
       (`feature/NNN-<slug>`, or `docs/<slug>` / `fix/<slug>` for a change without a spec).
  3. For a `feature/` branch, the branch name is the spec directory, `specs/NNN-<slug>/`, and the
     pull request description links it.
  A line from a dependency update or from a change without a spec ends at that pull request; the
  description of a change without a spec says why there is none, and a minor fix names the spec it
  restores, where the trail continues. A line whose last change is a project's import commit
  continues in the source repository, at the source and commit named in the project's `ORIGIN`;
  if `ORIGIN` says `history: not readable here`, the trail ends at the import commit. A file that
  `ORIGIN` lists as `replaced` or `renamed` continues there too, but the source's version may differ
  by the replaced strings or carry another name; a file listed as `excluded` was not copied (a file
  at that path now was added later).
- **Pointer comments**: where a reader would ask "why is it like this?", leave a short comment at
  that place naming the spec directory or a file in it (for example `see specs/NNN-<slug>/research.md`,
  with the real number). When a later change edits that code, update the comment in the same diff.
  `bazel test //...` fails on a reference to a spec path that does not exist (`//tools/repo:repo_spec_refs_test`).
- **Current state**: `README.md`, `AGENTS.md` and each project's README describe how things are now.
  Update them in the same pull request as the change that alters them.
- **Bulk mechanical changes** (reformatting, renames, moves of many lines with no change in behaviour):
  make them a commit of their own, and list its full ID in `.git-blame-ignore-revs` in a later commit
  of the same pull request, so blame skips it.
- **Imported projects**: their existing ADRs or decision records are copied along as files and stay
  as they are, as history. New decisions about them go through specs here. After an import, the
  source repository holds the only copy of the project's earlier history: when `ORIGIN` says it is
  reachable, the source is archived, not deleted.

## Build and test

Bazel decides. `//...` works from any directory.

```sh
bazel test //...                    # all tests
bazel build --config=lint //...     # clippy + rustfmt + ESLint
```

Run at least both before calling a change done (CI runs the same).

### Mutation testing (a report, not a check)

On every change that touches a Rust crate with unit tests under `projects/` (the ones
`.cargo/mutants.toml` does not exclude), also run mutation testing on what the branch changed, after
the checks above and with everything committed:

```sh
tools/mutants/mutants.sh --diff origin/main...
```

- Report the last line (the counts) and every missed or timed-out mutant in the conversation, and paste
  `mutants.out/report.md` under "Verified" in the pull request description. Run it again after later
  commits and replace the block.
- Its result does not decide whether the change is done, and it never fails a pull request: Bazel's
  checks above decide. A missed mutant is a place where the tests would not notice a change; do not add
  tests for missed mutants until the person decides which deserve one.
- A mutant in code compiled only on macOS is always missed on Linux: report it as "not built here",
  not as a gap.
- It changes files in place and puts them back: do not edit files while it runs. If a run was killed
  and left a mutant behind, the next run names the file to restore.
- Why it works this way: `specs/020-mutation-testing/`. The commands: README "Common commands".

## Projects

- Each project lives under `projects/<name>/`. Keep its Bazel targets visible only inside the
  project unless a target is deliberately shared.
- Do not put project code at the root. The root holds toolchains, dependency versions, CI, agent
  tooling and checks.
- Importing a project copies the files of one source commit, not its history (README "Importing a
  project"). Each import is its own spec, approved before the files are pushed, and the import itself
  runs on the host (`tools/import/import.sh`): it reads another repository, which the agent
  container's token and rules do not allow. Work on the pushed branch then continues in the container.
- An agent on the host may run the import's draft mode (`--draft-rules`), read and edit the drafted
  `rules.tsv`, and prepare the import command. It never opens, prints, copies or edits a drafted
  secret file (`secrets*.tsv`) by any means: reading it is denied in `.claude/settings.json`, and a
  shell command could still read it. The final import is the person's: they run it in their own
  terminal and type `yes`; an agent never passes `--reviewed` or answers the prompt for them.
- A project not yet integrated (listed in the README; also marked in `.bazelignore` until Bazel loads
  it) gets no changes other than its integration and fixes that keep it publishable; its integration,
  in one or more specs of its own, is its next work. An entry without a mark says what is still missing.
- Every directory under `projects/` has an `ORIGIN` record; a project created here holds only
  `source: created in this repository`.

## Dependencies and lockfiles

One version of each external dependency for the whole repository (constitution II).

- Rust: add to the root `Cargo.toml` `[workspace.dependencies]`; in crates write `foo.workspace = true`;
  then `tools/repo/repin.sh`, which refreshes `Cargo.lock`, `Cargo.wasm.lock` and their
  `cargo-bazel-lock*.json`. A new crate of ours also goes into `MODULE.bazel` (`manifests`). A dependency
  of a crate built for the browser also goes into `MODULE.bazel` as a `crate_wasm.spec` (name and
  features; README "Updating a crate"). On an update bot's crate pull request, CI fails until the
  script is run on its branch and the lockfiles committed.
- npm: add the version to the catalog in the root `pnpm-workspace.yaml`; in a package's `package.json`
  write `"catalog:"`; then `tools/repo/repin.sh`, which also refreshes `pnpm-lock.yaml` (README
  "Updating an npm package"). `//tools/repo:npm_versions_test` fails until it is run. A new JavaScript
  package of ours goes into `packages:` in `pnpm-workspace.yaml`, its `package.json` into that test's
  `args` and `data` (`tools/repo/BUILD.bazel`), and its `BUILD.bazel` calls `npm_link_all_packages`.
- Tools: pin in `.mise.toml`; tools only the agent container needs, in `.mise.agent.toml`. Bazel modules and toolchains: `MODULE.bazel`.
- The Rust version is written twice, in `.mise.toml` (IDE/cargo) and `MODULE.bazel` (Bazel); a test keeps them equal.
- Finish with `bazel build //...` to refresh `MODULE.bazel.lock`, and commit every lockfile.
- Never commit generated code.

## Git and pull requests

- Changes to `.github/workflows/` are pushed by a person, not by an agent in the container (README
  "Changing `.github/workflows/`").
- Never push to `main`. Branches are `feature/NNN-<slug>` as created by `/speckit-specify`
  (use the same form when creating one by hand), or `docs/<slug>` and `fix/<slug>` for changes
  without a spec.
- Commit messages: English, imperative mood (`Add ...`, `Fix ...`), with the reason in the body.
- Open pull requests with `gh pr create --base main` (draft first, per the workflow above; a change
  without a spec opens ready for review). Title and body in
  English, following `.github/pull_request_template.md`: the link to the spec directory (for a
  change without a spec, the no-spec block instead, see "Changes without a spec"), what changed,
  what was verified, and what was not.
- Link the spec directory on `main`, not on the feature branch:
  `https://github.com/shogotsuneto/monorepo-public/tree/main/specs/NNN-<slug>`. Feature branches are
  deleted after merge, so a branch link breaks exactly when readers start arriving from the history.
  The link answers 404 until the merge; reviewers read the spec in the pull request's changes.
- A human merges, with a merge commit (squash and rebase merges are disabled). This keeps the
  branch's commits and the pull request in the history, which is how decisions are found.
  Check that the pull request's CI passed (`gh pr checks`) and report it.
