# Quickstart: validating the scaffold

Commands are in [contracts/targets.md](contracts/targets.md).

## Prerequisites

- In the agent container: the firewall allows `storage.googleapis.com`, and the container was recreated after the Chromium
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

## Host check (macOS)

Paste this block into a terminal at the root of the checkout, on this branch. It changes nothing
for good: the one edit it makes to the page is reverted when it ends. The first run downloads Node,
the npm packages and the browser for macOS, so it takes a few minutes. Reply with the lines from
`== results` on.

```bash
bash <<'EOF'
set -u
cd "$(git rev-parse --show-toplevel)" || exit 1
results=""
check() { if [ "$2" -eq 0 ]; then results="$results
ok    $1"; else results="$results
FAIL  $1"; fi; }
page=projects/heptapedal/web/app/page.tsx
log=$(mktemp "${TMPDIR:-/tmp}/hepta-dev.XXXXXX")
cp "$page" "$log.page"
# Put the page back and stop the development server, however the block ends.
cleanup() { cp "$log.page" "$page"; [ -n "${dev:-}" ] && kill "$dev" 2>/dev/null; }
trap cleanup EXIT

# 1. Tools: ibazel is new in .mise.toml.
mise install >/dev/null && command -v ibazel >/dev/null
check "mise install, ibazel present" $?

# 2. Build, type check, browser test, and the Tailwind check (scenario 1, the frontend's part).
bazel test //projects/heptapedal/web/... //tools/repo:tailwind_version_test
check "bazel test: build, typecheck, e2e" $?

# 3. ESLint on the frontend.
bazel build --config=lint //projects/heptapedal/web/...
check "lint build" $?

# 4. Three browser test runs at once (scenario 3).
bazel test //projects/heptapedal/web:e2e --runs_per_test=3 --nocache_test_results
check "three parallel e2e runs" $?

# 5. Development server under ibazel (scenario 6): wait for its address, load the page,
#    edit the heading, and see the new text without restarting.
ibazel run //projects/heptapedal/web:dev >"$log" 2>&1 &
dev=$!
url=""
for i in $(seq 1 120); do
  url=$(grep -o 'http://localhost:[0-9]*' "$log" | head -1)
  [ -n "$url" ] && curl -fs "$url/" >/dev/null 2>&1 && break
  url=""; sleep 2
done
[ -n "$url" ] && curl -fs "$url/" | grep -q 'Heptapedal'
check "dev server serves the page (${url:-no address})" $?
# Replace the heading text with perl (BSD sed's -i differs from GNU's).
perl -pi -e 's|>Heptapedal</h1>|>Heptapedal host-check</h1>|' "$page"
seen=1
for i in $(seq 1 30); do
  if curl -fs "$url/" 2>/dev/null | grep -q 'host-check'; then seen=0; break; fi
  sleep 2
done
check "an edit reaches the running server" $seen

echo "== results$results"
EOF
```
