# Research: Import Procedure (Copy a Project's Files into `projects/<name>/`)

## R0. How a project comes in: files only

- **Decision**: An import copies the tracked files of one source commit into `projects/<name>/` as
  one ordinary commit here. The source's history, tags and other refs stay in the source repository,
  and the origin is recorded (R3). This is the maintainer's direction of 2026-12-12 (issue #4).
- **Rationale**:
  - It is simple. There is no history rewrite and no SHA-1 → SHA-256 conversion (this repository is
    SHA-256, most sources are SHA-1), and old tags need no prefixing.
  - Only the files that are copied have to be cleared for publication, not every past commit.
  - The cost is that `git blame` on an imported line ends at the import commit. From there, the
    record names where the trail continues (R3). For a source readers cannot reach, the trail ends
    there, and the record says so (spec, Clarifications).
- **Alternatives considered**:

  | Approach | History here | Why rejected |
  |---|---|---|
  | Copy the files at one commit (chosen) | none | — |
  | Rewrite every commit's paths under `projects/<name>/` (`git filter-repo --to-subdirectory-filter`), convert to SHA-256, then merge | all of it | Commit IDs change, so links to the source's commits break anyway. Every past commit has to be publishable, and a secret in an old commit means rewriting the source's history first. The conversion between object formats is not supported by git itself and needs a fast-export/fast-import round trip |
  | Merge the history as is and move the files in a final commit (subtree merge) | all of it, at the root | The same costs. In addition, `git log projects/<name>/` and blame stop at the move unless `--follow` is used, so the history that was the reason for bringing it is hard to reach |
  | `git subtree add --squash` | one squash commit, plus a merge | Needs the source's objects in this repository, which the SHA-1/SHA-256 difference rules out. Leaves a merge commit pointing to an object that does not exist here |

## R1. How the files are taken from the source

- **Decision**: The procedure works in a temporary directory outside the target:
  1. It clones the source there as a bare repository (`git clone --bare --quiet`). The source may
     be a local path or a URL git can read.
  2. It resolves the given revision to the full commit ID (`rev-parse --verify <rev>^{commit}`).
  3. It lists the tree with `git ls-tree -r -z --full-tree <commit>`.
  4. It writes each entry into a staging directory according to its mode:

  | Mode | What the staging directory gets |
  |---|---|
  | `100644` | a file with the blob's bytes (`git cat-file blob`) |
  | `100755` | the same, made executable |
  | `120000` | a symlink whose target is the blob's content |
  | `160000` (submodule) | nothing: the import is refused, with the list of submodules |

  Git LFS pointer files are found by their content: a blob of at most 1024 bytes that starts with
  `version https://git-lfs.github.com/spec/`. They also refuse the import, with the list.
- **Rationale**:
  - **Byte-exact (FR-004).** `git cat-file blob` returns the stored bytes. `git archive` honours the
    source's `.gitattributes` (`export-ignore` drops files, `export-subst` rewrites them). A checkout
    applies `eol`/`text` conversion and smudge filters. Either can make the copy differ from the
    commit.
  - **Nothing outside the commit (FR-005).** A bare clone has no working tree, so ignored, untracked
    and uncommitted files cannot be picked up, even when the source path is the person's own
    checkout.
  - **Works across object formats.** Only file contents cross from the source to the target, never
    objects, so a SHA-1 source and this SHA-256 repository need no conversion.
- **Alternatives considered**:
  - *`git archive <commit> | tar -x`*: simpler, but changes content through the source's
    attributes. Disabling them is not possible from the command line.
  - *`git worktree add` or `git checkout` in a temporary clone*: applies attribute conversions and
    LFS smudge filters.
  - *Fetching the source's objects into the target and using `git read-tree --prefix`*: impossible
    between SHA-1 and SHA-256 repositories, and it would put the source's objects into this
    repository's object store, from which a later push might publish them.

## R2. The secret scan, and why the source cannot weaken it

- **Decision**: The procedure runs `gitleaks dir` over the staging directory before anything is
  written to the target. It passes these flags:
  - `--config` pointing to a file that holds only `[extend] useDefault = true`, so a
    `.gitleaks.toml` copied from the source is not read (gitleaks would otherwise read
    `<target path>/.gitleaks.toml`);
  - `--gitleaks-ignore-path` pointing to an empty directory, so a copied `.gitleaksignore` is not
    read;
  - `--ignore-gitleaks-allow`, so `gitleaks:allow` comments in copied files do not hide findings;
  - `--max-archive-depth 8`, so secrets inside archives are found;
  - `--redact` and a JSON report, from which the procedure prints each finding's file, line and
    rule, never the secret.

  Before scanning, the procedure checks that `gitleaks version` equals the pin in `.mise.toml`. It
  refuses to run with another version or without gitleaks.
- **Rationale**:
  - FR-011 asks for the repository's pinned scanner.
  - The source's own allow-lists were written for the source's own context. They must not decide
    what is published here.
  - After the import, CI's history scan runs from the root of this repository with the root
    configuration (there is none, so the defaults), so nested `.gitleaks.toml` files under
    `projects/` do not affect it either. The pre-scan and CI therefore agree.
- **Alternatives considered**:
  - *Scanning the source's history with `gitleaks git`*: covers more than is published, and
    reports findings in commits that will never be here. Constitution IV, as amended, asks only for
    the copied files.
  - *Scanning after the commit, in the target*: a finding would then need a commit to be undone. A
    push by mistake would already be a publication.
  - *Using the source's configuration*: rejected, see the rationale above.

## R3. The origin record

- **Decision**: Each project directory holds a plain-text file `projects/<name>/ORIGIN` of
  `key: value` lines. Lines starting with `#` are comments. The full format and its check are in
  [contracts/origin-record.md](contracts/origin-record.md).
  - An imported project has `source`, `commit`, `imported` and `history`.
  - A project created here has only `source: created in this repository`.

  The import commit's message carries the same `source` and `commit`.
- **Rationale**:
  - A person reads it in any viewer, and a shell check parses it with `sed`. No TOML or YAML parser
    is needed in a `sh_test`, and the same parsing works under macOS bash 3.2.
  - A fixed file name makes "is the record there?" a simple existence check (FR-010a).
  - Requiring the file in every project directory, with an explicit form for projects created here,
    means a forgotten record is caught. Without that, the check could not tell a forgotten record
    from a project that never had a source.
  - The import date is the UTC calendar date of the import commit, so it matches what `git log`
    shows.
- **Alternatives considered**:
  - *A section in the project's README*: the README belongs to the project and is copied as it is,
    so the procedure would have to edit a copied file. This breaks "copy as is" (spec,
    Assumptions).
  - *TOML or JSON*: needs a parser in the check, or a fragile regex over a richer format.
  - *Commit trailers only*: invisible to a reader who opens the directory, and lost if a later
    change squashes or rewrites history.
  - *A single root-level registry of all projects*: separates the record from the files it
    describes, and every import would then edit a shared file.

## R4. The "not yet integrated" mark

- **Decision**: The mark is a line `projects/<name>` in the root `.bazelignore`.
  - Bazel then does not load the project's `BUILD`, `MODULE.bazel` or `WORKSPACE` files, so neither
    `bazel test //...` nor the lint build sees them.
  - `repo_spec_refs_test` leaves out the files under every `projects/<name>` listed in
    `.bazelignore`.
  - The README holds the list of projects not yet integrated between two marker comments.
  - The new `//tools/repo:projects_test` fails when the README list and the `projects/` entries in
    `.bazelignore` differ, when a listed project does not exist, or when `.bazelignore` names any
    other path under `projects/` than a whole project directory.

  Integration removes the `.bazelignore` line and the README entry in the same pull request.
- **Rationale**:
  - Bazel needs a `.bazelignore` entry anyway. Without one, a copied `BUILD` file that does not
    build here fails `//...` (spec Background). Using that entry as the mark leaves one source of
    truth, with no second flag that could disagree with it.
  - The secret scan (pre-push and CI) and the origin-record check read git and the file system, not
    Bazel's package list, so they still cover the project (FR-016).
  - The README list is what readers see (FR-017b). A check keeps it equal to the mark.
- **Alternatives considered**:
  - *`integrated: no` in `ORIGIN`*: a second place to keep in step with `.bazelignore`, which Bazel
    needs regardless.
  - *`ignore_directories()` in `REPO.bazel`*: does the same in Bazel 8+, but a glob list in
    Starlark is harder to parse from the checks than one path per line. `.bazelignore` is also what
    other tools (IDEs, rules_rust's rust-analyzer support) read.
  - *Renaming the copied `BUILD` files*: edits copied files, against "copy as is".
  - *Letting the import pull request fail CI until integration*: the import could not be merged
    separately (FR-017).

## R5. Where the procedure lives and how it is run

- **Decision**: `tools/import/import.sh`, a Bash script compatible with macOS bash 3.2 and BSD
  userland, run directly from the root of the checkout on the host:
  `tools/import/import.sh --source … --commit … --name … --visibility public|private`. Its
  interface is in [contracts/import-cli.md](contracts/import-cli.md). The tests are Bazel
  `sh_test`s in `tools/import/` (R7).
- **Rationale**:
  - Root tooling lives under `tools/` (AGENTS.md "Projects").
  - The host is the maintainer's Mac (specs/003-agent-environment), and the import runs there
    (FR-022). Bash 3.2 compatibility is therefore required, and is checked as in `tools/agent`.
  - Run directly, like `tools/agent/claude.sh`, rather than with `bazel run`: the script has to
    work on the person's checkout and branch and read their source repository. `bazel run`
    changes the working directory and runs from runfiles.
  - Constitution I is met because the script's behaviour is defined and checked by its Bazel tests.
    Running it is not a build or test step.
- **Alternatives considered**:
  - *Python*: not on every host by default at a known version. The other host scripts are Bash.
  - *A Bazel `sh_binary` run with `bazel run`*: see above. It adds `BUILD_WORKSPACE_DIRECTORY`
    handling and gains nothing.

## R6. Preconditions, confirmations and the order of an actual import

- **Decision**: The script refuses, before writing anything, in each of these cases:
  - the name does not match `^[a-z0-9]+(-[a-z0-9]+)*$`;
  - `projects/<name>` exists;
  - a tag starting with `<name>/` exists;
  - the current branch is not `feature/NNN-<name>-import`, or `specs/NNN-<name>-import/` does not
    exist on it (FR-021a);
  - the target has uncommitted changes to tracked files or staged changes;
  - gitleaks is missing or has the wrong version;
  - the commit cannot be resolved;
  - the source has submodules or LFS pointers at that commit;
  - a symlink would point outside `projects/<name>/`, judged by normalising the path lexically: an
    absolute path, or `..` that leaves the project directory.

  After a clean scan it prints the file list with sizes and the review markers
  ([contracts/import-cli.md](contracts/import-cli.md)). It then asks the person to type `yes`,
  confirming two things: the import spec was approved, and the list was reviewed.
  - `--reviewed` replaces the prompt for non-interactive runs (FR-012).
  - `--history reachable|not-reachable` records whether readers can reach the source. Its default
    follows the visibility: `reachable` for public, `not-reachable` for private. It is confirmed in
    the same prompt (FR-009).
- **Rationale**:
  - The branch and spec-directory check makes "spec first" (FR-021a) mechanical rather than a
    habit. Approval itself is a person's act, so it is confirmed, not detected.
  - A tag prefix already in use would mix an old release line with the new project's tags
    (constitution III).
  - A lexical symlink check needs no files on disk and gives the same answer on macOS and Linux.
- **Alternatives considered**:
  - *Checking the pull request's approval through the GitHub API*: needs a token on the host,
    and adds a network dependency to the tests.
  - *Letting the script create the branch*: the branch already exists. It holds the approved spec.

## R7. Tests

- **Decision**: `//tools/import:import_test` exercises the script end to end on throwaway
  repositories made in the test, with real git and a fake `gitleaks` on `PATH`. The fake logs its
  arguments, reports a finding for any staged file containing `FAKE-SECRET`, and answers
  `gitleaks version` with the pinned version.
  - Cases follow the spec's acceptance scenarios and edge cases. They include a SHA-1 source copied
    into a SHA-256 target, attribute files that would change content under `git archive`, and a
    `.gitleaks.toml` in the source that must not be read.
  - `//tools/import:portability_test` applies the bash 3.2 rules used in `tools/agent`.
  - `//tools/repo:projects_test` (`ORIGIN` records, the README list and `.bazelignore`) is tested on
    fixture trees in `projects_check_test`, and run on the real checkout like
    `repo_spec_refs_test`.

  A real-gitleaks run is in [quickstart.md](quickstart.md). CI's Bazel job does not install
  gitleaks, and the `.mise.toml` pin is the only place its version is written.
- **Rationale**: the existing pattern of `tools/agent` (fakes for external tools, real git in a
  temporary directory). The tests need no network and no real source (FR-021).
- **Alternatives considered**:
  - *Fetching gitleaks through Bazel (`http_archive`)*: writes the gitleaks version a second time,
    in `MODULE.bazel`. That is a second version source, against constitution II, unless a test
    keeps the two equal. It could be its own change if the fake proves insufficient.

## R8. Constitution, README and AGENTS.md wording

- **Decision**:
  - **Constitution III**: "A project is imported as the files of one commit of its source
    repository, not with its history. The history stays in the source, and the project records
    where it came from (`ORIGIN`). Its own release tags are prefixed with its directory
    (`<name>/vX.Y.Z`)."
  - **Constitution IV**: "Before a project is imported, the files to be copied are scanned for
    secrets and reviewed for personal data and material that may not be published. What cannot be
    published is removed in the source first, or the project is not imported."
  - **Constitution I and II**: a bullet each, saying that a freshly imported project is exempt only
    until its integration, which is that project's next work (FR-002a).
  - **Version 2.0.0**, with the date and the Sync Impact Report updated.
  - **README**: Layout, Principle 4, a section "Importing a project" (how to run it, the order,
    the list of projects not yet integrated) and Roadmap Phase 2.
  - **AGENTS.md**:
    - "Projects": imports are files only, always their own spec, and the procedure is in the
      README;
    - "Decisions and how to find them": a line whose last change is the import commit continues at
      the source and commit in `ORIGIN`, or ends there when `ORIGIN` says the history is not
      readable here;
    - "Imported projects": unchanged in substance.
- **Rationale**: the issue lists these places. Redefining III and IV is MAJOR (constitution
  Governance).
- **Alternatives considered**: *keeping "brings its history" as an option alongside files only*:
  two procedures to maintain and review, for a choice the maintainer has already made.
