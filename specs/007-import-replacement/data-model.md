# Data Model: Import-Side String Replacement

## Replacement rule

| Field | Rules |
|---|---|
| number | its line number in the rule file; the only way it is named in output |
| string | ≥ 3 bytes; no TAB or newline; matched exactly, case-sensitive |
| value | any bytes but TAB and newline; may be empty; must not contain `string` |

Validation and refusals: [contracts/import-cli.md](contracts/import-cli.md).

## Rule file

Ordered rules; lives outside the target work tree; never copied, recorded or printed.

## Replacement result (in memory, for one run)

- per rule: total replacements (must be > 0);
- per file: replacements (> 0 → the file is "replaced");
- files with scan findings in the unreplaced copy (only when rules are given).

Shown to the person in the summary. Only the list of replaced paths is kept (in `ORIGIN`).

## `ORIGIN`

Gains repeated `replaced: <path>` lines: [contracts/origin-record.md](contracts/origin-record.md).

## Run states

```text
staged --validate rules--> validated --pre-scan (rules only)--> --apply--> replaced
   --post-replacement scan clean--> reviewed --confirm--> written (one commit)
any refusal or decline --> target unchanged
```
