# Quickstart: Checking Import-Side Replacement and Exclusion

## Automated (agent container or CI)

```sh
bazel test //tools/import/... //tools/repo/...
bazel test //... && bazel build --config=lint //...
```

Expected: the cases of [research.md R9](research.md) pass; every 005 case passes, except the four
refusal cases that now assert exclusion.

## Manual, with the real gitleaks (host)

One command, pasted into a terminal on the host at the root of a checkout of the branch under
review, after `mise install` (gitleaks at the pinned version; git 2.32 or later):

```sh
tools/import/host_check.sh
```

It builds a throwaway source and a throwaway target (a clone of the checkout) in a temporary
directory, runs `tools/import/import.sh` twice with the real gitleaks, prints one `ok` or `FAIL`
line per check, and deletes the directory (`KEEP=1 tools/import/host_check.sh` keeps it). Nothing
in the checkout changes and nothing is pushed. Expected last line: `All checks passed.`

What it checks (see the script for the exact assertions):

1. The source holds `README.md` with a made-up location and a reference to
   `deploy/someone-demo.yaml`, that file, `config.toml` with a random token that gitleaks' default
   rules report, a binary `assets/photo.jpg` and a submodule `vendor/lib`.
2. Without rules, the import stops on the finding, does not print the token, and leaves the target
   unchanged.
3. With a rule file outside the target (three replace rules and `exclude assets/photo.jpg`):
   - the file list shows `README.md [replaced 2]`, `deploy/demo.yaml [renamed]`,
     `config.toml [replaced 1]`, and no `names-source` marker;
   - "Left out" lists `assets/photo.jpg (exclude rule 4)` and `vendor/lib (submodule)`;
   - the finding in `config.toml` is listed as removed by the rules;
   - `ORIGIN` lists `replaced: README.md`, `replaced: config.toml`, `renamed: deploy/demo.yaml`,
     `excluded: assets/photo.jpg`, `excluded: vendor/lib`, and the message says the copy differs;
   - neither the import commit's changes, its message and paths, nor the output contain the
     location, the token or the source's directory name;
   - `tools/repo/check_projects.sh` passes on the target.

Report the output in the pull request.
