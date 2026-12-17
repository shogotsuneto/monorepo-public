# Research: Draft Rule Files for the Import

Decisions for [spec.md](spec.md). Each: decision, rationale, alternatives.

## R1. The draft mode's shape

- **Decision**: `tools/import/import.sh ... --draft-rules <dir>`. It runs steps 1 to 6 of the import
  with the same preconditions (import spec's branch, clean checkout, root of the checkout, pinned
  gitleaks) and the given `--rules`, prints the review list as an import does, and then writes the
  drafts instead of asking for confirmation. It does not stop on scan findings or `names-source`
  files, never writes to the target, and exits 0 after writing (or after saying there is nothing
  to draft). `--draft-rules` and `--reviewed` together are a usage error. perl is required in draft
  mode (R2, R3).
- **Rationale**: the draft must see exactly what an import would copy, so it reuses the steps rather
  than a second tool; the review list it prints is the one the person will see at the end, so the
  agent can work from it. The maintainer asked for no extra scripts (2026-12-14).
- **Alternatives**: a separate `draft_rules.sh` (duplicates fetching, rules and scan); drafting
  inside a normal import run before the prompt (mixes the agent's step with the person's).

## R2. Getting the secret values without showing them

- **Decision**: in draft mode the scan of the result runs without `--redact`, writing its JSON
  report into the temporary directory, which is created with `umask 077`. A perl script (core
  `JSON::PP`) reads the report and writes the secret file directly: one rule per distinct `Secret`
  value, after `# <file>:<line> <rule-id>` comment lines for each finding of that value. No secret
  passes through a shell variable, an argument or the output. The listing of findings (file, line,
  rule) is read from the same report, as today.
- A finding cannot be a rule when its `Secret` is empty, shorter than 3 bytes, holds a TAB, CR or
  newline (a private key block, for example), or occurs inside `REDACTED`. Its file is excluded
  instead (R6).
- **Rationale**: gitleaks' `Secret` field is the captured credential, not the whole line, so the
  rule changes only the value. perl and `JSON::PP` ship with macOS and every Linux perl since 5.14.
- **Alternatives**: `Match` (the whole matched text; would also rewrite key names); re-reading the
  file at the reported line (fragile for multi-line findings); jq (not installed everywhere).

## R3. Order of application and the guarantee that every drafted rule matches (FR-003)

- **Decision**: the import command passes `secrets.tsv` first, then `rules.tsv`, and the README and
  the draft output say so. The draft simulates exactly that order over the staged copy (text-file
  contents with the 007 binary test, paths, symlink targets), in one perl process: secret rules
  longest first, then each candidate location form longest first. A candidate is written only if it
  still occurs after the rules before it. So the drafts pass the 007 checks ("matches nothing",
  "string remaining") unchanged.
- **Rationale**: a secret could contain part of the location, or one location form contain
  another; ordering and simulation make the outcome certain rather than likely.
- **Alternatives**: re-running the import internally with the drafts as a check (a second fetch and
  scan for the same result).

## R4. Location forms and their values

- **Decision**: only for a private source given as a URL. From host, owner and repository (as
  parsed for the private-location check), the candidate forms are, longest first:
  `https://<host>/<owner>/<repo>.git`, `https://<host>/<owner>/<repo>`, the same with `ssh://git@`
  and `git@<host>:<owner>/<repo>(.git)`, then the bare `<host>/<owner>/<repo>`. Values: forms with
  a scheme or the scp form become `https://github.com/shogotsuneto/monorepo-public` (with `.git`
  when the form had it); the bare form becomes `github.com/shogotsuneto/monorepo-public`. The value
  is a constant in `import.sh` next to a pointer comment: this repository is public, and its URL is
  what a `repository` field or a badge should name. A bare-path private source gets no forms, only
  the single-name comments (R5).
- **Rationale**: the maintainer chose this repository's URL as the value (spec, clarifications);
  keeping the bare form bare keeps module-path-like text valid.
- **Alternatives**: the project's path inside this repository (not what `repository` fields take);
  deriving the URL from `git remote` (differs per checkout).

## R5. Single-name comments

- **Decision**: after the simulation (R3), the draft lists, for each single name the private-location
  check uses (host, owner, repository name; at least 3 characters; not the project name), the files
  in which it still occurs as a whole word. Names that this repository's own URL contains (for
  example its host and owner) are left out: they are public already, and the drafted values put them
  into the copy. Comments name files only, never the name.
- **Note**: the import's existing `names-source` review marker is unchanged (FR-011): files with the
  replaced URL may still be marked there.
- **Alternatives**: a rule per name (the clarification rejected it: an owner name may be public).

## R6. Drafted exclusions

- **Decision**: in force (clarification): `exclude<TAB><source path>` after a `# <reason>` comment,
  for files with a `credentials?` or `personal-data?` review marker and for files with a finding that
  cannot be a rule. The path is the entry's source path (before any rename), as an exclude rule
  takes it. Entries already left out are skipped.
- **Rationale**: publishing cannot be undone; deleting two lines keeps a file.

## R7. Several rule files

- **Decision**: `--rules` repeats. Each file is checked as in 007 (regular file, not a symlink,
  outside the checkout). Two files with the same base name are refused. Every message that named
  `rule N` or `rule file line N` now says `<base name> line N`; the 007 checks run across all
  files. Rules apply in the order given, then line order.
- **Rationale**: the base name is enough to tell the drafted files apart and is safe to show.
- **Alternatives**: a position index (`rules 2 line 3`), harder to read.

## R8. A rule that matches only inside excluded entries (FR-008)

- **Decision**: when a replace rule matches nothing in the copy, the procedure also searches the
  entries left out by exclude rules (their paths, and their blob contents from the bare clone). If it
  occurs there, the rule is not refused. Those entries stay recorded as excluded only.
- **Rationale**: the drafts are made against the copy without the person's later edits; accepting
  or keeping an exclusion must not require editing the secret file.

## R9. The draft directory and file names

- **Decision**: created with mode 700 when missing; refused when it is a symlink, inside the
  checkout, or already holds `secrets*.tsv` or `rules*.tsv`. Files are written with `umask 077`
  (mode 600). Names are `secrets.tsv` and `rules.tsv`; when a given `--rules` file has the same base
  name, `-2`, `-3`, ... is added before `.tsv`.

## R10. Keeping agents from reading the secret file (FR-009a)

- **Decision**: `.claude/settings.json` gains two deny rules, `Read(//**/secrets*.tsv)` and
  `Edit(//**/secrets*.tsv)`. A `//` pattern is anchored at the filesystem root, so it applies to the
  draft directory wherever it is; `secrets*.tsv` covers the numbered names (R9). A deny rule cannot
  be overridden by user or local settings. `AGENTS.md` forbids opening, printing or editing the file
  by any means, because the rule does not stop every shell command (a script that opens files
  itself, for example).
- **Source**: Claude Code permissions documentation (code.claude.com/docs/en/permissions): "`//path`
  Absolute path from filesystem root"; "`Read(//**/.env)` blocks any `.env` anywhere on the
  filesystem"; Read deny rules also apply to Grep, Glob and, best effort, to file commands in Bash
  such as `cat`; "If a tool is denied at any level, no other level can allow it." The exact pattern
  with a wildcard in the name is inferred from the `//**/.env` example, so the quickstart checks it
  on the host.
- **Side effect**: any file named `secrets*.tsv` anywhere is unreadable to agents run with this
  repository's settings. Accepted: the name is specific, and the rule only ever denies.
- **Alternatives**: instructions for each host's settings, or the agent rules only (the maintainer
  chose the committed rule).

## R11. Output of the draft mode

- **Decision**: after the review list, a block:

  ```text
  Draft written to <dir> (nothing was imported):
    secrets.tsv line 2   replace   config.toml:2 github-pat
    rules.tsv line 2     replace   location (https form): README.md, Cargo.toml
    rules.tsv line 4     exclude   .env.local [credentials?]
    rules.tsv line 5     note      a single name of the source occurs in: LICENSE
  Import with: --rules <dir>/secrets.tsv --rules <dir>/rules.tsv
  ```

  Paths shown are the published paths, with the given and the drafted rules applied (from the
  simulation, R3). No string of any rule appears. The review list printed before the block is the
  import's own and is not changed: a path holding the location shows there as it would in an import
  without the drafted rules (found by analysis; spec FR-005).

## R12. Tests

- **Decision**: a new `sh_test` `//tools/import:draft_test` (`tests/draft_test.sh`) sharing
  `tests/lib.sh`; the fake gitleaks reports the real matched token as `Secret` unless `--redact` is
  given, like gitleaks. Every case asserts that no drafted string appears in the output (the
  existing `assert_no_leak`). `import_test.sh` gains the several-files cases and its `rule N`
  expectations change to `<file> line N` (SC-005). The portability test covers the new file.
