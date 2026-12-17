# Feature Specification: Draft Rule Files for the Import

**Feature Branch**: `feature/008-import-rule-drafts`

**Created**: 2026-12-16

**Status**: Draft

**Input**: Issue #11 and the maintainer's requests in the conversation with the agent (translated
from Japanese). 2026-12-15: inputs a person would write are drafted by a tool or an agent, and the
person only makes small corrections; a person may also run an agent on the host, in a mode that
asks for confirmation on each action. 2026-12-16: the picture below was shared in the conversation
and confirmed before this spec was written. Rule files may be several, so that the secrets go in a
file of their own that an agent must not read, and everything else in a file the agent works with.
First user: heptapedal's import (spec 006, on branch `feature/006-heptapedal-import`), which waits
for this spec.

## Background

- **Today** (`specs/007-import-replacement`): `tools/import/import.sh --rules <file>` takes one rule
  file, kept outside the checkout, with `replace<TAB>string<TAB>value` and `exclude<TAB>path` lines.
  The person writes it by hand: they read the scan findings and the review list, then type each
  string and value. For a secret-scan finding, this means copying the secret out of the source by
  hand. The procedure names rules by line number only and never prints their strings.
- **Why change it**: writing the file by hand is more work than the maintainer expects a person to
  do, and copying secrets by hand passes them through the person's (or an agent's) screen.
- **What stays**: the rule file format and its effects (007), the scan and review of the result,
  nothing written to the target without the person typing `yes`, no rule string in the output, the
  record or the commit.

## Clarifications

### Session 2026-12-16 (picture shared in the conversation before the spec)

- Q: Who writes the rules? → A: A draft mode of the import writes them; the person or an agent only
  corrects them.
- Q: Which values does the draft use? → A: Fixed values. A secret is replaced by `REDACTED`. For a
  private source, the URL forms of its location are replaced by this repository's URL (the
  project's new home), which keeps README badges and `repository` fields meaningful.
- Q: The single names that make up the location (host, owner, repository name) are also matched by
  the private-location check, but an owner name may be public anyway (for example in a licence).
  → A: The draft makes no rule for them; it notes where they occur, and a rule is added by hand if
  needed.
- Q: Can there be several rule files? → A: Yes. The draft writes the secrets into one file that no
  one opens, and everything else into another that the agent may read and edit. The import takes
  several rule files.
- Q: Roles? → A: The agent on the host (or the person) runs the draft and reviews and edits the
  non-secret file. No one opens the secret file. The person runs the final import (see below),
  reviews the list and types `yes`.
- Q: What if a suggested exclusion is accepted for a file that also holds a secret, so that the
  secret's rule no longer matches anything in the copy? → A: Not refused: a rule that matches only
  inside files left out by an exclude rule counts as matching. The secret file need not be edited.
- Q: What if there are no secret-scan findings? → A: No secret file is written.
- Q: How are agents kept from reading the secret file: a deny rule committed in the repository's
  agent settings, instructions for each host's settings, or the agent rules only? → A: A deny rule
  committed in the repository's agent settings, together with the rule in `AGENTS.md` (a shell can
  still read the file).

### Session 2026-12-16 (clarify)

- Q: Who runs the final import, which ends with the review list and the `yes` prompt? → A: The
  person, in their own terminal: the agent hands over the complete command as one line to paste, and
  the person reads the list and types `yes`. An agent's shell cannot pass the prompt to the person,
  and the 005 guarantee (a person reads the real list before anything is written) stays.
- Q: Are the drafted exclusions (files with a credentials or personal-data marker, or a finding that
  cannot be a rule) in force or commented-out suggestions? → A: In force. Publishing cannot be
  undone, while a file left out can be added later; keeping one takes deleting its lines, and every
  left-out file is listed with its reason before `yes`.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Draft the rules, correct a few lines, import (Priority: P1)

An agent on the host runs the import in draft mode for a private source with a secret in a config
file, the source's URL in its README badge and `Cargo.toml`, and a file named like credentials. The
draft mode stops before writing anything to the target and writes two files into a new directory
outside the checkout: the secret rule in the secret file, the location rules and an exclusion
of the credentials-like file in the other. Its output says, for each draft rule, which file, line and location it
covers, without any string. The agent reads the non-secret file, keeps or deletes the exclusion, and hands
the person the import command with both files, as one line to paste. The person runs it in their own
terminal, reads the list and types `yes`.

**Why this priority**: this is the requested change; it removes the hand-written rule file.

**Independent Test**: In a throwaway private source with a fake secret, its own URL in two files
and a `credentials.json`, a draft run writes the two files with the expected rules; an import with
both files unchanged succeeds, leaving out `credentials.json`, and its scan is clean; the secret, the location
and the single names appear nowhere in the output of either run, nor in the target's new commit.

**Acceptance Scenarios**:

1. **Given** a source with a secret-scan finding, **When** the draft mode runs, **Then** the secret
   file holds a replace rule for the found value with the value `REDACTED`, preceded by a comment
   line naming the file, line and scanner rule, and is readable by its owner only.
2. **Given** a private source whose location occurs in copied files, **When** the draft mode runs,
   **Then** the other file holds a replace rule for each URL form of the location that occurs, with
   this repository's URL as value, ordered so that longer forms come first.
3. **Given** the drafts unchanged, **When** the import runs with both files, **Then** it proceeds to
   the review prompt without a refusal and with a clean scan, unless a finding could not be drafted
   (User Story 3).
4. **Given** the draft directory already holds a draft file, **When** the draft mode runs, **Then**
   it stops without changing them.

---

### User Story 2 - Several rule files (Priority: P1)

The person or agent passes the secret file and the other file to the import. Rules apply in the
order the files are given, and within a file in line order. Every message names a rule by its file
name and line number.

**Why this priority**: the separation of secrets from the rest depends on it.

**Independent Test**: An import with two rule files applies both; a refusal caused by a rule in the
second file names that file and line; the same file given twice is refused.

**Acceptance Scenarios**:

1. **Given** two rule files whose rules both match, **When** the import runs, **Then** both apply
   and the output names neither string.
2. **Given** a rule in the second file that matches nothing, **When** the import runs, **Then** it
   refuses, naming the second file's name and the line.
3. **Given** a rule that matches only inside a file another rule excludes, **When** the import runs,
   **Then** it is not refused, and the excluded file is recorded as excluded, not as replaced.

---

### User Story 3 - What the draft cannot settle (Priority: P2)

Some concerns have no rule a tool can write: a single name (host, owner or repository name) of a
private source, a finding whose value cannot be a rule (shorter than 3 bytes, or holding a TAB or
newline), a file whose name suggests personal data. The draft notes them in the non-secret file as
comments, or excludes the file, so the agent or person decides.

**Why this priority**: the draft must not hide what still needs a decision.

**Independent Test**: A source where the owner name occurs alone in a licence and a finding of two
bytes exists: the draft writes a comment for the owner name's locations and an exclusion of
the file with the short finding, and the output lists both as needing a decision.

**Acceptance Scenarios**:

1. **Given** a private source whose owner name occurs alone in a file, **When** the draft mode
   runs, **Then** the non-secret file holds a comment naming that file, without the name, and no
   rule for it.
2. **Given** a finding whose value cannot be a rule, **When** the draft mode runs, **Then** the
   non-secret file holds an exclusion of its file, and the secret file holds no rule
   for it.
3. **Given** a file with a `credentials?` or `personal-data?` review marker, **When** the draft mode
   runs, **Then** the non-secret file holds an exclusion of it, after a comment line naming the
   marker; deleting those two lines keeps the file.

---

### Edge Cases

- **Draft and rules together**: a draft run may take rule files too; the drafts then cover only what
  remains after those rules. The draft never repeats a rule the given files already contain.
  The drafted files are named so that they never share a name with a given rule file (FR-007).
- **The same secret found several times**: one rule.
- **A secret in a binary file**: drafted like any other; the 007 behaviour then leaves the file out.
- **A public source**: no location rules and no single-name comments; secrets and review markers
  are drafted as for a private source.
- **Nothing to draft**: no file is written, and the output says so.
- **The draft directory**: created when missing; must be outside the checkout and not a symlink, as
  for a rule file.
- **Two rule files with the same name** (in different directories): refused, since messages name a
  rule by file name.
- **A path holding the location**: the drafted lines show it rewritten by the drafted rules; the
  review list before them shows it as an import without those rules would.
- **The scan finds something in a file the draft also excludes**: the secret rule is still drafted,
  so that deleting the exclusion is enough to keep the file; while the exclusion stays, User Story 2
  scenario 3 applies.

## Requirements *(mandatory)*

### Functional Requirements

**Draft mode**

- **FR-001**: The import MUST offer a draft mode, given a directory. It MUST run the same steps as an
  import up to the review list (preconditions, fetch, the given rules, the private-location check,
  the scan, the review list), MUST NOT stop on scan findings or review concerns, MUST NOT ask for
  confirmation, and MUST NOT change the target.
- **FR-002**: The draft mode MUST write into the directory:
  - a secret file holding, for each distinct value found by the secret scan that can be a rule, a
    replace rule with the value `REDACTED`, after a comment line naming the file, line and scanner
    rule of each finding. It MUST be readable and writable by its owner only, and MUST NOT be
    written when it would hold no rule;
  - a non-secret file holding everything else: for a private source, a replace rule for each URL
    form of the location that occurs in the copy (with and without scheme, user and `.git`
    suffix), longest first, with this repository's URL as value; comment lines naming the files in
    which a single name of the location (host, owner, repository name, as the private-location check
    uses them) still occurs; exclude rules, each after a comment line naming the reason, for files
    with a `credentials?` or `personal-data?` marker and for files with a finding that cannot be a
    rule. These exclusions are in force as drafted: keeping such a file takes deleting its lines. It MUST NOT be
    written when it would hold nothing.
- **FR-003**: Every drafted replace rule MUST match something in the copy as it stands after the
  given rules and the drafted rules before it, so that the drafts pass the 007 checks unchanged.
- **FR-004**: The draft mode MUST refuse, before writing, a directory inside the checkout, a
  symlink, or one that already holds a draft file.
- **FR-005**: The draft mode's output MUST name each drafted line by file name and line number, with
  what it covers (file and line of a finding, files of a location form, marker), and MUST NOT
  contain any drafted string: no secret, location or single name. Paths in these lines are shown as
  they will be published, with the drafted rules applied. The review list printed before them is the
  import's, unchanged.

**Several rule files**

- **FR-006**: The import MUST accept rule files repeatedly. Rules apply in the order the files are
  given, and within a file in line order. The 007 checks apply across all of them: a value MUST NOT
  contain its own string, every string must be gone from the result.
- **FR-007**: Messages MUST name a rule as `<file name> line <N>`. Two rule files with the same file
  name, or the same file given twice, MUST be refused.
- **FR-008**: A replace rule that matches only inside entries left out by an exclude rule MUST NOT be
  refused as matching nothing. Such entries are recorded as excluded only.

**Documents**

- **FR-009**: README "Importing a project" MUST describe the draft, the two files, their roles, and
  the order draft → correct → import, with the final import run by the person in their own terminal
  from one command an agent may prepare. An agent MUST NOT pass `--reviewed` or answer the prompt
  for the person. `AGENTS.md` MUST say that agents never open, print or edit the
  secret file. The import's refusal on scan findings MUST point to the draft mode.
- **FR-009a**: The repository's committed agent settings (`.claude/settings.json`) MUST deny agents
  reading a draft secret file, wherever its directory is, so that no host has to configure it. A
  shell can still read it, so the `AGENTS.md` rule of FR-009 applies as well.
- **FR-010**: New contracts in this spec MUST define the changed command line, the draft files and
  the draft output. The 007 contracts stay as they are; pointer comments in the procedure MUST name
  this spec for the parts it changes.

**Compatibility and tests**

- **FR-011**: An import with one rule file or none MUST behave as in 007, except that messages name
  a rule with its file name.
- **FR-012**: Each behaviour in FR-001 to FR-008 MUST have a test using throwaway repositories,
  written first and seen to fail (constitution VI). Every test MUST check that no drafted string
  appears in the output, and that no rule string appears in the target's new commit.

### Key Entities

- **Draft directory**: outside the checkout; holds the drafts of one import.
- **Secret file**: the drafted secret rules; opened by no one.
- **Non-secret file**: the other drafted rules, comments and suggested exclusions; read and edited
  by the agent or person.
- **Rule file** (007): either draft file, or any file written by hand; several per import.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: For a source whose only concerns are secret-scan findings and its own location, the
  import succeeds with the drafts unchanged: zero lines written by hand.
- **SC-002**: Keeping a file the draft excludes takes deleting its lines in the non-secret file only;
  no line of the secret file is ever edited.
- **SC-003**: In every test, zero drafted strings appear in the output of the draft or the import,
  and zero rule strings in the target's new commit.
- **SC-004**: The secret file is never opened by an agent in the documented flow: every step the
  agent takes reads only the output and the non-secret file.
- **SC-005**: Every existing import test passes, with rule names in messages changed to include the
  file name.

## Assumptions

- **File names**: the draft files are named `secrets.tsv` and `rules.tsv` inside the draft
  directory, with a number added when a given rule file already has that name; they are rule files
  in the 007 format.
- **Same preconditions as an import**: the draft mode runs on the import spec's branch from the root
  of the checkout, like the import. The import spec is written and pushed before the draft, as
  today.
- **This repository's URL** is the value for location rules, not the project's path inside it: it
  is what a `repository` field expects, and a badge or link then points at the right repository.
- **No rotation**: as in 007, a replaced secret need not be rotated.
- **Scope**: the draft covers secret-scan findings, the private location and review markers. Other
  review concerns (for example personal data inside an ordinary text file) are added by the agent or
  person, as today.
- **The 007 refusal on matching nothing** stays for every other case: a rule that matches nothing at
  all is still refused.
