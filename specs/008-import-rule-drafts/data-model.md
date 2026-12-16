# Data Model: Draft Rule Files for the Import

## Draft directory

- A directory on the host, outside the checkout, not a symlink; created with mode 700 when missing.
- Holds the drafts of one import run. A run refuses a directory that already holds `secrets*.tsv`
  or `rules*.tsv` (research R9).

## Secret file (`secrets.tsv`)

- A rule file in the 007 format, mode 600, written only when it holds a rule.
- Content, per distinct secret value, longest value first:

  ```text
  # <published path>:<line> <scanner rule>      (one line per finding of this value)
  replace<TAB><secret value><TAB>REDACTED
  ```

- Opened by no one: denied to agents by `.claude/settings.json` and `AGENTS.md`.

## Non-secret file (`rules.tsv`)

- A rule file in the 007 format, mode 600, written only when it holds a line other than its header.
- Content, in this order:
  1. location rules (private source given as a URL), longest form first, each after
     `# location (<form>): <published paths>`;
  2. exclusions in force, each after `# <reason>`: `credentials?`, `personal-data?`, or
     `a scan finding that cannot be a rule: <path>:<line> <scanner rule>`;
  3. notes: `# a single name of the source occurs in: <published paths>`.
- Read and edited by the agent or person.

## Rule names in messages

- `<base name of the rule file> line <N>` for every rule and every malformed line, in both modes.
- Two rule files with the same base name are refused.

## Draft output

- After the review list: one line per drafted line (file and line, kind, what it covers), then the
  `--rules` options to pass, secret file first. No string of a rule appears (contracts/import-cli.md).
