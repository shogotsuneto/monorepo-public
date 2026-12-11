# Quickstart: verifying Decision Records Without ADRs

## 1. Tests

```sh
bazel test //tools/repo:all
```

Expected: `policy_test`, `find_broken_spec_refs_test` and `repo_spec_refs_test` pass.

Test that a broken reference is caught:

```sh
# built with printf so this file itself holds no broken reference
printf '# see specs/%s/research.md\n' 999-does-not-exist >> tools/repo/BUILD.bazel
bazel test //tools/repo:repo_spec_refs_test   # FAIL, names tools/repo/BUILD.bazel and the path
git checkout tools/repo/BUILD.bazel
```

## 2. Rules (SC-003)

From `AGENTS.md` alone, answer these:
1. Do we write ADRs?
2. Where is the rationale for a choice written?
3. What must a pull request description contain?
4. How is a pull request merged?
5. When is a comment pointing at a spec left in code?
6. What happens to an imported project's existing ADRs?

## 3. Repository settings (after approval; maintainer's `gh`)

```sh
gh api -X PATCH repos/shogotsuneto/monorepo-public \
  -F allow_merge_commit=true -F allow_squash_merge=false -F allow_rebase_merge=false
# ruleset: add allowed_merge_methods=["merge"] to the pull_request rule of ruleset "main"
gh api repos/shogotsuneto/monorepo-public --jq '{allow_merge_commit,allow_squash_merge,allow_rebase_merge}'
gh api repos/shogotsuneto/monorepo-public/rulesets/<id> --jq '.rules[]|select(.type=="pull_request").parameters.allowed_merge_methods'
```

Expected: `{true,false,false}` and `["merge"]`.

## 4. Trail (SC-001), after this pull request is merged

```sh
sha=$(git blame -l -L1,1 AGENTS.md | cut -d' ' -f1)       # a line changed by this PR
git log --merges --ancestry-path --reverse "$sha"..origin/main --format='%s' | head -1
# → Merge pull request #<N> from shogotsuneto/feature/001-decision-records
```

Then `specs/001-decision-records/` exists, and pull request #N's description links it.
