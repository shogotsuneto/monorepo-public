# Research: Import-Side String Replacement

The procedure being changed is `tools/import/import.sh` (`specs/005-import-procedure`). Its steps
are referred to by the numbers in its comments: 1 target, 2 tools, 3 source, 4–5 tree and staging,
6 scan and review, 7 write and commit.

## R1. How rules are given: a rule file outside the target, tab-separated

- **Decision**: a new option `--replace <file>`. The file holds one rule per line,
  `<string><TAB><value>`; empty lines and lines starting with `#` are ignored. Rules apply in file
  order. The file must be a regular file (not a symlink) whose directory is outside the target's
  work tree; otherwise the procedure refuses at step 1.
- **Rationale**:
  - the rules hold what must not be published (a private location, a secret). A file outside the
    work tree cannot be committed by accident (FR-002); command-line arguments would land in shell
    history and in process listings;
  - a tab cannot occur inside a fixed string worth replacing in practice, and a line cannot contain
    a newline, so the format needs no quoting or escaping. The cost — a string with a tab or a
    newline cannot be replaced — is accepted; such content is fixed in the source;
  - refusing a symlinked file keeps the "outside the work tree" check lexical and simple (bash 3.2
    and BSD tools have no `readlink -f`).
- **Alternatives considered**:
  - one `--replace <string>=<value>` option per rule: leaks into shell history; `=` would need
    escaping;
  - a rule file inside the repository with the originals hashed: a hash lets a reader confirm a
    guess, which FR-009 forbids; and it would add a committed file only the host can use;
  - JSON or TOML rules: need a parser the host may not have (constitution I tooling aside, the
    script stays dependency-light).

## R2. Where replacement happens: between staging and the scan

- **Decision**: after step 5 (the staged copy exists, refusals for submodules, LFS and escaping
  symlinks done) and before step 6. Order inside the new step:
  1. validate every rule (empty, shorter than 3 bytes, value containing its own string → refuse);
  2. refuse if a rule's string occurs in a staged path or a symlink target;
  3. refuse if a rule's string occurs in a file the procedure treats as binary (the same test as the
     `binary` marker: a NUL byte in the first 8000 bytes);
  4. if any rule is given, run the scan once on the **unreplaced** copy and keep only the list of
     files with findings (exit status ignored, nothing printed but `file:line rule`);
  5. apply the rules to every text file, counting replacements per rule and per file;
  6. refuse any rule with zero replacements;
  7. refuse if any rule's string still occurs anywhere in the staged copy (a later rule's value
     reintroducing an earlier string);
  8. continue to step 6 as today: the scan, the review markers (including `names-source`) and the
     summary see only the replaced copy.
- **Placement in the script**: the new step goes before the private-location tokens are matched
  against the staged files (end of step 5 today), so `names-source` is computed on the replaced copy.
- **Rationale**: FR-004 (everything after sees what will be written), FR-005 (the scan that decides
  is the post-replacement scan), FR-007 (the pre-replacement scan tells the person what the rules
  removed). Step 7 of the list gives SC-002 for the files without depending on rule order.
- **Without rules**: none of this runs, and step 6 runs exactly once, as today (FR-014). The scan is
  the slowest step, so the second run is paid only when rules are given.
- **Refusal messages** name a rule as `rule N` (its line number in the file), never its string
  (FR-003).

## R3. How strings are replaced: perl, fixed strings, bytes

- **Decision**: replacement uses `perl` in byte mode with quoted literals
  (`\Q...\E`, `-0777` slurp, no locale), reading the rules from the file itself rather than from the
  command line. `perl` is checked at step 2, only when `--replace` is given.
- **Rationale**: the replacement must be exact and binary-safe on text files with any line endings,
  including a missing final newline. `sed` has no fixed-string mode and differs between GNU and BSD;
  `awk` rewrites line endings and cannot see a missing final newline. `perl` ships with macOS and
  with the Linux images the host, the agent container and CI use (checked in the container:
  perl 5.40). Passing strings through a file keeps them out of process listings.
- **Alternatives considered**: a pure bash loop over `${var//old/new}` — reads the whole file into
  a variable, loses NUL bytes and trailing newlines, slow; a small compiled helper — would need a
  build and a distribution path for a host tool.

## R4. The record: `replaced:` lines in `ORIGIN`

- **Decision**: when rules were applied, `ORIGIN` gains one line per changed file,
  `replaced: <path relative to projects/<name>/>`, after the four existing keys, sorted. `replaced`
  is the only key that may repeat. Nothing else about the replacement is recorded: no counts, no
  rule numbers, no lengths, no hashes (FR-009).
- **Rationale**: the maintainer chose `ORIGIN` (spec Clarifications). One line per path needs no
  separator inside paths; a repeated key fits the existing `key: value` grammar, which the check
  already parses line by line. Counts are shown to the person in the summary but not kept: the
  reader's question is "which files differ", and fewer details mean less to reason about.
- **Path restrictions**: a replaced file's path must not contain a newline; such a file stops the
  import (it cannot be one `replaced:` line). Other paths are written as they are.
- **Check** (`//tools/repo:projects_test`, FR-010): `replaced` only in an imported record (not with
  `created in this repository`); each value names an existing regular file under the project, not
  `ORIGIN`; no path twice.
- **Alternatives considered**: a single `replaced:` value with a separator (breaks on paths with
  that separator); a separate file next to `ORIGIN` (option B, not chosen).

## R5. The commit message

- **Decision**: when rules were applied, the message's body gains, after the history sentence:
  `Strings were replaced on import in N file(s), listed under "replaced:" in ORIGIN.` The first
  body line stays "Files only: the tracked files of <source>" — it remains true of which files were
  taken. Without rules the message is unchanged.
- **Rationale**: a reader of `git log` sees the difference without opening `ORIGIN`, and the
  message points to the list rather than duplicating it.

## R6. Secrets replaced in the copy

- **Decision**: per the maintainer, replacement in the copy is sufficient. The summary says
  "scan findings in the unreplaced copy, removed by --replace:" followed by `file:line rule` lines
  from the pre-replacement scan. There is no question about rotation; the confirmation prompt is
  unchanged.
- **Rationale**: spec Clarifications; FR-007. The `file:line rule` form is the one 005 already prints
  on a finding, which never includes the value.
- **Risk accepted**: a secret replaced here stays live in the source. The source is private and
  archived after the import; who can read it is unchanged by the import.

## R7. Constitution and documents

- **Decision**:
  - constitution IV, first bullet, becomes: "Before a project is imported, the files to be copied
    are scanned for secrets (gitleaks) and reviewed for personal data and material that may not be
    published. What cannot be published is removed in the source first, replaced in the copy by the
    import procedure, or the project is not imported. The scan and review cover the files as they
    will be published, after any replacement, and the import record names every file that differs
    from the source." Version 2.0.0 → 2.1.0 (MINOR: the principle is expanded; its duty — scan and
    review what is published — is unchanged). Sync Impact Report updated;
  - README "Importing a project": the import command shows `[--replace <file>]`; the bullet "A scan
    finding or a review concern" describes both routes and drops "the copy always matches one source
    commit"; the `ORIGIN` bullet mentions `replaced:`;
  - AGENTS.md "Decisions and how to find them": a line in a file listed under `replaced:` continues
    in the source at the recorded commit, where it may differ by the replaced strings;
  - pointer comments in `import.sh`, `check_projects.sh` and `tools/import/BUILD.bazel` name this spec
    for the parts it changes (FR-013).
- **Rationale**: FR-011, FR-012, FR-013. The 005 contracts are merged records and are not edited;
  this spec's contracts describe the change as a delta.
- **Alternative considered**: MAJOR (3.0.0), if the reviewer reads the change as redefining IV. The
  spec's Assumptions leave that call to the review.

## R8. Tests

- **Decision**: extend `tools/import/tests/import_test.sh` and `tools/repo/projects_check_test.sh`
  with throwaway repositories, as 005 does; the fake gitleaks already reports files containing
  `FAKE-SECRET`, which serves the secret case. Each case is written first and seen to fail
  (constitution VI). Every case with rules asserts that no original string appears in the target's
  new commit (tree and message), `ORIGIN`, or the procedure's stdout and stderr (SC-002).
- **Cases**: replace in two files (counts, `replaced:` lines, message sentence); rule matching
  nothing; empty and too-short strings; value containing its own string; string in a path; in a
  symlink target; in a binary file; reintroduced by a later rule; rule file inside the work tree;
  rule file a symlink; secret found without rules, removed with rules, partly removed still found;
  `names-source` marker gone after replacing the location; declining at the prompt leaves the
  target unchanged; without `--replace` the output and commit are byte-identical to before
  (existing cases unchanged); `perl` missing with `--replace` is refused at step 2.
- **Portability**: the existing portability test keeps covering `import.sh` (bash 3.2, BSD tools).
