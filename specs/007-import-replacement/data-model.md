# Data Model: Import-Side Replacement and Exclusion

## Rules

| Kind | Fields | Rules |
|---|---|---|
| replace | number, string, value | string ≥ 3 bytes, no TAB; value no TAB, may be empty, must not contain string; must match at least once |
| exclude | number, path | exact path of an entry of the source commit that is not a directory; must exist |

`number` is the line number in the rule file and the only way a rule is named in output. Format and
refusals: [contracts/import-cli.md](contracts/import-cli.md).

## Rule file

Ordered rules; a regular file outside the target work tree; never copied, recorded or printed.

## Source entry → result

| Result | Recorded as |
|---|---|
| copied as is | — |
| content replaced (text file or symlink target) | `replaced` |
| path rewritten | `renamed` (plus `replaced` if the content changed too) |
| left out: exclude rule, binary match, submodule, LFS pointer, escaping symlink, top-level `ORIGIN` | `excluded` |

Details: [research.md R2](research.md). Rewritten and excluded paths that are already taken get the
lowest free `~N` suffix (research R2, "Taken names").

## Difference summary (shown, not recorded beyond paths)

Per replaced file its count; renamed files; left-out entries with reasons; files whose scan findings
in the unchanged copy were removed.

## `ORIGIN`

Gains repeated `replaced:`, `renamed:`, `excluded:` lines:
[contracts/origin-record.md](contracts/origin-record.md).

## Run states

```text
source tree --rules and exclusions--> staged result --checks (FR-003)--> checked
  --scan of unchanged copy (only if it differs)--> --scan of result clean--> reviewed
  --confirm--> written (one commit)
any refusal or decline --> target unchanged
```
