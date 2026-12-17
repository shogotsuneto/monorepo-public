# Research: Import-Side Replacement and Exclusion

The procedure being changed is `tools/import/import.sh` (`specs/005-import-procedure`). Its steps
are referred to by the numbers in its comments: 1 target, 2 tools, 3 source, 4–5 tree and staging,
6 scan and review, 7 write and commit.

## R1. How rules are given: a rule file outside the target

- **Decision**: a new option `--rules <file>`. One rule per line, fields separated by a TAB:
  - `replace` TAB `<string>` TAB `<value>`
  - `exclude` TAB `<path>`

  Empty lines and lines starting with `#` are ignored. Rules apply in file order. The file must be a
  regular file (not a symlink) whose directory is outside the target's work tree.
- **Rationale**:
  - the rules hold what must not be published. A file outside the work tree cannot be committed by
    accident (FR-002); command-line arguments would land in shell history and process listings;
  - a leading keyword keeps the two kinds unambiguous and leaves room for no others;
  - TAB and newline cannot occur in a string or path worth naming here, so the format needs no
    quoting. A string with a TAB or newline cannot be replaced; the file that holds it can still be
    excluded;
  - refusing a symlinked file keeps the "outside the work tree" check lexical (bash 3.2 and BSD
    tools have no `readlink -f`).
- **Alternatives considered**: one option per rule (history, escaping); a committed rule file with
  hashed strings (a hash confirms a guess, FR-011); JSON or TOML (needs a parser on the host).

## R2. What happens to each source entry

Applied to the source commit's tree, in this order, before anything is staged for the scan:

| Entry | Result | Recorded as |
|---|---|---|
| submodule | left out | `excluded` (reason in summary: submodule) |
| Git LFS pointer file | left out | `excluded` (LFS pointer) |
| top-level `ORIGIN` | left out | `excluded` (would be overwritten by the record) |
| path named by an `exclude` rule | left out | `excluded` (exclude rule N) |
| binary file whose content contains a replace string | left out | `excluded` (binary match, rule N) |
| path containing a replace string | copied under the rewritten path | `renamed` |
| symlink whose target contains a replace string | target rewritten | `renamed` if its path changed too; `replaced` otherwise |
| symlink pointing outside the project (before or after rewriting) | left out | `excluded` (escaping symlink) |
| text file whose content contains a replace string | copied with replacements | `replaced` |
| anything else | copied as is | — |

A file can be both `renamed` and `replaced`. Excluded paths are recorded with the rules applied to
them, so the record and summary never hold a replace string. An `exclude` rule may name any entry
that is not a directory (file, symlink, LFS pointer, submodule); naming an entry that would be left
out anyway counts as a match.

- **Taken names** (maintainer's answer): a rewritten path, or the recorded path of an excluded
  entry, that is already taken gets the lowest free suffix `~N` (N ≥ 2) before the extension of its
  last component: `x/example.png` → `x/example~2.png`, `docs/notes` → `docs/notes~2`,
  `.env` → `.env~2`, `a.tar.gz` → `a.tar~2.gz`. Names are assigned in passes: first every entry
  copied under its unchanged path claims it (and `ORIGIN` is claimed), then rewritten copied entries,
  then excluded entries, each in source path order (byte order). A path also counts as taken when it
  is a directory of the copy; for an excluded entry, when another excluded entry recorded it. When a
  rewritten path would put a file under a name that is a copied file, that directory component gets
  the suffix instead (`x` a file, `x/z.txt` → `x~2/z.txt`). Copied entries come before excluded ones
  so that a record line never takes a name a file needs. The result is deterministic, and no name
  depends on an original string.
- **Why not a hash**: the only distinguishing input is the original path, which contains the hidden
  string. A hash of it would let a reader confirm a guess (FR-011). A counter reveals nothing but
  that a name was taken.
- **Why suffix excluded names too**: an excluded entry exists only as a record line. Without the
  suffix, `excluded: x/example.png` could name a file that is present, which would mislead readers
  and fail the record check.

- **Binary**: the same test as the `binary` review marker (a NUL byte in the first 8000 bytes).
  Replacing bytes inside a binary can corrupt it, and gitleaks may not see inside it; leaving it out
  is the safe result (maintainer's answer).
- **Rename instead of exclude** (maintainer's answer): the content is kept, and a reference to the
  path in another text file is usually rewritten by the same rule. A reference built at run time may
  break; the project is not built until its integration, which fixes it.
- **Rationale for excluding the 005 stoppers**: the maintainer does not change sources. Each case
  is listed before confirmation, so nothing is left out silently; integration can bring content
  back where it is needed.

## R3. Order inside the run

1. Parse and validate the rule file (format; strings ≥ 3 bytes; value not containing its string).
2. Walk the source tree, deciding each entry per R2, staging the copy with replacements, renames and
   rewritten link targets; count replacements per file and matches per rule (contents, paths,
   targets).
3. Assign free names to rewritten and excluded entries (R2, "Taken names"). Refuse: a rule with
   zero matches; an exclude path that is not an entry of the commit, or is a directory; an invalid
   rewritten path; a rule string remaining anywhere in the staged copy (contents, paths, targets);
   no file left.
4. If the copy differs from the source in any way, scan the **unchanged** copy (staged separately,
   excluded entries that are files included) and keep only `file:line rule` of its findings, for
   the summary. Exit status ignored.
5. Match the private-location tokens (`names-source`) on the staged result.
6. Step 6 as today on the staged result: the scan (must be clean), the review markers and the
   summary, now with the difference listing (FR-009).

- **Rationale**: FR-007 (everything after sees what is written), FR-008 (the scan that decides is
  the scan of the result). Step 3's last-but-one check gives SC-002 for the files whatever the rule
  order.
- **Without rules, on a source 005 accepted**: steps 1, 3 and 4 do nothing; step 6 runs once; output
  and commit are as today (FR-016).
- **Paths in the pre-scan listing**: shown with the rules applied, like every other path.

## R4. How strings are replaced: perl, fixed strings, bytes

- **Decision**: replacement in contents uses `perl` in byte mode with quoted literals (`\Q...\E`,
  slurp mode, no locale), reading the rules from a temporary copy of the replace rules rather than
  from the command line. Paths and link targets are rewritten in bash, rebuilt from the parts
  around each occurrence (`${var%%"$s"*}`, `${var#*"$s"}`, the string quoted so it is literal); the
  replacement part of `${var//pat/rep}` is avoided, because bash 3.2 and 5.2 treat quotes, `&` and
  backslashes in it differently. `perl` is checked at step 2, only when `--rules` holds a replace rule.
- **Rationale**: content replacement must be exact and binary-safe on text files with any line
  endings, including a missing final newline. `sed` has no fixed-string mode and differs between GNU
  and BSD; `awk` rewrites line endings. `perl` ships with macOS and with the Linux images used here
  (perl 5.40 in the agent container). Paths are short single strings, for which bash is exact.
- **Alternatives considered**: a pure bash loop over file contents (loses NUL bytes and trailing
  newlines); a compiled helper (needs a build and distribution for a host tool).

## R5. The record: `replaced:`, `renamed:`, `excluded:` lines in `ORIGIN`

- **Decision**: after the four existing keys, one line per path, grouped and sorted:
  `replaced: <path>`, `renamed: <path>`, `excluded: <path>`, paths relative to the project
  directory, with the rules applied. These three keys may repeat; the others may not. Nothing else
  is recorded: no reasons, counts, rule numbers, lengths or hashes (FR-011).
- **Rationale**: the maintainer chose `ORIGIN`. One line per path needs no separator. Reasons stay
  in the summary: a reader needs to know that a file differs, not why, and a reason such as "binary
  match" would hint at a string. `renamed` lists the new path only, since the old one may contain a
  replaced string.
- **Paths with a newline** (git allows them, rarely seen): such a path cannot be one record line, so
  the import refuses, naming the path with the newline shown as `\n`. It is the one case left that
  a rule file cannot resolve.
- **Check** (`//tools/repo:projects_test`, FR-012): the keys only in an imported record; values are
  relative paths inside the project; `replaced` and `renamed` never name `ORIGIN`; no path repeated
  within a key. The paths are not compared with the project's files. An earlier draft required
  `replaced`/`renamed` paths to exist and `excluded` paths not to; it was dropped during review,
  because the record describes the import commit and the files change afterwards (deleting a
  replaced file, or adding a file at an excluded path such as a submodule's, would have failed the
  check until the record was edited, which would falsify it).
- **Alternatives considered**: a separate file next to `ORIGIN` (not chosen); recording reasons.

## R6. The commit message

- **Decision**: when the copy differs, after the history sentence:
  `The copy differs from that commit: <R> file(s) replaced, <N> renamed, <E> excluded, listed in
  ORIGIN.` The first body line stays "Files only: the tracked files of <source>". Without
  differences the message is unchanged.

## R7. Secrets replaced in the copy

- **Decision**: replacement or exclusion in the copy is sufficient (maintainer). The summary lists
  "scan findings in the unchanged copy, removed by the rules or exclusions" as `file:line rule`.
  The confirmation prompt is unchanged.
- **Risk accepted**: a secret replaced here stays live in the source, which is private and archived
  after the import; who can read it is unchanged.

## R8. Constitution and documents

- **Decision**:
  - constitution IV, first bullet: "Before a project is imported, the files to be copied are scanned
    for secrets (gitleaks) and reviewed for personal data and material that may not be published.
    What cannot be published is removed in the source, replaced or left out in the copy by the import
    procedure, or the project is not imported. The scan and review cover the files as they will be
    published, and the import record names every file that differs from the source." Version
    2.0.0 → 2.1.0 (MINOR), Sync Impact Report updated;
  - README "Importing a project": the command shows `[--rules <file>]`; the finding bullet describes
    the rule file and drops "remove the material in the source" and "the copy always matches one
    source commit"; the `ORIGIN` bullet mentions the three keys; submodules and LFS pointers are left
    out and recorded;
  - AGENTS.md "Decisions and how to find them": a line in a file listed as replaced or renamed
    continues in the source at the recorded commit, where it may differ by the replaced strings or
    name;
  - pointer comments in `import.sh`, `check_projects.sh` and `tools/import/BUILD.bazel` name this
    spec for the parts it changes.
- **Alternative considered**: MAJOR (3.0.0), if the reviewer reads it as a redefinition of IV.

## R9. Tests

- **Decision**: extend `tools/import/tests/import_test.sh` and `tools/repo/projects_check_test.sh`,
  with throwaway repositories and the fake gitleaks (it reports files containing `FAKE-SECRET`).
  Each case is written first and seen to fail. Every case with rules asserts that no rule string
  appears in the target's new commit (tree, paths, message), `ORIGIN`, or stdout and stderr.
- **Cases**: replace in two files (counts, record, message, whole `ORIGIN` compared); rule string
  equal to the project name warned; rule matching nothing; exclude path missing; exclude path a
  directory; exclude of a symlink and of a submodule; empty, short, self-containing strings; rename
  a path and a reference to it; rename collisions resolved by `~2`, `~3`; an excluded name collision
  resolved by `~2`; invalid renamed path; symlink retargeted; symlink retargeted
  outside → excluded; binary match → excluded; string reintroduced by a later rule; rule file inside
  the work tree; rule file a symlink; secret found without rules, removed by replace, removed by
  exclude, partly removed still found; `names-source` gone after replacing the location; submodule,
  LFS pointer, escaping symlink, top-level `ORIGIN` → excluded (replacing the 005 refusal cases);
  nothing left → refused; decline → unchanged target; `perl` missing → refused; record check cases
  for the three keys.
- **Portability**: the existing portability test keeps covering `import.sh`.
