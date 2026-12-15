# Contract: `ORIGIN` with Differences (delta)

This contract adds to `specs/005-import-procedure/contracts/origin-record.md`. Everything not named
here is unchanged.

## New keys: `replaced`, `renamed`, `excluded`

```text
# Where this project came from. Written by tools/import/import.sh (specs/005-import-procedure).
source: not recorded: private source
commit: 3f2c…(full ID)
imported: 2026-12-20
history: not readable here
replaced: Cargo.toml
replaced: README.md
renamed: deploy/example.yaml
excluded: assets/team-photo.jpg
excluded: vendor/lib
```

| Key | Present | Value |
|---|---|---|
| `replaced` | when a file's content (or a symlink's target) was changed by a replace rule | its path in the project |
| `renamed` | when a path was rewritten by a replace rule | its new path in the project |
| `excluded` | when an entry of the source commit was left out | its path with the rules applied |

- These three keys may repeat: one line per path, after the four existing keys, grouped in the order
  above, sorted within each group. The other keys still appear at most once.
- They are allowed only in an imported project's record, not with `source: created in this
  repository`.
- A file both renamed and replaced appears under both keys, by its new path.
- Paths are relative to the project directory; they contain no newline. They are the names the
  import assigned, including any `~N` suffix, so at import an `excluded` value never names a path
  that exists in the project.
- The lines describe the copy as imported. Later changes to the project's files (a replaced file
  deleted, a file added at an excluded path) do not update them, and the record is not edited after
  the import.
- Nothing else about a difference is recorded: no reason, count, rule number, string, length or hash.

## Check (`//tools/repo:projects_test`), additions

Fails, naming the project, when:

- any of the three keys appears in a `created in this repository` record;
- a value is empty, or repeated within its key;
- a value is not a relative path inside the project (empty, `.` or `..` component, leading `/`);
- a `replaced` or `renamed` value is `ORIGIN`.

The values are not compared with the project's files: those change after the import, the record
does not. That they match at import is the import procedure's own guarantee, tested there.
