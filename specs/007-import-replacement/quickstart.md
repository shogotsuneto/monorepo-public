# Quickstart: Checking Import-Side Replacement and Exclusion

## Automated (agent container or CI)

```sh
bazel test //tools/import/... //tools/repo/...
bazel test //... && bazel build --config=lint //...
```

Expected: the cases of [research.md R9](research.md) pass; every 005 case passes, except the four
refusal cases that now assert exclusion.

## Manual, with the real gitleaks (host)

In a scratch directory, never inside the repository:

1. Make a throwaway source with:
   - `README.md` containing the made-up location `https://git.example.invalid/someone/demo`;
   - `deploy/someone-demo.yaml`, and a line in `README.md` that refers to it by that path;
   - `config.toml` holding a token gitleaks' default rules report (for example a generic API key);
   - `assets/photo.jpg` (any binary) and a submodule `vendor/lib`.
2. Make a throwaway target: a clone of this repository on a branch `feature/900-demo-import`, with a
   spec directory for it (number 900, slug `demo-import`) holding one placeholder file, committed.
3. Run without rules: the import stops on the finding; the submodule is listed as left out.
4. Write `rules.tsv` next to the source (outside the target), with TABs between fields:

   ```text
   replace	https://git.example.invalid/someone/demo	https://example.invalid/demo
   replace	someone-demo	demo
   replace	<the token>	REDACTED
   exclude	assets/photo.jpg
   ```

5. Run with `--rules /path/to/rules.tsv --visibility private`:
   - the file list shows `README.md [replaced 2]`, `deploy/demo.yaml [renamed]`,
     `config.toml [replaced 1]`, no `names-source` marker;
   - "Left out" lists `assets/photo.jpg (exclude rule 4)` and `vendor/lib (submodule)`;
   - the finding in `config.toml` is listed as removed by the rules;
   - after `yes`: `ORIGIN` has `replaced: README.md`, `replaced: config.toml`,
     `renamed: deploy/demo.yaml`, `excluded: assets/photo.jpg`, `excluded: vendor/lib`;
   - `git grep -n -e git.example.invalid -e someone -e '<the token>' HEAD` finds nothing, and
     neither does `git log -1 --name-only`;
   - `tools/repo/check_projects.sh .` reports OK.
6. Delete the scratch directories.
