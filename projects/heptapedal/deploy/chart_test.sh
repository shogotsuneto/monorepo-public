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
    fail "$name: the chart does not render: $(head -n 3 "$tmp/$name.err" | tr '\n' ' ')"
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

# --- Result -----------------------------------------------------------------------------------------

if [[ ${#problems[@]} -gt 0 ]]; then
  printf '%s\n' "${problems[@]}"
  exit 1
fi
echo "OK: the chart renders what contracts/chart.md says"
