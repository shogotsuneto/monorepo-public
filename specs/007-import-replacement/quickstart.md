# Quickstart: Checking Import-Side Replacement

## Automated (agent container or CI)

```sh
bazel test //tools/import/... //tools/repo/...
bazel test //... && bazel build --config=lint //...
```

Expected: the new cases of [research.md R8](research.md) pass; every 005 case passes unchanged.

## Manual, with the real gitleaks (host)

In a scratch directory, never inside the repository:

1. Make a throwaway private-style source: a git repository whose `README.md` contains a badge with a
   made-up location `https://git.example.invalid/someone/demo`, and whose `config.toml` holds a
   token gitleaks reports, for example a generic API key of the form gitleaks' default rules match.
2. Make a throwaway target: a clone of this repository on a branch `feature/900-demo-import` with an
   spec directory for it (number 900, slug `demo-import`) holding one placeholder file, committed.
3. Run without rules: the import stops on the finding.
4. Write `rules.tsv` next to the source (outside the target):

   ```text
   https://git.example.invalid/someone/demo<TAB>https://example.invalid/demo
   <the token><TAB>REDACTED
   ```

5. Run with `--replace /path/to/rules.tsv --visibility private`:
   - the summary lists `README.md [replaced 1]` and `config.toml [replaced 1]`, the finding
     "removed by --replace", and no `names-source` marker on `README.md`;
   - after `yes`, `projects/demo/ORIGIN` has `replaced: README.md` and `replaced: config.toml`;
   - `git grep -n -e 'git.example.invalid' -e '<the token>' HEAD` finds nothing, and neither string
     appears in `git log -1`;
   - `tools/repo/check_projects.sh .` reports OK.
6. Delete the scratch directories.
