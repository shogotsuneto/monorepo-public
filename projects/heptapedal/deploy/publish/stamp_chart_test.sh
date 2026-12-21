#!/usr/bin/env bash
# Tests stamp_chart.sh against specs/016-heptapedal-publish/contracts/publishing.md, on the real
# chart: a change to the chart that the script cannot follow fails here, in a pull request.
set -uo pipefail

# --- Arguments and helpers ------------------------------------------------------------------------
stamp=$1      # path to stamp_chart.sh
chart_yaml=$2 # path to the real chart's Chart.yaml
chart=$(dirname "$chart_yaml")
failures=0
dir=$(mktemp -d "${TEST_TMPDIR:-/tmp}/stamp.XXXXXX")
fail() { echo "FAIL [$1]: $2" >&2; failures=$((failures + 1)); }
ok() { echo "ok   [$1]"; }

# --- Stamping the real chart: what changes, and only that -----------------------------------------
repo=ghcr.io/example/monorepo/heptapedal-app
before=$(cd "$chart" && find . -type f | LC_ALL=C sort | xargs cksum)

name="the five values are written"
if ! out=$(bash "$stamp" "$chart" "$dir/out" 1.2.3-dev.gabc1234 "$repo" sha-abc1234 2>&1); then
  fail "$name" "exit $?: $out"
else
  want_chart=$'version: 1.2.3-dev.gabc1234\nappVersion: "sha-abc1234"'
  got_chart=$(grep -E '^(version|appVersion):' "$dir/out/Chart.yaml")
  got_values=$(awk '/^image:/{b=1;next} b&&/^[^ #]/{b=0} b&&/^  (repository|tag|pullPolicy):/' "$dir/out/values.yaml")
  want_values="  repository: $repo"$'\n  tag: "sha-abc1234"\n  pullPolicy: IfNotPresent'
  if [[ "$got_chart" != "$want_chart" ]]; then fail "$name" "Chart.yaml has: $got_chart"
  elif [[ "$got_values" != "$want_values" ]]; then fail "$name" "values.yaml has: $got_values"
  else ok "$name"; fi
fi

name="nothing else differs"
changed=$(diff -r "$chart" "$dir/out" | grep -c '^[<>]')
# two lines of Chart.yaml and two of values.yaml (pullPolicy is already IfNotPresent), each as < and >
if [[ "$changed" -ne 8 ]]; then fail "$name" "$changed changed lines, want 8: $(diff -r "$chart" "$dir/out")"; else ok "$name"; fi

name="the source directory is untouched"
after=$(cd "$chart" && find . -type f | LC_ALL=C sort | xargs cksum)
if [[ "$before" != "$after" ]]; then fail "$name" "files in the chart changed"; else ok "$name"; fi

# --- What is refused ------------------------------------------------------------------------------
name="an existing output directory is refused"
if bash "$stamp" "$chart" "$dir/out" 1.2.3 "$repo" 1.2.3 >/dev/null 2>&1; then fail "$name" "exit 0"; else ok "$name"; fi

# broken NAME FILE SED_EXPRESSION WANT_MESSAGE: a copy of the chart with one line changed is refused
broken() {
  local name=$1 file=$2 expr=$3 want=$4 out
  rm -rf "$dir/src" "$dir/out2"
  cp -R "$chart" "$dir/src"
  chmod -R u+w "$dir/src"
  sed "$expr" "$dir/src/$file" > "$dir/tmp" && mv "$dir/tmp" "$dir/src/$file"
  if out=$(bash "$stamp" "$dir/src" "$dir/out2" 1.2.3 "$repo" 1.2.3 2>&1); then
    fail "$name" "exit 0"
  elif [[ "$out" != *"$want"* ]]; then
    fail "$name" "message: $out"
  else
    ok "$name"
  fi
}
broken "no version line" Chart.yaml '/^version:/d' "version"
broken "no appVersion line" Chart.yaml '/^appVersion:/d' "appVersion"
broken "no image tag" values.yaml 's/^  tag: local$/  label: local/' "image.tag"
broken "no image block" values.yaml 's/^image:$/picture:/' "image.repository"
broken "two image tags" values.yaml '/^  tag: local$/p' "image.tag"

name="a pre-release number with a leading zero"
if bash "$stamp" "$chart" "$dir/out4" 1.2.3-dev.0123456 "$repo" x >/dev/null 2>&1; then fail "$name" "exit 0"; else ok "$name"; fi

name="a version that is not one"
if bash "$stamp" "$chart" "$dir/out3" 'latest' "$repo" x >/dev/null 2>&1; then fail "$name" "exit 0"; else ok "$name"; fi

# --- Result ---------------------------------------------------------------------------------------
if [[ $failures -gt 0 ]]; then
  echo "$failures case(s) failed" >&2
  exit 1
fi
