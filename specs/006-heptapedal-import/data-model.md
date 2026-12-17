# Data Model: Import heptapedal

The record formats are defined by `specs/005-import-procedure/contracts/origin-record.md`. This file
fixes their values for heptapedal.

## `projects/heptapedal/ORIGIN`

| Key | Value |
|---|---|
| `source` | `not recorded: private source` |
| `commit` | `99bb63657300b453d1bb728e5af6f7d504b87bb8` |
| `imported` | the UTC date of the import commit, `YYYY-MM-DD` |
| `history` | `not readable here` |
| `replaced` | each path whose content or link target the rules changed (repeated; may be absent) |
| `renamed` | each path the rules rewrote, by its new name (repeated; may be absent) |
| `excluded` | each entry left out, by its recorded name (repeated; may be absent) |

Checked by `//tools/repo:projects_test` (`specs/007-import-replacement/contracts/origin-record.md`).
No other key is allowed. Paths only: no string, reason or count.

## Import commit

- **Parent**: the last commit of this branch before the import (the approved spec and plan).
- **Subject**: `Import heptapedal from not recorded: private source at 99bb63657300` (first 12 digits, as the procedure writes it).
- **Body**: when the copy differs, the sentence "The copy differs from that commit: … listed in
  ORIGIN." (007).
- **Trailers**: `Source: not recorded: private source`, `Source-Commit: 99bb6365…` (full ID).
- **Changes**: adds `projects/heptapedal/**` (the source commit's tracked files and `ORIGIN`); adds
  the line `projects/heptapedal` to `.bazelignore`; adds heptapedal to the README list between the
  `not-yet-integrated` markers. Nothing else.
- **Must not contain**: the source's location, in any file, the message or `ORIGIN` (FR-001); any
  string of the rule files.

## States of the project

```text
(absent) --import commit--> imported, not yet integrated --integration spec--> integrated
```

- **imported, not yet integrated**: listed in README and `.bazelignore`; Bazel does not load it;
  the secret scan and `ORIGIN` check cover it; only publishability fixes allowed. This pull request
  ends in this state.
- **integrated**: the mark is removed by the integration spec (out of scope here).

## Source repository (not in this repository)

- Private; location known only to the maintainer.
- Frozen at the recorded commit; archiving it after the merge is optional (FR-006, FR-011).

## Draft directory (host, not in this repository)

- `~/import-drafts/heptapedal`: `secrets.tsv` (never opened) and `rules.tsv` (corrected by the agent
  or maintainer); kept until the merge; deleting it then is optional (FR-012, research R9).
