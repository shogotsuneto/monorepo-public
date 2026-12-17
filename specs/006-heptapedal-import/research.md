# Research: Import heptapedal into `projects/heptapedal/`

The procedure itself, and why it works the way it does, is in
`specs/005-import-procedure/research.md`, `specs/007-import-replacement/research.md` and
`specs/008-import-rule-drafts/research.md`. This file records only the decisions particular to
heptapedal's import, and what they imply.

## R1. Visibility and history: `private`, `not-reachable`

- **Decision**: run the import with `--visibility private`. `--history` is left at its default for a
  private source, `not-reachable`. `ORIGIN` then reads `source: not recorded: private source` and
  `history: not readable here` (005 `contracts/origin-record.md`).
- **Rationale**: the maintainer stated the source is private (spec Clarifications). The procedure
  refuses `private` with `reachable`, because readers here could not open it. Archiving the source
  afterwards is optional (FR-011): readers here cannot use it, but it is the only copy of the
  earlier history, which the maintainer may want to keep.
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
  may not be published is left out with an exclude rule in `rules.tsv` (FR-004, R4).
- **Built artifacts**: a build may pull in material under other licences (dependencies, bundled
  assets). The maintainer stated that heptapedal's built artifacts are not published, so this
  pull request publishes source files only. Whether that holds for later releases is for the
  integration spec.
- **Constitution III** expects a licence in the project's directory. The integration spec adds one
  (or decides MIT by reference); until then the root licence covers the gap, which 005 allows.
- **Alternatives considered**: adding a `LICENSE` in the source before import (options A/B in the
  clarification) — not chosen.

## R4. Concerns are fixed in the copy with drafted rules (revised 2026-12-17)

- **Decision**: the draft mode (008) writes the rules; they are used as drafted, with `rules.tsv`
  corrected where needed:
  - **Scan findings** go to `secrets.tsv` and are replaced by `REDACTED`. A finding that cannot be a
    rule excludes its file. `secrets.tsv` is never opened or edited.
  - **The private location's URL forms** (README badges, `Cargo.toml` `repository`, clone
    instructions) are replaced by this repository's URL, the project's new home.
  - **Files named like credentials or personal data** are excluded. An exclusion is deleted only
    after reading the file, when it holds nothing that may not be published; then it is reported
    (FR-012).
  - **Single names of the location** (host, owner, repository name) still occurring are noted by
    file. A rule is added for a name that reveals the source; a name that is public anyway is kept.
    Either way it is reported.
  - **Other review concerns** (third-party material, personal data inside an ordinary file) are
    handled as R3 and the quickstart's review say: a replace or exclude rule added to `rules.tsv`,
    or the file kept.
- **Rationale**: publishing cannot be undone, and the maintainer does not expect rule files to be
  written by hand (2026-12-15). The recorded commit stays fixed, so the approved spec does not change
  with each concern.
- **Note**: the procedure's `names-source` marker may still show on files whose URL was replaced,
  when a single name is left in them; the notes of `rules.tsv` say which files to read.
- **Alternatives considered**: fixing each concern in the source and importing a new commit (the
  first version of this spec) — kept as the fallback for what no rule can settle (FR-004).

## R5. Who does what, and where (revised 2026-12-17)

- **Decision**:
  - The draft and the corrections are made on the host, from the root of a checkout of
    `feature/006-heptapedal-import`, by an agent the maintainer confirms action by action, or by the
    maintainer.
  - The final import is the maintainer's, in their own terminal, from one command line the agent may
    prepare.
  - The maintainer runs the check block (quickstart) and pushes. An agent on the host may push with
    the maintainer's confirmation.
  - The agent in the container neither reads the source nor runs the import.
- **Rationale**: 005 FR-022 and the container's token (this repository only); 008 FR-009 (the person
  types `yes`). The procedure checks the branch name and that `specs/006-heptapedal-import/` exists;
  both hold on this branch.
- **Secret scan coverage**: the container's pre-push hook does not run on a host push. The
  procedure's scan of the result runs before anything is written, and CI's gitleaks job scans the
  pushed branch (SC-003).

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
  publishable are allowed, and those are made by the rules at the import (R4).
- **Agent files**: if the source contains `AGENTS.md` or `CLAUDE.md`, an agent working inside
  `projects/heptapedal/` will read them. They are the maintainer's own instructions for that
  project, so this is acceptable until integration decides what to keep; the review step lists them.

## R8. Verifying the copy (revised 2026-12-17)

- **Decision**: after the import and before the push, a check block pasted on the host (quickstart
  step 6) compares the import commit with the source commit, entry by entry, from git's objects:
  - every entry of the project except `ORIGIN` is identical to the source's entry at the same path,
    or listed as `replaced:` or `renamed:`;
  - the source's entries without an identical copy at their path are as many as `ORIGIN`'s
    `renamed:` and `excluded:` lines, plus the `replaced:` paths that kept their name.
  It also checks the commit's shape (one commit; only `projects/heptapedal/`, `.bazelignore`,
  `README.md`), the recorded commit ID, and that no URL form of the source's location occurs in the
  commit. It prints, per single name of the location, how many files of the copy hold it (never the
  name), so that the person compares the count with what was kept in R4.
- **Rationale**: SC-002 and SC-006 need the source, which only the host can read. The block runs
  without opening the draft directory, so an agent may run it too.
- **Alternatives considered**: `git archive` and `diff -r` (the first version): applies the source's
  export attributes, and cannot follow renamed or replaced files.

## R9. The draft directory

- **Decision**: `~/import-drafts/heptapedal` (outside every checkout), created by the draft mode. It
  stays until the pull request merges; deleting it then is optional, and advised (FR-012). Its files
  are never committed, attached or quoted.
- **Rationale**: a re-run (a refused import, a correction found in review) needs the same drafts;
  after the merge, `secrets.tsv` only keeps real secrets on disk.
- **Alternatives considered**: deleting it right after the push (maintainer chose after merge).
