# Quickstart: verifying Spec Links That Survive the Merge

1. Read `.github/pull_request_template.md` and the "Git and pull requests" section of `AGENTS.md`;
   write the link for spec `002-pr-spec-link` from them alone (SC-002). Expected:
   `https://github.com/shogotsuneto/monorepo-public/tree/main/specs/002-pr-spec-link`.
2. `bazel test //...` passes.
3. After this pull request is merged and its branch deleted:

   ```sh
   curl -s -o /dev/null -w '%{http_code}\n' "$(gh pr view <N> --json body --jq .body | grep -oE 'https://[^)]+specs/[^) ]+' | head -1)"
   ```

   Expected: `200` (SC-001).
