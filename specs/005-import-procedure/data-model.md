# Data Model: Import Procedure

Everything here is files and git objects; there is no database.

## Source repository

- **Location**: what `--source` names (a path or URL). It is recorded only for a public source.
- **Visibility**: `public` | `private` (`--visibility`).
- **History reachability**: `reachable` (public, archived, not deleted) | `not-reachable`.
  `private` implies `not-reachable`.
- **Object format**: SHA-1 or SHA-256. It is not converted; the commit ID is recorded as the source
  shows it.
- **After the import**: frozen. Later commits there are not brought in (spec FR-014).

## Source commit

- **Full ID**: 40 or 64 lowercase hex digits, resolved from `--commit`.
- **Tree entries**: path, mode (`100644`, `100755`, `120000`, `160000`), blob.
  - Mode `160000` (submodule): refused.
  - A blob that is an LFS pointer: refused.
  - A `120000` entry whose target leaves `projects/<name>/`: refused.

## Imported project (`projects/<name>/`)

- **Name**: `^[a-z0-9]+(-[a-z0-9]+)*$`. Unique among `projects/` directories and release tag
  prefixes.
- **Files**: exactly the tree of the source commit, plus `ORIGIN`.
- **State**:

```text
 (none) ──import PR──▶ not yet integrated ──integration PR──▶ integrated
```

  - **not yet integrated**: `.bazelignore` has `projects/<name>`, and the README list has the
    project. Bazel and the repository-convention checks skip it, while the secret scan and the
    `ORIGIN` check still cover it. No changes other than publishability fixes (spec FR-017a).
  - **integrated**: neither line is present. All checks apply.
  - A project created here starts as integrated, with `ORIGIN` holding
    `source: created in this repository`.

## Origin record (`projects/<name>/ORIGIN`)

Fields: `source`, `commit`, `imported`, `history`. The format, the constraints between fields and
the check are in [contracts/origin-record.md](contracts/origin-record.md).

## Import commit

- **Parent**: the target branch's previous `HEAD`. The branch is the import spec's
  `feature/NNN-<name>-import`.
- **Paths changed**: `projects/<name>/**`, `.bazelignore` and `README.md` (the list entry). Nothing
  else changes.
- **Message**: names the source (or the private form) and the full source commit ID
  ([contracts/origin-record.md](contracts/origin-record.md)).

## "Not yet integrated" list (README)

One line per project between `<!-- not-yet-integrated:start -->` and `<!-- not-yet-integrated:end -->`,
sorted by name. It equals the set of `projects/<name>` lines in `.bazelignore` (checked).
