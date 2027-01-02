# Quickstart: Deployment Preparation for heptapedal's Next Frontend

How to check this change. The image: [contracts/web-image.md](contracts/web-image.md); what the
chart renders: [contracts/chart.md](contracts/chart.md); publishing:
[contracts/publishing.md](contracts/publishing.md).

## 1. Automated (container and CI)

```bash
bazel test //...                    # includes :image_test for the frontend and the chart's test
bazel build --config=lint //...
```

Expected:

- `//projects/heptapedal/web:image_test` passes (Linux): the files, settings, user and port of
  the contract, and the server starting with the image's own libraries and answering `/login`.
- `//projects/heptapedal:chart_test` passes: the `/v1` rules with either routing, nothing of
  the frontend when it is off, its objects, host rules and settings when it is on.
- `//projects/heptapedal/deploy/publish:stamp_chart_test` passes with the frontend's image values.
- The frontend's browser tests (spec 019) pass unchanged.

## 2. Tests that must fail (spec FR-012, SC-005)

- Remove the `/v1` rule from the app's HTTPRoute template: `chart_test` fails.
- Render the frontend's Deployment whatever `web.enabled` says: `chart_test` fails.
- Point `HEPTA_CORE_URL` at `web.host` or the app's public address: `chart_test` fails.

Put each back.

## 3. Local cluster

In `projects/heptapedal/deploy/`, with heptapedal's `.envrc` loaded (`SUPABASE_URL`,
`SUPABASE_PUBLISHABLE_KEY`):

```bash
make cluster-up WEB=on                   # Leptos on http://localhost:8088, the frontend on http://web.localhost:8088
make baseline WEB=on ROUTING=gateway     # the same cluster through the Gateway API
make cluster-down
```

`web.localhost` resolves to this machine in Chrome, Firefox and curl. Safari may not resolve it:
use another browser, or add `127.0.0.1 web.localhost` to `/etc/hosts`. The cluster's database is
its own and starts empty.

## 4. Host check (macOS, the maintainer)

Paste this block into a terminal at the root of the checkout, on this branch, with heptapedal's
`.envrc` filled in (read with `direnv exec`) and Docker, kind, kubectl, helm and helmfile installed
(deploy README, "Prerequisites"). It brings the local cluster up with the frontend and the Ingress,
checks, asks three questions in the browser, then creates the cluster again with the Gateway API
routing and checks again (the entries you added are gone with the first cluster). The cluster stays
up at the end (`make cluster-down` in `projects/heptapedal/deploy/` removes
it). The first run builds both images and takes a while. Reply with the lines from `== results` on.

For the browser questions, your account needs a few entries in the cluster's database (it starts
empty): sign in once on `http://localhost:8088` (Leptos) and add them there before answering.

```bash
bash <<'EOF'
set -u
cd "$(git rev-parse --show-toplevel)" || exit 1
results=""
check() { if [ "$2" -eq 0 ]; then results="$results
ok    $1"; else results="$results
FAIL  $1"; fi; }
ask() { answer=""; printf '%s [y/n] ' "$1"; read -r answer </dev/tty || true; [ "$answer" = y ]; }
hepta=projects/heptapedal
log=$(mktemp "${TMPDIR:-/tmp}/hepta-kind.XXXXXX")
echo "Log of the cluster commands: $log"
# Everything that reads .envrc goes through direnv: a pasted block does not load it.
in_hepta() { direnv exec "$hepta" "$@" </dev/null; }
kc() { kubectl --context kind-hepta-local -n hepta "$@" </dev/null; }
# curl with a 10-second limit; web.localhost resolved here, whatever the system's resolver does.
get() { curl -s --max-time 10 --resolve web.localhost:8088:127.0.0.1 "$@"; }
code() { get -o /dev/null -w '%{http_code}' "$1"; }
# The core answers /v1 without a token with 401 and WWW-Authenticate: Bearer; a route that does not
# forward gives anything else. Its result is kept before check runs: the $(code ...) in check's
# arguments would otherwise replace $? first.
not_core() { headers=$(get -o /dev/null -D - "$1"); ! printf '%s' "$headers" | grep -qi '^www-authenticate: *bearer'; }
# Up to 5 minutes for an address to answer 200, with a dot every 5 seconds.
wait_200() {
  printf 'waiting for %s ' "$1"
  for i in $(seq 1 60); do
    if [ "$(code "$1")" = 200 ]; then echo " answered"; return 0; fi
    printf .; sleep 5
  done
  echo " no answer"; return 1
}
# The frontend's pod calls the core at HEPTA_CORE_URL, with the image's own Node.
from_pod() {
  kc exec deploy/app-web -- /usr/local/bin/node -e \
    'fetch(process.env.HEPTA_CORE_URL + "/v1/browse").then(r => console.log(r.status), () => console.log("none"))'
}
checks() {
  wait_200 http://localhost:8088/login
  check "$1: Leptos answers on localhost:8088" $?
  wait_200 http://web.localhost:8088/login
  check "$1: the frontend answers on web.localhost:8088" $?
  get http://web.localhost:8088/login | grep -q 'Sign in · Heptapedal'
  check "$1: web.localhost:8088 is the Next frontend" $?
  not_core http://localhost:8088/v1/browse; status=$?
  check "$1: /v1/browse on localhost:8088 does not reach the core ($(code http://localhost:8088/v1/browse))" $status
  not_core http://web.localhost:8088/v1/browse; status=$?
  check "$1: /v1/browse on web.localhost:8088 does not reach the core ($(code http://web.localhost:8088/v1/browse))" $status
  status=$(from_pod)
  [ "$status" = 401 ]
  check "$1: the frontend's pod reaches the core's /v1 inside the cluster ($status)" $?
}

# 1. The chart's and the publishing scripts' tests on macOS (the images are Linux-only and built below).
bazel test //projects/heptapedal:chart_test //projects/heptapedal/deploy/publish/... </dev/null
check "bazel test: the chart and publishing tests" $?

# 2. The cluster with the frontend, through the Ingress.
in_hepta make -C "$hepta/deploy" cluster-up WEB=on >"$log" 2>&1
check "make cluster-up WEB=on (log: $log)" $?
checks ingress

# 3. In the browser, once.
echo "Open http://web.localhost:8088 and sign in (Chrome or Firefox); open http://localhost:8088 (Leptos) beside it."
ask "Does the frontend show your stories and prompts on /browse after signing in?"
check "sign-in and /browse on the frontend" $?
ask "Are they the same entries and links as on the Leptos /browse?"
check "the frontend's /browse matches the Leptos one" $?
ask "After Sign out, does http://web.localhost:8088/browse ask you to sign in again?"
check "sign-out" $?

# 4. Through the Gateway API, on a cluster created with it: switching a running cluster fails before
#    anything is applied (helmfile's diff renders the HTTPRoute before Envoy Gateway has installed
#    its types). The images come from Bazel's cache; the browser questions are not asked again.
in_hepta make -C "$hepta/deploy" cluster-down >>"$log" 2>&1
in_hepta make -C "$hepta/deploy" cluster-up WEB=on ROUTING=gateway >>"$log" 2>&1
check "make cluster-up WEB=on ROUTING=gateway on a new cluster (log: $log)" $?
kc get httproute app-web >/dev/null 2>&1
check "gateway: the frontend's HTTPRoute exists (the Gateway API routing is the one running)" $?
checks gateway

echo "== results$results"
EOF
```
