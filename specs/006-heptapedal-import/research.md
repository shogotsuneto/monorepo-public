# Research: Import heptapedal into `projects/heptapedal/`

The procedure itself, and why it works the way it does, is in
`specs/005-import-procedure/research.md`. This file records only the decisions particular to
heptapedal's import, and what they imply.

## R1. Visibility and history: `private`, `not-reachable`

- **Decision**: run the import with `--visibility private`. `--history` is left at its default for a
  private source, `not-reachable`. `ORIGIN` then reads `source: not recorded: private source` and
  `history: not readable here` (005 `contracts/origin-record.md`).
- **Rationale**: the maintainer stated the source is private (spec Clarifications). The procedure
  refuses `private` with `reachable`, because readers here could not open it. The source is still
  archived rather than deleted (FR-011): readers here cannot use it, but it is the only copy of the
  earlier history, and the maintainer may need it.
- **Consequence**: the trail from a line in `projects/heptapedal/` ends at the import commit
  (AGENTS.md "Decisions and how to find them"). heptapedal's existing decision records, if any, are
  copied as files and are the only record of earlier decisions visible here.
- **Alternatives considered**:
  - Make the source public first and import with `--visibility public`: would keep the trail open
    to readers, but publishes the whole history, which the import procedure deliberately avoids
    scanning and reviewing (constitution IV). Not chosen by the maintainer.

## R2. The commit is pinned by full ID

- **Decision**: pass `--commit 99bb63657300b453d1bb728e5af6f7d504b87bb8`. The tag `v0.3.7` and the
  branch name are not used as the revision.
- **Rationale**: a tag or branch can move between approval and the import run; a full ID cannot. The
  procedure records the full ID it resolves; with a full ID as input, the record must equal the
  approved value, which makes the check in the quickstart a plain comparison.
- **Source format**: the ID has 40 hex digits, so the source is a SHA-1 repository. `ORIGIN` accepts
  40 or 64 digits; nothing is converted (005 "Edge Cases").
- **Alternatives considered**: `--commit v0.3.7` — equivalent today, but not fixed against a moved
  tag.

## R3. Licence: none added; root MIT applies until integration

- **Decision**: no `LICENSE` is added in the source before the import. If the procedure warns that
  the top level has none, the warning is accepted.
- **Consequence, stated for the reviewer**: README "License" says that the contents of this
  repository are under the MIT License unless a project's directory has its own `LICENSE`. From the
  push of the import commit, heptapedal's files are therefore published under MIT. This cannot be
  narrowed for copies already taken. The maintainer accepted this (2026-12-14).
- **Third-party material**: files in the source that carry their own licence terms (fonts, images,
  vendored code) keep them; the root MIT does not relicense another author's work. The review step
  (quickstart step 4) checks for such files among the ones marked binary or large, and anything that
  may not be published is removed in the source (FR-004).
- **Built artifacts**: a build may pull in material under other licences (dependencies, bundled
  assets). The maintainer stated that heptapedal's built artifacts are not published, so this
  pull request publishes source files only. Whether that holds for later releases is for the
  integration spec.
- **Constitution III** expects a licence in the project's directory. The integration spec adds one
  (or decides MIT by reference); until then the root licence covers the gap, which 005 allows.
- **Alternatives considered**: adding a `LICENSE` in the source before import (options A/B in the
  clarification) — not chosen.

## R4. Reviewing files that may reveal the private source

- **Decision**: during the review prompt, every file the procedure marks `names-source` is opened and
  checked. A file is a problem if it reveals where the source is: its URL, or its host and path
  (for example a badge, a `repository` field in a manifest, a clone instruction, a CI file). It is
  removed or rewritten in the source, a new source commit is made, and FR-002 is updated before
  the import runs again (FR-004).
- **Rationale**: FR-001 forbids publishing the location, and the procedure already blocks it from
  `ORIGIN` and the commit message, but only marks copied files for review. It cannot decide alone,
  because a token such as an account name may legitimately appear elsewhere.
- **Note**: the procedure leaves the repository name out of its tokens when it equals the project
  name. A file mentioning only `heptapedal` is not marked and reveals nothing.
- **Alternatives considered**: rewriting such files in this repository after the import — rejected:
  the import commit would already publish them, and 005 has no option to drop or edit files.

## R5. Who runs the import, and where

- **Decision**: the maintainer runs it on the host, from the root of a checkout of
  `feature/006-heptapedal-import`, after approving this spec and plan, and pushes the branch from
  the host. The agent in the container does not run it and cannot read the source.
- **Rationale**: 005 FR-022 and the container's token (this repository only). The procedure checks
  the branch name `feature/006-heptapedal-import` and that `specs/006-heptapedal-import/` exists;
  both hold on this branch.
- **Secret scan coverage**: the container's pre-push hook does not run on a host push. The
  procedure's own scan runs before anything is written, and CI's gitleaks job scans the pushed
  branch (SC-003).

## R6. The roadmap update comes after the import commit

- **Decision**: FR-010 (roadmap row for Phase 3) is a separate commit, made in the container after
  the import commit has been pushed and fetched, on the same branch and pull request.
- **Rationale**: before the import, the roadmap must not say it is done. The procedure itself writes
  only the not-yet-integrated list and refuses unrelated edits mixed into its commit. Keeping the
  import commit alone makes it reviewable as "these are the source's files, unchanged".
- **Alternatives considered**: editing the roadmap in the spec commits — would state a done import
  while the draft pull request is under review.

## R7. No adaptation in this pull request

- **Decision**: nothing under `projects/heptapedal/` is changed after the import commit in this pull
  request: not the build files, dependency pins, lockfiles, the source's own `.github/`, `specs/`,
  `AGENTS.md` or `CLAUDE.md`.
- **Rationale**: 005 separates import and integration so the copied files are reviewed apart from
  the changes that adapt them. While not yet integrated, only fixes that keep the project
  publishable are allowed, and those are made in the source before the import (R4).
- **Agent files**: if the source contains `AGENTS.md` or `CLAUDE.md`, an agent working inside
  `projects/heptapedal/` will read them. They are the maintainer's own instructions for that
  project, so this is acceptable until integration decides what to keep; the review step lists them.

## R8. Verifying the copy

- **Decision**: after the import and before the push, the maintainer compares the import commit's
  tree with the source commit's tree on the host (quickstart step 5). Only `ORIGIN` may differ.
- **Rationale**: SC-002 needs the source, which only the host can read. The procedure already copies
  byte for byte from a bare clone; this is an independent check of the first real run.
