# Research: Decision Records Without ADRs

## R1. How to allow only merge commits

- **Decision**: Do both:
  1. Repository settings: `allow_merge_commit=true`, `allow_squash_merge=false`, `allow_rebase_merge=false`.
  2. The `main` ruleset's `pull_request` rule: `allowed_merge_methods: ["merge"]`.
  Keep the default merge commit title (`Merge pull request #N from <owner>/<branch>`).
- **Rationale**: the settings remove the other buttons from the pull request page. The ruleset
  enforces the rule even if someone turns a setting back on later. The default title carries both
  the pull request number and the branch name (`feature/NNN-<slug>`). The branch name is the spec
  directory name, so the trail reaches the spec offline too, using `git log` alone.
- **Alternatives considered**:
  - *Settings only*: a single toggle undoes them, and nothing records the intent.
  - *Ruleset only*: the squash and rebase buttons stay visible and then fail on click.
  - *Custom title (`PR_TITLE`)*: drops the branch name, and with it the offline route to the spec.

## R2. Getting from the last change of a line to its pull request

- **Decision**: Document two routes in `AGENTS.md`:
  - *Online*: the commit page on GitHub lists the pull request that introduced it (`gh api repos/{owner}/{repo}/commits/<sha>/pulls`).
  - *Offline*: `git log --merges --ancestry-path --reverse <sha>..main --format='%h %s' | head -1`
    finds the merge commit that brought `<sha>` into `main`. Its subject names the pull request
    and the `feature/NNN-<slug>` branch.
- **Rationale**: with merge commits, `git blame` lands on a feature-branch commit, not on the merge.
  Both routes work only because squash and rebase merges are not allowed (R1).
- **Alternatives considered**:
  - *Require a `Spec: specs/...` trailer in every commit*: adds manual bookkeeping, which is what
    this feature avoids. The merge commit already carries the link.

## R3. Skipping bulk mechanical changes in blame

- **Decision**: Add `.git-blame-ignore-revs` at the root with a comment header. Rule: a commit that
  only reformats, renames or moves many lines is listed there, with a comment naming it. It is added
  in a later commit of the same pull request: merge commits keep the feature commit's ID, so the ID
  is already final. Locally: `git config blame.ignoreRevsFile .git-blame-ignore-revs`.
- **Rationale**: GitHub's blame view reads this file by default, and `git blame` reads it once the
  config is set. Keeping the file present from the start (with only comments) means the local
  config never points at a missing file. The repository uses SHA-256 object IDs, so entries are
  64-hex IDs; git accepts the full IDs of the repository's own format.
- **Alternatives considered**:
  - *Separate pull requests for mechanical changes*: still the blame target; does not solve the problem.
  - *Asking readers to use `git log -L` / `blame -C`*: works, but is manual every time.

## R4. Checking that referenced spec paths exist

- **Decision**: Two Bazel tests in `//tools/repo`, around one checker script:
  - `find_broken_spec_refs.sh ROOT`: reads file paths (relative to `ROOT`) on stdin, extracts every
    `specs/NNN-<slug>[/<path>]` reference, where `NNN` is three digits and the slug is lowercase
    letters, digits and hyphens, and reports each one whose target does not exist under `ROOT`.
    Exits 1 and prints `<file>: <reference>` per broken reference.
  - `find_broken_spec_refs_test` (sandboxed, cacheable): runs the checker on fixture trees built in
    `TEST_TMPDIR`. It covers a broken reference, a valid file reference, a valid directory
    reference, placeholders (`specs/NNN-<slug>/`, `specs/[###-feature-name]/`) and trailing
    punctuation.
  - `repo_spec_refs_test` (tags `local`, `external`): runs the checker on the real tree. It finds the
    workspace root by resolving the runfile `//:MODULE.bazel` to its real path and lists files with
    `git ls-files`. `local` runs it outside the sandbox, so the path resolves to the real checkout.
    `external` turns off result caching, because the test's real input is the whole tree, which
    Bazel cannot see.
  - The whole-tree run leaves out files the Spec Kit CLI generates and overwrites on upgrade:
    `.claude/skills/speckit-*` and everything under `.specify/` except `.specify/memory/`. Found during
    implementation: the bundled `speckit-specify` skill uses `specs/` + `003-user-auth` as an example.
    Only tracked files are read, so a new file is checked once it is added to git.
- **Rationale**: placeholders never match the pattern, because they lack three digits, so they need
  no allow-list. Only the whole-tree run is an exception to sandboxing, and the logic is still tested
  in the sandbox. Tracked files only (`git ls-files`), so `bazel-*` output and ignored files are not scanned.
- **Alternatives considered**:
  - *A root `filegroup(glob(["**"]))` as test data*: `glob` stops at package boundaries, so files
    under `tools/repo/`, and later every `projects/<name>/`, would be missed. Every package would
    have to export its files.
  - *A CI step outside Bazel*: violates constitution I (a procedure only outside Bazel is never the reference).
  - *Reading `BUILD_WORKSPACE_DIRECTORY`*: set only by `bazel run`, not `bazel test`.

## R5. Pull request description links its spec

- **Decision**: Add `.github/pull_request_template.md` with a `Spec:` line followed by "Verified" and
  "Not verified" sections. `AGENTS.md` requires filling it in (`gh pr create` uses the template as
  the default body only interactively, so agents write the body following the same shape).
  Renovate pull requests use their own body and are exempt (spec clarification).
- **Rationale**: a template makes the link the default rather than something to remember.
- **Alternatives considered**:
  - *A CI check that the body links an existing spec*: runs on `pull_request` with the body as
    untrusted input, and needs a Renovate exception. That is more machinery than one maintainer needs. Can be added later.

## R6. Constitution amendment

- **Decision**: Version 1.0.0 → 1.1.0 (MINOR: new guidance, no principle removed or redefined).
  Under "Development Workflow", add:
  - Decisions are recorded in the spec and plan of the change that makes them. There are no ADRs.
    Finding a decision starts from the implementation.
  - Dependency update pull requests opened by the update bot are the one exception to "every change
    goes through Spec Kit". The pull request is their record, and any change beyond the version
    bump goes through a spec.
  Replace "Documentation fixes and dependency updates go through it too" in `AGENTS.md` accordingly.
- **Rationale**: "every change goes through Spec Kit" is a principle-level statement, so its
  exception belongs in the constitution as well. The how-to belongs in `AGENTS.md` (Governance: division of roles).
- **Alternatives considered**: *Exception only in `AGENTS.md`*: would contradict the constitution,
  which Governance says to stop and ask about.
