# Contract: The Origin Record and the Projects Check

## `projects/<name>/ORIGIN`

Every directory directly under `projects/` holds an `ORIGIN` file. It is plain text (UTF-8, LF line
endings) with one `key: value` per line. Lines that are empty or start with `#` are ignored. Keys
are lowercase and appear at most once. Unknown keys are an error, so a typo is caught.

### Imported project

```text
# Where this project came from. Written by tools/import/import.sh (specs/005-import-procedure).
source: https://github.com/<owner>/<repo>
commit: 3f2c…(full ID, 40 or 64 lowercase hex digits)
imported: 2026-12-20
history: in the source repository, archived
```

| Key | Required | Value |
|---|---|---|
| `source` | yes | A location readers can open, or exactly `not recorded: private source` |
| `commit` | yes | The full ID of the copied source commit: 40 (SHA-1) or 64 (SHA-256) lowercase hex digits |
| `imported` | yes | `YYYY-MM-DD`, the UTC date of the import commit |
| `history` | yes | Exactly `in the source repository, archived` or `not readable here` |

Two constraints link the keys:

- `source: not recorded: private source` requires `history: not readable here`. A private source
  cannot be read by readers here.
- `history: in the source repository, archived` requires a `source` that is a location, not the
  private form.

### Project created here

```text
source: created in this repository
```

This form has no other keys.

## The import commit's message

```text
Import <name> from <source> at <short ID>

Files only: the tracked files of <source>
at commit <full ID>,
copied by tools/import/import.sh (specs/005-import-procedure).
<history sentence>

Source: <source>
Source-Commit: <full ID>
```

The history sentence is one of these:
- "The project's earlier history is in the source repository."
- "The project's earlier history is not readable here."

`<source>` is the `source` value of `ORIGIN`, including the private form. For a private source, the
script refuses to commit if the message or `ORIGIN` contains the location it was given, or the
location's host, owner or repository name taken from it (FR-008a). Two strings are not checked:
- the repository name when it equals the project name, which the directory `projects/<name>/`
  shows anyway;
- strings shorter than 3 characters, which would match by accident.

The same strings decide the `names-source` marker.

## The list of projects not yet integrated (README)

The README holds the list between two marker lines. Each entry is one line per project, sorted by
name:

```markdown
<!-- not-yet-integrated:start -->
- `projects/<name>/`: imported YYYY-MM-DD
<!-- not-yet-integrated:end -->
```

An empty list holds no lines between the markers. The import script adds the project's line, and
the integration pull request removes it.

## `.bazelignore`

A project that is not yet integrated has the line `projects/<name>` in the root `.bazelignore`. No
other line in `.bazelignore` starts with `projects/`.

## `//tools/repo:projects_test`

The test runs on the real checkout, tagged `local` and `external` like `repo_spec_refs_test`. Its
logic is `tools/repo/check_projects.sh ROOT`, which is tested on fixture trees by
`projects_check_test`. It fails with one line per problem, naming the project, in each of these
cases:

1. A directory under `projects/` has no `ORIGIN`.
2. An `ORIGIN` file has a missing, empty, unknown or repeated key, a malformed value, or breaks one
   of the constraints between keys.
3. A `projects/` line in `.bazelignore` is not exactly `projects/<name>` for an existing project
   directory.
4. The set of projects in the README list differs from the set of `projects/<name>` lines in
   `.bazelignore`, or the README markers are missing or appear more than once.
5. A README entry's date differs from that project's `imported` value.

It passes on an empty `projects/` (only `.gitkeep`), with an empty list.

## `//tools/repo:repo_spec_refs_test` (changed)

The file list it hands to the tool leaves out files under any `projects/<name>/` named in
`.bazelignore`. Every other file is checked as before.
