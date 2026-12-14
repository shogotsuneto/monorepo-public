# Contract: `import.sh` with Rules (delta)

This contract adds to `specs/005-import-procedure/contracts/import-cli.md`. Everything not named here
is unchanged.

## Usage

```text
tools/import/import.sh --source <path-or-url> --commit <rev> --name <name>
                       --visibility public|private
                       [--history reachable|not-reachable] [--reviewed]
                       [--rules <rule-file>]
```

| Option | Meaning |
|---|---|
| `--rules` | A rule file (below), applied to the copy before the scan. Optional |

## Rule file

One rule per line, fields separated by exactly one TAB:

```text
# comment
replace<TAB><string><TAB><value>
exclude<TAB><path>
```

- Empty lines and lines starting with `#` are ignored. Any other line must be one of the two forms.
- `replace`: `<string>` at least 3 bytes, no TAB; matched exactly (bytes, case-sensitive) in
  text-file contents, paths and symlink targets; every occurrence replaced. `<value>` may be empty
  and must not contain `<string>`. Replace rules apply in file order.
- `exclude`: `<path>` is the exact path of an entry of the source commit that is not a directory
  (regular file, symlink, LFS pointer file or submodule), relative to its root, before any rename.
- The file must be a regular file, not a symlink, and its directory must be outside the target's
  work tree. It is never copied, recorded or printed.
- Messages name a rule as `rule N`, N being its line number.

## What happens to each source entry

As in [research.md R2](../research.md): left out (`excluded`), rewritten path (`renamed`), replaced
content (`replaced`), or copied as is. A rewritten or excluded path that is already taken gets the
lowest free suffix `~N` before its extension (research R2, "Taken names").

## Refusals (before any change to the target)

| Case | Message names |
|---|---|
| rule file missing, a symlink, inside the work tree, or with a malformed line | the line number |
| a replace rule present and `perl` not found | the tool |
| string shorter than 3 bytes, or value containing its own string | `rule N` |
| replace rule matching nothing; exclude path not an entry of the commit, or a directory | `rule N` |
| rewritten path invalid (empty, `.` or `..` component, leading `/`) | `rule N` |
| a replace string in the URL of a public source, which the record names | `rule N` |
| a rule's string remaining in the result | `rule N`, the rewritten path |
| no file left | — |
| a path containing a newline | the path, newline shown as `\n` |

These replace the 005 refusals on submodules, Git LFS pointer files, escaping symlinks and a
top-level `ORIGIN`, which now lead to exclusion. As in 005: on a refusal nothing in the target
changes; exit 1 (2 for usage).

## Output (stderr), additions

When `--rules` is given, before the scan:

```text
import: applying N rule(s)
```

In the file list, the markers `replaced <count>` and `renamed`. Then, when anything was left out:

```text
Left out (not copied):
  assets/team-photo.jpg  (exclude rule 3)
  vendor/lib  (submodule)
  docs/diagram.bin  (binary, matches rule 1)
```

When the unchanged copy had scan findings that the rules or exclusions removed:

```text
Scan findings in the unchanged copy, removed by the rules:
  config/app.toml:12 generic-api-key
```

And before the prompt:

```text
Differences from the source commit: 3 replaced, 1 renamed, 3 excluded; listed in ORIGIN.
```

When a rule's string occurs in the project name:

```text
warning: rule N matches the project name, which appears throughout the copy and the record
```

All paths are shown with the rules applied and any suffix added. No output line contains a rule's
string.

## Commit message, addition

When the copy differs, after the history sentence:

```text
The copy differs from that commit: <R> file(s) replaced, <N> renamed, <E> excluded, listed in ORIGIN.
```
