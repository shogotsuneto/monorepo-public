# Quickstart: Validating the Import Procedure

## In the agent container (automated)

```sh
bazel test //tools/import/... //tools/repo/...   # procedure, origin records, list and spec refs
bazel test //...                                 # everything, as CI runs it
bazel build --config=lint //...
```

Expected: all pass. `projects/` holds only `.gitkeep`, the README list is empty, and `.bazelignore`
has no `projects/` line.

## On the host, with the real gitleaks (manual, once before the first real import)

The automated tests use a fake gitleaks, so this run checks the real scanner and the hardened flags
(research R2). It uses throwaway repositories only; nothing is pushed.

1. `mise install` in the checkout, so that `gitleaks version` prints the version pinned in
   `.mise.toml`.
2. Make a throwaway source and a throwaway target:

   ```sh
   tmp=$(mktemp -d)
   git init -q "$tmp/src"
   # A random string shaped like a GitHub token, which gitleaks' default rules recognise
   # (a low-entropy made-up key such as AKIA followed by repeated letters is not reported):
   printf 'token = ghp_%s\n' "$(head -c 64 /dev/urandom | base64 | tr -dc 'A-Za-z0-9' | head -c 36)" \
     > "$tmp/src/config.ini"
   printf '[allowlist]\npaths = [".*"]\n' > "$tmp/src/.gitleaks.toml"   # must NOT hide the finding
   git -C "$tmp/src" add -A && git -C "$tmp/src" commit -qm init
   git clone -q . "$tmp/target" && cd "$tmp/target"
   n=999 && git switch -c "feature/$n-demo-import" && mkdir -p "specs/$n-demo-import"
   touch "specs/$n-demo-import/spec.md" && git add -A && git commit -qm spec
   ```

3. Run the import: `tools/import/import.sh --source "$tmp/src" --commit HEAD --name demo
   --visibility private`.
   Expected: exit 1, a finding for `config.ini` with its rule and no secret value printed, and
   `git status` clean with no new commit.
4. Remove `config.ini` in the source, commit, and run again.
   Expected: the file list with `inert-here` on `.gitleaks.toml`, and a warning about the missing
   `README` and `LICENSE`. After `yes`: one new commit, `projects/demo/ORIGIN` with
   `source: not recorded: private source`, a `projects/demo` line in `.bazelignore`, and the README
   entry.
5. `bazel test //tools/repo/...` in the throwaway target passes. Delete `$tmp` afterwards.

## The first real import (Phase 3, for orientation)

1. In the container, `/speckit-specify` the import spec (`feature/NNN-<name>-import`), plan it, and
   push it in a draft pull request with no copied files.
2. After a person approves it, on the host: `git fetch && git switch feature/NNN-<name>-import`,
   then run `tools/import/import.sh` with the real source and review the list.
3. Push the branch from the host. CI runs the secret scan over the new commit, and
   `bazel test //...` passes because the project is ignored until its integration.
4. Continue in the container: take in the host's changes, mark the pull request ready, and a person
   merges. Integration follows as that project's next spec.
