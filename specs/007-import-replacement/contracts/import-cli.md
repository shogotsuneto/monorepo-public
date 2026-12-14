# Contract: `import.sh` with Replacement (delta)

This contract adds to `specs/005-import-procedure/contracts/import-cli.md`. Everything not named here
is unchanged.

## Usage

```text
tools/import/import.sh --source <path-or-url> --commit <rev> --name <name>
                       --visibility public|private
                       [--history reachable|not-reachable] [--reviewed]
                       [--replace <rule-file>]
```

| Option | Meaning |
|---|---|
| `--replace` | A rule file (below). Its strings are replaced in the copied files before the scan. Optional; without it the procedure behaves exactly as in 005 |

## Rule file

- Plain text, one rule per line: `<string>` TAB `<value>`. Exactly one TAB per rule line.
- Empty lines and lines starting with `#` are ignored.
- `<string>`: at least 3 bytes; no TAB, no newline. Matched exactly (bytes, case-sensitive).
- `<value>`: may be empty (the string is deleted); must not contain its own `<string>`.
- Rules apply in file order, each to the result of the ones before.
- The file must be a regular file, not a symlink, and its directory must be outside the target's
  work tree. It is never copied, recorded or printed.
- A rule is named in messages as `rule N`, N being its line number in the file.

## Additional refusals (before any change to the target)

| Case | Message names |
|---|---|
| rule file missing, a symlink, inside the work tree, or with a malformed line | the file's line number |
| `--replace` given and `perl` not found | the tool |
| string empty or shorter than 3 bytes; value contains its own string | `rule N` |
| string occurs in a staged path or a symlink target | `rule N` and the path |
| string occurs in a binary file | `rule N` and the path |
| a replaced file's path contains a newline | the path, escaped |
| rule made zero replacements | `rule N` |
| a rule's string still occurs after all rules (reintroduced) | `rule N` and the path |

As in 005: on a refusal nothing in the target changes, and the exit status is 1 (2 for usage).

## Output (stderr), additions

Before the scan, when `--replace` is given:

```text
import: replacing strings with N rule(s)
```

In the review summary, a file changed by replacement carries the marker `replaced` and its count:

```text
      1234  README.md  [replaced 2]
```

Then, if the unreplaced copy had scan findings that the rules removed:

```text
Scan findings in the unreplaced copy, removed by --replace:
  config/app.toml:12 generic-api-key
```

And one summary line before the confirmation prompt:

```text
Replaced: 3 file(s), 5 replacement(s); listed as "replaced:" in ORIGIN.
```

No output line contains a rule's string.

## Commit message, addition

When rules were applied, after the history sentence:

```text
Strings were replaced on import in <N> file(s), listed under "replaced:" in ORIGIN.
```
