# Contract: `tools/repo/find_broken_spec_refs.sh`

```
find_broken_spec_refs.sh ROOT < file-list
```

- **ROOT**: directory the paths are relative to.
- **stdin**: one path per line, relative to ROOT (for the real tree: `git ls-files`).
  Paths that are not regular files (for example submodules) are skipped.
- **Reference**: any match of `specs/[0-9]{3}-[a-z0-9-]+` optionally followed by `/` and a path of
  `[A-Za-z0-9._/-]`. Trailing `.` and `/` are dropped from the matched path before checking (so a
  reference at the end of a sentence, or written as a directory, resolves). Other surrounding
  punctuation such as `)`, `` ` ``, `"` or `,` is outside the matched characters and ends the match.
- **Exists**: `ROOT/<reference>` is an existing file or directory.

| Outcome | Exit | stdout |
|---|---|---|
| every reference exists (or there are none) | 0 | `OK: <n> spec references checked` |
| one or more missing | 1 | one line per missing reference: `<file>: <reference>`, then `FAIL: <m> missing spec references` |
| usage error (ROOT missing / not a directory) | 2 | usage message on stderr |

The checker checks every file it is given. Which files to give is up to the caller:
`tools/repo/repo_spec_refs_test.sh` passes the tracked files minus the Spec Kit-managed ones (research.md R4).
