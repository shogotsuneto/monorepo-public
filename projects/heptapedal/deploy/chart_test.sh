#!/usr/bin/env bash
# Checks what the heptapedal-app chart renders against
# specs/021-heptapedal-web-deploy/contracts/chart.md:
#
#   chart_test.sh HELM CHART_YAML
#
# HELM is the pinned Helm (//projects/heptapedal/build:helm); CHART_YAML the chart's Chart.yaml, whose
# directory is the chart. Each case renders the chart with `helm template` and a set of values, then
# checks the objects in the output. Prints one line per problem and exits 1 if there is any.
set -euo pipefail
helm=$1
chart=$(dirname "$2")
tmp=$(mktemp -d "${TEST_TMPDIR:-${TMPDIR:-/tmp}}/chart.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
problems=()
fail() { problems+=("$1"); }

# --- Rendering and reading the output ---------------------------------------------------------------

# render NAME [--set k=v ...]: the chart as release `app` in namespace `hepta`, into $tmp/NAME.yaml.
# A render that fails is a problem of its own; its output is then empty.
render() {
  local name=$1
  shift
  if ! "$helm" template app "$chart" --namespace hepta "$@" >"$tmp/$name.yaml" 2>"$tmp/$name.err"; then
    # Helm notes each followed link (Bazel's runfiles are links) at level INFO: leave those out.
    fail "$name: the chart does not render: $(grep -v 'level=INFO' "$tmp/$name.err" | head -n 3 | tr '\n' ' ')"
    : >"$tmp/$name.yaml"
  fi
}

# objects NAME: one "Kind/name" line per object in the render, in order.
objects() {
  awk '
    /^---/ { kind = ""; inmeta = 0; next }
    /^kind: / { kind = $2 }
    /^metadata:/ { inmeta = 1; next }
    inmeta && /^  name: / { print kind "/" $2; inmeta = 0 }
    /^[^ ]/ && !/^metadata:/ { inmeta = 0 }
  ' "$tmp/$1.yaml"
}

# object NAME KIND OBJECT: that object's YAML from the render (empty when it is not there).
object() {
  awk -v want="$2/$3" '
    function flush() { if (doc != "" && kind "/" name == want) printf "%s", doc; doc = ""; kind = ""; name = "" }
    /^---/ { flush(); inmeta = 0; next }
    { doc = doc $0 "\n" }
    /^kind: / { kind = $2 }
    /^metadata:/ { inmeta = 1; next }
    inmeta && /^  name: / { name = $2; inmeta = 0 }
    END { flush() }
  ' "$tmp/$1.yaml"
}

# has NAME KIND/OBJECT, lacks NAME KIND/OBJECT: whether the render holds that object.
has() { objects "$1" | grep -qx "$2"; }
lacks() { ! has "$1" "$2"; }

# --- Case: the chart renders, with either routing, and passes helm lint -----------------------------

render ingress
render gateway --set ingress.enabled=false --set httpRoute.enabled=true \
  --set 'httpRoute.parentRefs[0].name=heptapedal' --set 'httpRoute.parentRefs[0].namespace=gateway'
for object in Service/app Deployment/app Job/app-migrate; do
  has ingress "$object" || fail "ingress: no $object"
  has gateway "$object" || fail "gateway: no $object"
done
has ingress Ingress/app || fail "ingress: no Ingress/app"
has gateway HTTPRoute/app || fail "gateway: no HTTPRoute/app"
lacks gateway Ingress/app || fail "gateway: an Ingress/app with ingress.enabled=false"
if ! out=$("$helm" lint "$chart" 2>&1); then
  fail "helm lint: $(echo "$out" | grep -i error | head -n 3 | tr '\n' ' ')"
fi

# path_backend NAME PATH: on the app's Ingress, the Service the path goes to ("" when no such path).
path_backend() {
  object "$1" Ingress app | awk -v want="$2" '
    $1 == "-" && $2 == "path:" { path = $3 }
    path == want && $1 == "name:" { print $2; exit }
  '
}

# route_rule NAME VALUE: the rule of the app's HTTPRoute whose path match is VALUE.
route_rule() {
  object "$1" HTTPRoute app | awk -v want="$2" '
    /^    - matches:/ { if (found) { printf "%s", rule; exit } rule = ""; found = 0 }
    { if (started) rule = rule $0 "\n" }
    /^  rules:/ { started = 1 }
    $1 == "value:" && $2 == want { found = 1 }
    END { if (found) printf "%s", rule }
  '
}

# --- Case: /v1 is left out of the public routes, frontend off (contracts/chart.md, "Always") -------

[[ "$(path_backend ingress /v1)" == app-no-route ]] \
  || fail "ingress: path /v1 does not go to app-no-route (got '$(path_backend ingress /v1)')"
object ingress Ingress app | grep -A1 -- '- path: /v1$' | grep -q 'pathType: Prefix' \
  || fail "ingress: path /v1 is not a Prefix"
[[ "$(path_backend ingress /)" == app ]] || fail "ingress: path / no longer goes to app"
no_route=$(object ingress Service app-no-route)
if [[ -z "$no_route" ]]; then
  fail "ingress: no Service/app-no-route"
else
  # It must select no pod of the chart: at least one label of its selector is on no pod template.
  selector=$(awk '/^  selector:/ { s = 1; next } s && /^    / { print $1 $2; next } s { exit }' <<<"$no_route")
  pods=$(awk '/^      labels:/ { l = 1; next } l && /^        / { print $1 $2; next } { l = 0 }' "$tmp/ingress.yaml")
  unmatched=$(grep -vxF -f <(printf '%s\n' "$pods") <<<"$selector" || true)
  [[ -n "$selector" && -n "$unmatched" ]] \
    || fail "ingress: Service/app-no-route's selector ($(tr '\n' ' ' <<<"$selector")) could select a pod of the chart"
fi
rule=$(route_rule gateway /v1)
if [[ -z "$rule" ]]; then
  fail "gateway: no HTTPRoute rule for /v1"
else
  grep -q 'type: PathPrefix' <<<"$rule" || fail "gateway: the /v1 rule is not a PathPrefix"
  grep -q 'backendRefs' <<<"$rule" && fail "gateway: the /v1 rule forwards to a backend"
fi
route_rule gateway / | grep -q 'name: app$' || fail "gateway: the / rule no longer goes to app"
# With the frontend off, the only object the change adds is app-no-route (spec FR-006).
want_ingress=$'Service/app\nService/app-no-route\nDeployment/app\nIngress/app\nJob/app-migrate'
want_gateway=$'Service/app\nDeployment/app\nHTTPRoute/app\nJob/app-migrate'
# same_objects NAME WANT: the render holds exactly these objects, in any order.
same_objects() {
  [[ "$(objects "$1" | sort)" == "$(sort <<<"$2")" ]] \
    || fail "$1: objects are $(objects "$1" | sort | tr '\n' ' '), want $(sort <<<"$2" | tr '\n' ' ')"
}
same_objects ingress "$want_ingress"
same_objects gateway "$want_gateway"

# --- Case: the frontend's part (contracts/chart.md, "With web.enabled: true") ----------------------

# Off by default: nothing of it in either render (already covered by same_objects above, named here).
for name in ingress gateway; do
  objects "$name" | grep -q '/app-web$' && fail "$name: an object of the frontend with web.enabled=false"
done

web=(--set web.enabled=true --set web.host=web.example.test)
render web-ingress "${web[@]}"
render web-gateway "${web[@]}" --set ingress.enabled=false --set httpRoute.enabled=true \
  --set 'httpRoute.parentRefs[0].name=heptapedal' --set 'httpRoute.parentRefs[0].namespace=gateway'
render web-own-parent "${web[@]}" --set ingress.enabled=false --set httpRoute.enabled=true \
  --set 'httpRoute.parentRefs[0].name=heptapedal' \
  --set 'web.httpRoute.parentRefs[0].name=other' --set 'web.httpRoute.parentRefs[0].sectionName=https-wildcard'
render web-secure "${web[@]}" --set cookieSecure=true

# env NAME VAR: the value the frontend's container gets for VAR, as rendered ("" when not set by value).
env_value() {
  object "$1" Deployment app-web | awk -v want="$2" '
    $1 == "-" && $2 == "name:" { name = $3; next }
    name == want && $1 == "value:" { v = $2; for (i = 3; i <= NF; i++) v = v " " $i; gsub(/"/, "", v); print v; exit }
  '
}

for name in web-ingress web-gateway; do
  deployment=$(object "$name" Deployment app-web)
  [[ -n "$deployment" ]] || { fail "$name: no Deployment/app-web"; continue; }
  grep -q 'image: "heptapedal/web:local"' <<<"$deployment" || fail "$name: the frontend's image is not heptapedal/web:local"
  grep -q 'containerPort: 3000' <<<"$deployment" || fail "$name: the frontend's port is not 3000"
  [[ "$(env_value "$name" HOSTNAME)" == 0.0.0.0 ]] || fail "$name: HOSTNAME is not 0.0.0.0 (research R2)"
  core=$(env_value "$name" HEPTA_CORE_URL)
  [[ "$core" == http://app:80 ]] || fail "$name: HEPTA_CORE_URL is '$core', want the core's Service, http://app:80"
  [[ "$core" != *web.example.test* && "$core" != *localhost* ]] || fail "$name: HEPTA_CORE_URL goes through a public address"
  [[ "$(env_value "$name" HEPTA_COOKIE_SECURE)" == false ]] || fail "$name: HEPTA_COOKIE_SECURE does not follow cookieSecure (false)"
  for key in SUPABASE_URL SUPABASE_PUBLISHABLE_KEY; do
    grep -A4 -- "- name: $key\$" <<<"$deployment" | grep -q "key: $key" \
      || fail "$name: $key does not come from the Secret by secretKeyRef"
  done
  grep -q 'envFrom' <<<"$deployment" && fail "$name: the frontend's pod gets the whole Secret (envFrom)"
  grep -q 'DATABASE_URL' <<<"$deployment" && fail "$name: the frontend's pod gets DATABASE_URL"
  [[ $(grep -c 'path: /login' <<<"$deployment") -ge 2 ]] || fail "$name: the probes do not ask for /login"
  service=$(object "$name" Service app-web)
  grep -q 'port: 80' <<<"$service" && grep -q 'targetPort: http' <<<"$service" \
    || fail "$name: Service/app-web does not forward port 80 to the pod's http port"
  # The Service selects the frontend's pods and not the core's: their names differ.
  grep -q 'app.kubernetes.io/name: heptapedal-web' <<<"$service" || fail "$name: Service/app-web does not select the frontend by name"
done
[[ "$(env_value web-secure HEPTA_COOKIE_SECURE)" == true ]] || fail "web-secure: HEPTA_COOKIE_SECURE does not follow cookieSecure (true)"

route=$(object web-ingress Ingress app-web)
grep -q 'host: "web.example.test"' <<<"$route" && grep -q 'name: app-web' <<<"$route" \
  || fail "web-ingress: no Ingress rule for web.example.test to app-web"
lacks web-ingress HTTPRoute/app-web || fail "web-ingress: an HTTPRoute/app-web with httpRoute.enabled=false"
route=$(object web-gateway HTTPRoute app-web)
grep -A1 'hostnames:' <<<"$route" | grep -q '"web.example.test"' || fail "web-gateway: HTTPRoute/app-web is not for web.example.test"
grep -q 'name: app-web' <<<"$route" || fail "web-gateway: HTTPRoute/app-web does not go to app-web"
grep -A3 'parentRefs:' <<<"$route" | grep -q 'name: heptapedal' || fail "web-gateway: HTTPRoute/app-web does not use the app's parents"
lacks web-gateway Ingress/app-web || fail "web-gateway: an Ingress/app-web with ingress.enabled=false"
route=$(object web-own-parent HTTPRoute app-web)
grep -A3 'parentRefs:' <<<"$route" | grep -q 'name: other' || fail "web-own-parent: web.httpRoute.parentRefs is not used"
# The /v1 rules stay with the frontend on.
[[ "$(path_backend web-ingress /v1)" == app-no-route ]] || fail "web-ingress: /v1 is routed again"
[[ -n "$(route_rule web-gateway /v1)" ]] || fail "web-gateway: the /v1 rule is gone"

if ! out=$("$helm" lint "$chart" "${web[@]}" 2>&1); then
  fail "helm lint with the frontend on: $(echo "$out" | grep -i error | head -n 3 | tr '\n' ' ')"
fi

# web.enabled without web.host does not render, and says why.
if "$helm" template app "$chart" --set web.enabled=true >/dev/null 2>"$tmp/nohost.err"; then
  fail "web.enabled without web.host renders"
elif ! grep -q 'web.host' "$tmp/nohost.err"; then
  fail "web.enabled without web.host fails without naming web.host: $(head -n 1 "$tmp/nohost.err")"
fi

# --- Result -----------------------------------------------------------------------------------------

if [[ ${#problems[@]} -gt 0 ]]; then
  printf '%s\n' "${problems[@]}"
  exit 1
fi
echo "OK: the chart renders what contracts/chart.md says"
