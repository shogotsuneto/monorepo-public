# Contract: `ORIGIN` with Replaced Files (delta)

This contract adds to `specs/005-import-procedure/contracts/origin-record.md`. Everything not named
here is unchanged.

## New key: `replaced`

```text
# Where this project came from. Written by tools/import/import.sh (specs/005-import-procedure).
source: not recorded: private source
commit: 3f2c…(full ID)
imported: 2026-12-20
history: not readable here
replaced: Cargo.toml
replaced: README.md
```

| Key | Required | Value |
|---|---|---|
| `replaced` | no; present only when the import replaced strings | A path relative to the project directory, of a file whose content differs from the source commit by replacement |

- `replaced` is the only key that may appear more than once: one line per file, sorted, no path
  twice.
- It is allowed only in an imported project's record, not with `source: created in this repository`.
- Each path names an existing regular file under the project, and is not `ORIGIN` itself.
- Nothing else about a replacement is recorded: no original string, no length, no hash, no count.

## Check (`//tools/repo:projects_test`), additions

Fails, naming the project, when:

- `replaced` appears in a `created in this repository` record;
- a `replaced` value is empty, names `ORIGIN`, names a path that is not an existing regular file
  under the project, or is repeated.
