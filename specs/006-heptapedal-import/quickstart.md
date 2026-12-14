# Quickstart: Running and Checking the heptapedal Import

Steps 1–6 run on the host, by the maintainer, after the spec and plan are approved. Step 7 runs in
the agent container.

## Prerequisites

- `mise install` done on the host (pinned gitleaks on `PATH`).
- The maintainer's own git can clone the private source.
- Nothing in the source has to change first (FR-006). If the review in step 4 says otherwise, fix it
  in the source and update FR-002 before going on.

## 1. Check out the approved branch

```sh
git fetch origin
git switch feature/006-heptapedal-import && git pull --ff-only
git status --short          # must be empty
```

## 2. Confirm the spec is approved

The draft pull request has the maintainer's approval of `specs/006-heptapedal-import/`.

## 3. Run the import

As in [contracts/import-run.md](contracts/import-run.md).

## 4. Review before confirming

At the prompt, before answering yes:

- scan: no finding (a finding → cancel, FR-004);
- every file marked `names-source`: does not reveal the source's location (research R4);
- files marked `binary`, `large`, `credentials` or `personal-data`: may be published; no third-party material with terms that forbid it
  (research R3);
- files marked `agent-instructions` or `inert-here`: read, left as they are (research R7);
- warnings: only the missing `LICENSE` (and, per FR-005, `README`) is accepted.

## 5. Verify the commit (before pushing)

```sh
git show --stat HEAD | head -20                            # one commit; subject per data-model.md
grep -c . projects/heptapedal/ORIGIN                       # 4 keys + 1 comment line
grep '^commit: ' projects/heptapedal/ORIGIN                # 99bb63657300b453d1bb728e5af6f7d504b87bb8
git diff --name-only HEAD~1 HEAD | grep -v '^projects/heptapedal/' # only .bazelignore and README.md
bazel test //... && bazel build --config=lint //...
```

Byte-for-byte check against the source (SC-002), in a scratch directory outside the repository:

```sh
git clone --bare <private source> /tmp/hp.git
mkdir /tmp/hp && git -C /tmp/hp.git archive 99bb63657300b453d1bb728e5af6f7d504b87bb8 | tar -x -C /tmp/hp
diff -r --exclude=ORIGIN /tmp/hp projects/heptapedal && echo identical
rm -rf /tmp/hp /tmp/hp.git
```

`git archive` applies the source's `export-ignore` and `export-subst` attributes. If the source's
`.gitattributes` uses either, a difference in those files is expected and is checked by reading them,
not by `diff`. Blob IDs cannot be compared instead: the source uses SHA-1 and this repository SHA-256.

Also search the new commit for the source's location (SC-006), with the location's parts as given
to `--source`:

```sh
git grep -n -i -e '<host/owner/repo parts>' HEAD -- projects/heptapedal || echo "not found"
```

## 6. Push from the host

```sh
git push
```

## 7. Finish in the container

```sh
git pull --ff-only
bazel test //... && bazel build --config=lint //...
gh pr checks                 # CI, including the secret scan, passes
```

Then commit the README roadmap update (FR-010), mark the pull request ready for review, and note in
its description that archiving the source (FR-011) is pending.
