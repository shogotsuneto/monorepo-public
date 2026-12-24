# Quickstart: validating the scaffold

Commands are in [contracts/targets.md](contracts/targets.md).

## Prerequisites

- In the agent container: the firewall allows `cdn.playwright.dev` and
  `playwright.download.prss.microsoft.com`, and the container was recreated after the Chromium
  libraries were added to `.devcontainer/Dockerfile` (research R7).
- On the host: the repository's usual tools (`mise install`), nothing else.

## Scenarios

1. **Everything passes** (SC-001): `bazel test //...` and `bazel build --config=lint //...` pass, and
   the output lists `//projects/heptapedal/web:typecheck`, `:e2e` and
   `//tools/repo:tailwind_version_test`.
2. **Each check catches its failure** (SC-002), once each, reverted afterwards, results in the pull
   request:
   - change the heading in `app/page.tsx` → `:e2e` fails, showing the expected and actual text;
   - assign a number to a `string` variable in `app/page.tsx` → `:typecheck` (and `:build`) fail;
   - add an unused variable → the lint build fails;
   - change `tailwindcss` in the catalog to another version → `tailwind_version_test` fails.
3. **Parallel runs** (Story 2, scenario 3): `bazel test //projects/heptapedal/web:e2e
   --runs_per_test=3 --nocache_test_results` passes.
4. **Warm-cache time** (SC-003): after one run, `bazel test //projects/heptapedal/web:e2e
   --nocache_test_results` reports under 60 s.
5. **One version** (SC-005): no `package.json` names a version (only `catalog:`); after
   `tools/repo/repin.sh`, `pnpm-lock.yaml` has no change; the packages left at several versions are
   transitive and listed in the pull request.
6. **Local development** (Story 3): `ibazel run //projects/heptapedal/web:dev`, open the printed
   address, change the heading text, reload: the new text shows. Revert.
7. **Host check** (SC-004): the maintainer pastes the block the agent gives (scenarios 1, 3 and 6
   on macOS) and replies with its last lines.
