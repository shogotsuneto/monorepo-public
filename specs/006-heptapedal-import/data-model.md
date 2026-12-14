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

Checked by `//tools/repo:projects_test`. No other key is allowed.

## Import commit

- **Parent**: the last commit of this branch before the import (the approved spec and plan).
- **Subject**: `Import heptapedal from not recorded: private source at 99bb63657300` (first 12 digits, as the procedure writes it).
- **Trailers**: `Source: not recorded: private source`, `Source-Commit: 99bb6365…` (full ID).
- **Changes**: adds `projects/heptapedal/**` (the source commit's tracked files and `ORIGIN`); adds
  the line `projects/heptapedal` to `.bazelignore`; adds heptapedal to the README list between the
  `not-yet-integrated` markers. Nothing else.
- **Must not contain**: the source's location, in any file, the message or `ORIGIN` (FR-001).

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
- Frozen at the recorded commit; archived after the merge (FR-006, FR-011).
