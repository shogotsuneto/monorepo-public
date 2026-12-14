# Feature Specification: Import-Side String Replacement

**Feature Branch**: `feature/007-import-replacement`

**Created**: 2026-12-14

**Status**: Draft

**Input**: Maintainer's request in the conversation with the agent (2026-12-14, translated from
Japanese): "Can the source's location be fixed on the import side instead of in the source? Make it
possible to redact or replace values on the import side to some extent." Decided in the same
conversation: a spec of its own, separate from heptapedal's import; fixed-string replacement only
(no regular expressions, no file exclusion); usable for review concerns and for secret-scan
findings. Expanded scope, as given to Spec Kit: the procedure takes rules that replace fixed
strings with given values in the copied files before anything is written; the scan and review cover
the result after replacement; constitution IV, the import procedure's contracts, the README and
`AGENTS.md` are changed where they say findings are fixed in the source; and the import record lets
readers tell that the copy differs from the source commit, and where, without the original strings
being published. First user: heptapedal's import spec (006, on branch `feature/006-heptapedal-import`), which waits for this spec.

## Background

- **Today** (`specs/005-import-procedure`, constitution 2.0.0):
  - constitution IV: "What cannot be published is removed in the source first, or the project is
    not imported.";
  - 005 FR-013 and README "Importing a project": a finding is fixed by a new commit in the source,
    which is then imported. "The procedure has no option to drop files, so the copy always matches
    one source commit.";
  - the procedure stops on any secret-scan finding (005 FR-011), then lists the files with review
    markers (005 FR-012). For a private source it marks copied files that contain parts of the
    source's location (`names-source`), but cannot fix them;
  - `ORIGIN` and the import commit message say the files are "the tracked files of <source> at
    commit <ID>", which is exact today.
- **Why change it**: fixing in the source means a new commit in a repository that is about to be
  frozen, for a concern that exists only because of publication here (for example a private
  location in a README badge). heptapedal's import (spec 006, on branch `feature/006-heptapedal-import`) is the first
  case.
- **What stays**: files only, one source commit, scan and review before anything is written, nothing
  written without the person's confirmation, the private location never recorded, the target left
  unchanged on any failure.

## Clarifications

### Session 2026-12-14

- Q: Is the import-side change a spec of its own or part of heptapedal's import? → A: Its own spec
  (this one); heptapedal's import waits for it.
- Q: What can the import side do? → A: Replace fixed strings with given values. No regular
  expressions, no leaving files out.
- Q: May it be used for secret-scan findings, or only for review concerns? → A: Both. The scan runs
  again on the result, and the result must be clean.
- Q: Must a secret replaced in the copy also be revoked or rotated before the import? → A: No.
  Replacement in the copy is enough: only the copy is published. The procedure neither requires nor
  asks for rotation.
- Q: Where are the replaced files listed? → A: In `ORIGIN`, under a new key, so the record stays in
  one place and the record check can verify it.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Replace a review concern in the copy (Priority: P1)

The person runs an import of a private source. The review lists a file that contains the source's
location (a badge URL). Instead of changing the source, the person writes a rule "this string →
that value" and runs the import again with it. The procedure applies the rule to the files it is
about to copy, shows which files changed and how many replacements were made, reviews the result,
and writes the import only after confirmation.

**Why this priority**: this is the case that prompted the change, and it does not touch the source.

**Independent Test**: In a throwaway source whose README contains its own location, an import with a
rule that replaces the location succeeds; the copied README contains the replacement value and not
the original; the record shows that the README was changed by replacement; the location appears
nowhere in the target's new commit.

**Acceptance Scenarios**:

1. **Given** a rule whose string occurs in two copied files, **When** the import runs with it,
   **Then** every occurrence in both files is replaced, the summary lists both files with their
   counts, and the review markers are computed on the replaced content.
2. **Given** a rule whose string occurs in no copied file, **When** the import runs, **Then** it
   refuses before writing anything, naming the rule by its position, not by its string.
3. **Given** a rule set, **When** the import is written, **Then** the record says that the copy
   differs from the source commit by replacement and in which files, and contains none of the
   original strings.
4. **Given** the person declines at the review prompt, **When** the procedure exits, **Then** the
   target is unchanged.

---

### User Story 2 - Replace a secret-scan finding in the copy (Priority: P1)

The scan finds a credential in a copied file. The person writes a rule replacing it with a
placeholder and runs the import again. The procedure applies the rules first, scans the result, and
continues only if the scan is clean.

**Why this priority**: the maintainer chose to allow it, and it is where a mistake costs most: the
scan must judge what is published, not what the source holds.

**Independent Test**: In a throwaway source with a fake credential, an import without rules stops
on the finding; with a rule replacing the credential it proceeds, and the scan of the written
files is clean.

**Acceptance Scenarios**:

1. **Given** a finding and a rule that replaces the matched value, **When** the import runs,
   **Then** the scan runs on the replaced files and reports no finding, and the import continues to
   the review.
2. **Given** a rule that removes only part of a finding, **When** the import runs, **Then** the scan
   still finds it and the import stops, as today.
3. **Given** a finding replaced in the copy, **When** the person reaches the review prompt, **Then**
   the summary says that the unreplaced copy had scan findings, in which files, and that rules
   removed them; the confirmation is the usual one (005 FR-012), with no question about rotation.

---

### User Story 3 - Readers can tell the copy is not the source verbatim (Priority: P2)

A reader of `projects/<name>/` (or of the import commit) can see whether the copy equals the source
commit's files or differs by replacement, and which files differ, without learning what was
replaced.

**Why this priority**: the record is how the history is followed after an import (AGENTS.md
"Decisions and how to find them"); an unmarked difference would make it wrong.

**Independent Test**: The repository's record check accepts a record of an import with
replacements, and refuses one that is inconsistent (for example, files listed as replaced that do
not exist in the project).

**Acceptance Scenarios**:

1. **Given** an import without rules, **When** it is written, **Then** its record and commit message
   are as today (005 contracts), with nothing added.
2. **Given** an import with rules, **When** a reader opens the record and the commit message,
   **Then** both say that replacements were made and where they are listed.

---

### Edge Cases

- **A rule's string occurs in a file name or path**: replacement applies to file contents only; the
  procedure stops and lists the path, because a renamed file would break references. The path is
  fixed in the source, as today.
- **A rule's string occurs in a binary file**: the procedure stops and names the file. Replacing
  bytes in a binary can corrupt it; such a file is fixed in the source.
- **A rule's string occurs inside a symlink target**: treated like a path; the procedure stops.
- **Overlapping rules** (one string contains another, or a replacement value contains another rule's
  string): rules apply in the order given, each to the result of the previous; a rule whose value
  contains its own string is refused.
- **Empty string, or a string shorter than a minimum length**: refused, since it would match too
  broadly. [Assumption: minimum 3 characters, the same threshold the procedure uses for private
  location tokens.]
- **Replacement value empty**: allowed; the string is deleted.
- **Rule string equals the project name**: allowed only if the person confirms; the summary
  warns, because the project name appears throughout the copy and in the record.
- **The rules contain the private source's location**: expected (it is the main use). The rules
  are never written to the target, the record or the commit message.
- **Line endings and encodings**: matching is on exact bytes; a string that appears with different
  case or encoding is not matched. The review and the location check still run on the result.
- **Rules given with no finding or concern**: allowed; every rule must still match at least once.

## Requirements *(mandatory)*

### Functional Requirements

**Rules**

- **FR-001**: The procedure MUST accept an optional set of replacement rules. Each rule is a fixed
  string and the value that replaces it. Matching is exact and case-sensitive, on file contents;
  every occurrence is replaced.
- **FR-002**: Rules MUST be given from a location outside the target repository and MUST NOT be
  written into it (not the files, the record, nor the commit message). The procedure refuses a rule
  file inside the target's work tree. [Assumption: a file on the host given by path; see
  Assumptions.]
- **FR-003**: The procedure MUST refuse, before writing anything:
  - a rule whose string occurs in no copied file;
  - a rule whose string is empty or shorter than the minimum length;
  - a rule whose replacement value contains its own string;
  - a rule whose string occurs in a binary file, a path or a symlink target (edge cases).

  A refusal names the rule by its position in the rule set, never by its string.

**Order of steps**

- **FR-004**: The procedure MUST apply the rules to the staged copy before the secret scan, so that
  the scan, the review markers, the private-location check and the summary all see the content that
  will be written.
- **FR-005**: The secret scan after replacement MUST pass with no finding; otherwise the procedure
  stops as today (005 FR-011). A finding that the rules removed is not reported.
- **FR-006**: The review summary MUST list every file changed by replacement, with the number of
  replacements per file, and mark it `replaced`. It MUST NOT show the original strings.
- **FR-007**: When the unreplaced copy has secret-scan findings that the rules remove, the summary
  MUST say so and name the files (file and rule only, never the value, as 005 FR-011). Replacement
  in the copy is sufficient: the procedure MUST NOT require or ask about revoking or rotating the
  secret, which stays in the source (spec Clarifications).

**Record**

- **FR-008**: When rules were applied, the import record MUST say that the copy differs from the
  source commit by replacement and list the changed files; the commit message MUST say the same.
  Without rules, the record and message are unchanged from the 005 contracts. The changed files are
  listed in `ORIGIN` under a new key (its exact form is in this spec's contracts); the commit message
  says that replacements were made and refers to `ORIGIN` for the list.
- **FR-009**: The record MUST NOT contain the original strings, nor anything from which they can be
  recovered (such as their length or a hash).
- **FR-010**: The repository's record check (`//tools/repo:projects_test`) MUST accept the new
  record form and fail when it is inconsistent: a listed file that does not exist in the project,
  or a malformed entry.

**Documents and principles**

- **FR-011**: Constitution IV MUST allow material that cannot be published to be replaced in the
  copy by the import procedure, as well as removed in the source, with the scan and review covering
  the result. The version becomes 2.1.0 (MINOR: an existing principle materially expanded; nothing
  removed). [Assumption: MINOR; see Assumptions.]
- **FR-012**: README "Importing a project" MUST describe replacement as a way to handle a finding or
  concern, beside fixing in the source, and stop saying the copy always matches one source commit.
  `AGENTS.md` MUST be updated where it implies that a line in an imported project continues in the
  source unchanged: for a replaced file, the trail continues in the source at the recorded commit,
  with the record naming the file as replaced.
- **FR-013**: New contracts in this spec MUST define the changed command line, record and commit
  message. The 005 contracts stay as they are (merged specs are not edited); pointer comments in the
  procedure and the check MUST name this spec for the parts it changes.

**Compatibility and tests**

- **FR-014**: An import without rules MUST behave exactly as today, and the existing tests MUST pass
  unchanged.
- **FR-015**: Each behaviour in FR-001 to FR-010 MUST have a test using throwaway repositories,
  written first and seen to fail (constitution VI). The tests MUST check that no original string
  appears in the target's new commit, its record, its message, or the procedure's output.

### Key Entities

- **Replacement rule**: a fixed string and its replacement value; ordered; held outside the target
  repository.
- **Rule set**: the ordered rules for one import run.
- **Replacement summary**: per changed file, its path and number of replacements; shown to the
  person and recorded (without strings).
- **Import record** (`ORIGIN` and the import commit message): `ORIGIN` gains a key listing the files
  changed by replacement, present only when rules were applied; the message says replacements were
  made.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A review concern or a secret-scan finding in a source can be resolved in one more run
  of the import, with no new commit in the source.
- **SC-002**: In every test with rules, zero original strings appear in the target repository's new
  commit, record, commit message or the procedure's output.
- **SC-003**: For an import with replacements, a reader identifies every file that differs from the
  source commit from the record alone, in one step.
- **SC-004**: Every import without rules produces the same files, record and message as before this
  change (all existing tests pass unchanged).
- **SC-005**: Zero imports are written whose post-replacement scan has a finding.

## Assumptions

- **Rules live outside the repository**: since rules may hold a secret or a private location, they
  are given as a file on the host (or equivalent input) that is never committed. Readers here cannot
  reproduce the replacement, and do not need to: the record says which files differ.
- **Minimum length 3**: the same threshold the procedure already uses for private-location tokens.
- **Constitution version**: expanding what IV allows, without removing a duty (scan and review
  still cover everything published), is treated as MINOR (2.1.0). If the reviewer reads it as a
  redefinition, it is MAJOR (3.0.0) instead.
- **Text files only**: replacement applies to files the procedure does not mark binary.
- **No re-import**: replacement is part of one import run; it does not add a way to bring in later
  source changes (005 FR-019 stands).
- **heptapedal**: heptapedal's import spec (006, on branch `feature/006-heptapedal-import`) adopts this procedure after it merges, revising its
  FR-004, SC-002 and research R4 in its own branch.
