# Feature Specification: Import-Side Replacement and Exclusion

**Feature Branch**: `feature/007-import-replacement`

**Created**: 2026-12-14

**Status**: Draft

**Input**: Maintainer's request in the conversation with the agent (2026-12-14, translated from
Japanese): "Can the source's location be fixed on the import side instead of in the source? Make it
possible to redact or replace values on the import side to some extent." Followed by: "Nothing is
done on the source side. Where something cannot be replaced, exclude those files and record it",
and "Copy with the name changed, and add exclusion by path too." Expanded scope: the procedure takes
a rule file that replaces fixed strings and leaves out named files before anything is written; the
scan and review cover the result; constitution IV, the import procedure's contracts, the README and
`AGENTS.md` are changed where they say findings are fixed in the source; and the import record lets
readers tell that the copy differs from the source commit, and where, without the original strings
being published. First user: heptapedal's import (spec 006, on branch
`feature/006-heptapedal-import`), which waits for this spec.

## Background

- **Today** (`specs/005-import-procedure`, constitution 2.0.0):
  - constitution IV: "What cannot be published is removed in the source first, or the project is
    not imported.";
  - 005 FR-013 and README "Importing a project": a finding is fixed by a new commit in the source,
    which is then imported. "The procedure has no option to drop files, so the copy always matches
    one source commit.";
  - the procedure stops on any secret-scan finding (005 FR-011), and on submodules, Git LFS pointer
    files, symlinks pointing outside the project, and a top-level `ORIGIN` in the source (005
    FR-006 and edge cases). Each is fixed in the source;
  - for a private source it marks copied files that contain parts of the source's location
    (`names-source`), but cannot fix them;
  - `ORIGIN` and the import commit message say the files are "the tracked files of <source> at
    commit <ID>", which is exact today.
- **Why change it**: the maintainer does not change sources before importing them. Every concern
  must be resolvable on the import side, and the record must say exactly how the copy differs.
- **What stays**: files of one source commit, scan and review before anything is written, nothing
  written without the person's confirmation, the private location never recorded, the target left
  unchanged on any failure.

## Clarifications

### Session 2026-12-14

- Q: Is the import-side change a spec of its own or part of heptapedal's import? → A: Its own spec
  (this one); heptapedal's import waits for it.
- Q: What can the import side do? → A: Replace fixed strings with given values (no regular
  expressions). Extended below.
- Q: May it be used for secret-scan findings, or only for review concerns? → A: Both. The scan runs
  again on the result, and the result must be clean.
- Q: Must a secret replaced in the copy also be revoked or rotated before the import? → A: No.
  Replacement in the copy is enough: only the copy is published. The procedure neither requires nor
  asks for rotation.
- Q: Where are the changed files listed? → A: In `ORIGIN`, so the record stays in one place and the
  record check can verify it.
- Q: What if a string cannot be replaced (in a binary file, a path, a symlink target)? → A: Nothing
  is done in the source. A binary file containing the string is left out and recorded. A path or
  symlink target containing it is rewritten by the same rule: the file is copied under the new name,
  and the record lists it as renamed, by its new name.
- Q: Can files be left out by path, for concerns no string identifies (an image with personal data,
  a file whose whole content may not be published)? → A: Yes, by exact path, recorded as excluded.
- Q: Submodules, Git LFS pointer files and symlinks pointing outside the project stop the import
  today. → A: They are left out and recorded instead.
- Q: What if a rewritten name is already taken (by a copied file, another rewritten one, or an
  excluded entry's recorded name)? → A: It gets a numbered suffix that is free, instead of the import
  being refused. A hash is not used, since a hash of the original path would let a reader confirm a
  guess of the hidden string.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Replace a review concern in the copy (Priority: P1)

The person runs an import of a private source. The review lists a file that contains the source's
location (a badge URL). The person writes a rule "this string → that value" and runs the import
again with it. The procedure applies the rule to the files it is about to copy, shows which files
changed and how many replacements were made, reviews the result, and writes the import only after
confirmation.

**Why this priority**: this is the case that prompted the change.

**Independent Test**: In a throwaway source whose README contains its own location, an import with a
rule that replaces the location succeeds; the copied README contains the replacement value and not
the original; the record lists the README as replaced; the location appears nowhere in the
target's new commit.

**Acceptance Scenarios**:

1. **Given** a rule whose string occurs in two copied text files, **When** the import runs with it,
   **Then** every occurrence in both files is replaced, the summary lists both files with their
   counts, and the review markers are computed on the replaced content.
2. **Given** a rule that matches nothing (no content, path or link target), **When** the import
   runs, **Then** it refuses before writing anything, naming the rule by its line number, not by its
   string.
3. **Given** the person declines at the review prompt, **When** the procedure exits, **Then** the
   target is unchanged.

---

### User Story 2 - Replace a secret-scan finding in the copy (Priority: P1)

The scan finds a credential in a copied file. The person writes a rule replacing it with a
placeholder and runs the import again. The procedure applies the rules first, scans the result, and
continues only if the scan is clean.

**Why this priority**: the scan must judge what is published, not what the source holds.

**Independent Test**: In a throwaway source with a fake credential, an import without rules stops
on the finding; with a rule replacing the credential it proceeds, and the scan of the written
files is clean.

**Acceptance Scenarios**:

1. **Given** a finding and a rule that replaces the matched value, **When** the import runs,
   **Then** the scan of the result reports no finding, and the summary says which files had
   findings that the rules removed (file and rule only).
2. **Given** a rule that removes only part of a finding, **When** the import runs, **Then** the scan
   still finds it and the import stops, as today.

---

### User Story 3 - Leave out what cannot be published (Priority: P1)

The review shows files that cannot be fixed by a string: an image with a person's face, a database
with real user data. The person adds an exclusion for each exact path. The procedure leaves them
out, lists them as excluded in the summary, and records them. Entries the procedure cannot copy
(submodules, Git LFS pointer files, symlinks pointing outside the project, a top-level `ORIGIN`)
are left out and recorded the same way, without the person writing anything.

**Why this priority**: without it, some concerns could only be fixed in the source, which the
maintainer does not do.

**Independent Test**: In a throwaway source with a submodule and two files to drop, an import with
two exclusions succeeds; the three paths are absent from the copy, listed in the summary and in the
record.

**Acceptance Scenarios**:

1. **Given** an exclusion for a path that exists in the source, **When** the import runs, **Then**
   the file is not copied and is recorded as excluded.
2. **Given** an exclusion for a path that is not a file in the source, **When** the import runs,
   **Then** it refuses (a typo would otherwise publish the intended file), naming the rule by its
   line.
3. **Given** a source with a submodule, an LFS pointer file or an escaping symlink, **When** the
   import runs without rules, **Then** it continues, leaving each out; the summary lists them with
   the reason, and the record lists them as excluded.

---

### User Story 4 - Strings in names and binary files (Priority: P2)

A rule's string also occurs in a file name (`deploy/acme-internal.yaml`), in a symlink's target, and
inside a binary file. The procedure copies the named file as `deploy/example.yaml`, points the
symlink at the rewritten target, and leaves the binary file out. The summary and record show the
renamed file by its new path only, and the excluded binary by its path with the rules applied.

**Why this priority**: it completes "nothing is done in the source" for strings; less frequent than
stories 1–3.

**Independent Test**: In a throwaway source with such a file name, symlink and binary file, an
import succeeds; the string appears nowhere in the copy, the record, the message or the output; the
record lists the renamed file and the excluded binary by their rule-applied paths.

**Acceptance Scenarios**:

1. **Given** a path containing a rule's string, **When** the import runs, **Then** the file is
   copied under the path with the rule applied, and recorded as renamed by that path.
2. **Given** two paths that become the same after the rules, or a rewritten path already taken by a
   copied file, **When** the import runs, **Then** the later one in source path order gets the
   lowest free suffix `~2`, `~3`, … before its extension (`x/example~2.png`), and is recorded under
   that name.
3. **Given** a rewritten path that is not a valid relative path (empty component, `..`, leading
   `/`), **When** the import runs, **Then** it refuses, naming the rule.
4. **Given** a symlink whose target contains a rule's string, **When** the import runs, **Then** the
   link is copied with the rule applied to its target; if the new target points outside the
   project, the link is left out and recorded as excluded.
5. **Given** a binary file containing a rule's string, **When** the import runs, **Then** it is left
   out and recorded as excluded.

---

### User Story 5 - Readers can tell the copy is not the source verbatim (Priority: P2)

A reader of `projects/<name>/` (or of the import commit) can see whether the copy equals the source
commit's files, and if not, which files were changed, renamed or left out, without learning what
was replaced.

**Why this priority**: the record is how the history is followed after an import (AGENTS.md
"Decisions and how to find them"); an unmarked difference would make it wrong.

**Independent Test**: The repository's record check accepts the record of an import with
replacements, renames and exclusions, and refuses an inconsistent one.

**Acceptance Scenarios**:

1. **Given** an import that 005 would have accepted, run without rules, **When** it is written,
   **Then** its record and commit message are as in the 005 contracts, with nothing added.
2. **Given** an import with any difference from the source, **When** a reader opens the record and
   the commit message, **Then** both say so, and the record lists every replaced, renamed and
   excluded path.

---

### Edge Cases

- **Overlapping rules** (one string contains another, or a value contains another rule's string):
  rules apply in file order, each to the result of the previous. A rule whose value contains its own
  string is refused. If any rule's string still occurs anywhere in the result (contents, paths, link
  targets), the import refuses.
- **Empty string, or one shorter than 3 bytes**: refused, since it would match too broadly.
- **Replacement value empty**: allowed; a path that becomes invalid is refused (story 4, scenario 2).
- **Rule string equals the project name**: allowed; the summary warns, because the name appears
  throughout the copy and in the record.
- **The rules contain the private source's location or a secret**: expected. The rule file is never
  written to the target, the record or the commit message, and its strings never appear in output.
- **An exclusion names a path that a replacement would also rename**: exclusions are matched on the
  source's paths, before renaming; the excluded path is recorded with the rules applied.
- **An exclusion names a directory**: refused; exclusions name entries exactly. [Assumption: exact
  paths only, no directories or patterns.] Any other entry may be named: a regular file, a symlink,
  an LFS pointer file, or a submodule (already left out; the rule counts as matched).
- **Excluding everything**: an import with no file left is refused.
- **A rewritten path or an excluded entry's recorded path is already taken** (by a file copied
  under its own name, an earlier rewritten path, an earlier recorded exclusion, a directory, or the
  top-level `ORIGIN`): the numbered suffix of FR-005 is added. Files copied under their own,
  unchanged path always keep it.
- **A path containing a newline**: cannot be written as one record line; refused, with the path
  shown escaped. The one case a rule file cannot resolve.
- **Line endings and encodings**: matching is on exact bytes; the review still runs on the result.
- **A scan finding in a file that is then excluded**: listed as removed, like a replaced one.

## Requirements *(mandatory)*

### Functional Requirements

**Rules**

- **FR-001**: The procedure MUST accept an optional rule file with two kinds of rules:
  - **replace**: a fixed string and the value that replaces it. Matching is exact and
    case-sensitive; every occurrence is replaced, in text-file contents, in paths and in symlink
    targets;
  - **exclude**: the exact path of an entry in the source commit that is not a directory (a regular
    file, symlink, LFS pointer file or submodule), which is not copied.
- **FR-002**: The rule file MUST be given from a location outside the target repository and MUST NOT
  be written into it (not the files, the record, nor the commit message). The procedure refuses a
  rule file inside the target's work tree.
- **FR-003**: The procedure MUST refuse, before writing anything:
  - a replace rule whose string occurs nowhere (contents, paths, link targets), or an exclude rule
    whose path is not an entry of the source commit, or is a directory;
  - a replace rule whose string is empty or shorter than 3 bytes, or whose value contains its own
    string;
  - a rewritten path that is not a valid relative path (empty component, `..`, leading `/`);
  - any rule's string remaining anywhere in the result;
  - a copy with no file left;
  - a path containing a newline.

  A refusal names a rule by its line number in the rule file, never by its string.

**What the copy contains**

- **FR-004**: A text file containing a replace rule's string MUST be copied with the string replaced.
  A file the procedure treats as binary that contains it MUST be left out.
- **FR-005**: A path containing a replace rule's string MUST be copied under the path with the rules
  applied. A symlink target containing it MUST be rewritten the same way; a symlink whose rewritten
  target points outside the project MUST be left out. When a rewritten path, or the recorded path of
  an excluded entry, is already taken, it MUST get the lowest free numbered suffix `~N` (N ≥ 2)
  inserted before the extension of its last component (appended when there is none), decided in
  source path order (rewritten copied entries before excluded ones). Files copied under their
  unchanged path keep it, and the top-level `ORIGIN` counts as taken. No hash or other value derived from an original string is used.
- **FR-006**: The following MUST be left out instead of stopping the import (changing 005 FR-006):
  submodules, Git LFS pointer files, symlinks pointing outside the project, and a top-level `ORIGIN`
  in the source. Files named by exclude rules MUST be left out.

**Order of steps**

- **FR-007**: The procedure MUST apply exclusions, renames and replacements to the staged copy before
  the secret scan, so that the scan, the review markers, the private-location check and the summary
  all see exactly what will be written.
- **FR-008**: The secret scan of the result MUST pass with no finding; otherwise the procedure stops
  as today (005 FR-011). When the copy differs from the source, the procedure MUST also scan the
  unchanged copy and list, in the summary, the files with findings that the changes removed (file,
  line and rule only, never the value; paths with the rules applied). Replacement is sufficient for
  a secret: the procedure MUST NOT require or ask about revoking or rotating it.
- **FR-009**: The review summary MUST list every replaced file with its count of replacements,
  every renamed file by its new path, and every left-out entry by its path with the rules applied,
  with the reason (exclude rule, binary match, submodule, LFS pointer, escaping symlink, top-level
  `ORIGIN`). It MUST NOT show any rule's string or any path before the rules were applied.

**Record**

- **FR-010**: When the copy differs from the source commit in any way, `ORIGIN` MUST list every
  replaced, renamed and excluded path (with the rules applied), under one key per kind, and the
  commit message MUST say that the copy differs and that `ORIGIN` lists how. An import with no
  difference keeps the 005 record and message unchanged.
- **FR-011**: The record MUST NOT contain the rules' strings, nor anything from which they can be
  recovered (their length, a hash, a count per rule), nor the reasons for exclusion.
- **FR-012**: The repository's record check (`//tools/repo:projects_test`) MUST accept the new keys
  and fail when they are malformed: an empty value; a value that is not a relative path inside the
  project; `ORIGIN` as a replaced or renamed path; a path repeated within a key; the keys in a
  `created in this repository` record. It MUST NOT compare the paths with the project's current
  files: the lines record the copy as imported, and the files change after the import (a replaced
  file deleted, a file added at an excluded path) without the record being edited.

**Documents and principles**

- **FR-013**: Constitution IV MUST allow material that cannot be published to be replaced or left
  out in the copy by the import procedure, as well as removed in the source, with the scan and
  review covering the result and the record naming every difference. The version becomes 2.1.0
  (MINOR). [Assumption: MINOR; see Assumptions.]
- **FR-014**: README "Importing a project" MUST describe the rule file and the record, and stop
  saying that findings are fixed in the source and that the copy always matches one source commit.
  `AGENTS.md` MUST say that a line in a replaced or renamed file continues in the source at the
  recorded commit, where it may differ by the replaced strings or name.
- **FR-015**: New contracts in this spec MUST define the changed command line, rule file, record and
  commit message. The 005 contracts stay as they are; pointer comments in the procedure and the check
  MUST name this spec for the parts it changes.

**Compatibility and tests**

- **FR-016**: An import that 005 accepted, run without rules, MUST produce the same files, record,
  message and output as before.
- **FR-017**: Each behaviour in FR-001 to FR-012 MUST have a test using throwaway repositories,
  written first and seen to fail (constitution VI). Every test with rules MUST check that no rule
  string appears in the target's new commit, its record, its message, or the procedure's output.

### Key Entities

- **Replace rule**: a fixed string and its replacement value.
- **Exclude rule**: an exact source path to leave out.
- **Rule file**: the ordered rules for one import run; held outside the target repository.
- **Difference summary**: replaced files with counts, renamed files, left-out entries with reasons;
  shown to the person, not recorded beyond the paths.
- **Import record** (`ORIGIN` and the commit message): lists replaced, renamed and excluded paths
  when the copy differs; unchanged otherwise.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Every concern found by the scan or the review can be resolved by a rule file and one
  more run of the import, with zero changes in the source (except a path containing a newline).
- **SC-002**: In every test with rules, zero rule strings appear in the target's new commit, record,
  commit message or the procedure's output.
- **SC-003**: For an import with differences, a reader identifies every replaced, renamed and
  excluded file from the record alone, in one step.
- **SC-004**: Every import 005 accepted produces, without rules, the same result as before: every
  existing test passes unchanged, except those that asserted a refusal now replaced by exclusion.
- **SC-005**: Zero imports are written whose scan of the result has a finding.

## Assumptions

- **Rules live outside the repository**: they may hold a secret or a private location, so they are
  given as a file on the host that is never committed. Readers here cannot reproduce the changes and
  do not need to: the record says which files differ.
- **Minimum length 3**: the same threshold the procedure uses for private-location tokens.
- **Constitution version**: expanding what IV allows, without removing its duty (scan and review
  what is published), is treated as MINOR (2.1.0). If the reviewer reads it as a redefinition, it
  is MAJOR (3.0.0) instead.
- **Exact paths only** for exclusions: no directories, no patterns.
- **Changed 005 tests**: the 005 cases asserting a refusal on submodules, LFS pointers, escaping
  symlinks and a top-level `ORIGIN` change to assert exclusion (FR-006). This is the only change to
  existing behaviour without rules.
- **No re-import**: rules are part of one import run (005 FR-019 stands).
- **heptapedal**: its import spec (006) adopts this procedure after it merges, revising its FR-004,
  SC-002, edge cases and research R4 in its own branch.
