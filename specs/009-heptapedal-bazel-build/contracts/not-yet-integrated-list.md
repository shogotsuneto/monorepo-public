# Contract: the README's Not-Yet-Integrated List

Extends the list rules in `specs/005-import-procedure`. Checked by `//tools/repo:projects_test`.

Between the markers `<!-- not-yet-integrated:start -->` and `<!-- not-yet-integrated:end -->`, each
non-empty line has one of two forms:

```text
- `projects/<name>/`: imported YYYY-MM-DD
- `projects/<name>/`: imported YYYY-MM-DD; missing: <text>
```

| `.bazelignore` line | README entry | Result |
|---|---|---|
| yes | first form | pass |
| yes | second form | fail: Bazel does not load it, so nothing is integrated yet |
| yes | none | fail, as today |
| no | second form, with text | pass |
| no | first form | fail: must say what is missing |
| no | none | pass: integrated |

- An empty `<text>` is a malformed entry.
- The date must equal the one in `ORIGIN`, and the project directory must exist, in both forms.
- The import tool writes the first form.
