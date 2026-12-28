#!/usr/bin/env bash
# The tool: checks that the browser-only crate universe lists the browser half's dependencies.
#
#   check_wasm_specs.sh MODULE_BAZEL APP_CARGO_TOML FRONTEND_CARGO_TOML [WASM_CARGO_TOML...]
#                       [--both BOTH_CARGO_TOML...]
#
# The names in MODULE.bazel's crate_wasm.spec calls must be the dependencies of the browser half:
# the app crate's dependencies that are not optional (the optional ones are server-only), and the
# frontend crate's wasm dependencies; path dependencies are crates of the repository. Versions are not
# compared here: tools/repo/check_wasm_lockfile.sh does that
# (specs/012-heptapedal-site-bazel/research.md, R1). Further manifests are other browser-side crates,
# read like the frontend crate (talknavi's `ui`: specs/014-talknavi-transcript/research.md, R2).
# Manifests after `--both` are crates built natively and for the browser alike, with their
# dependencies under [dependencies] (talknavi's `view`); they are read like the app crate.
set -euo pipefail

specs=$(tr '\n' ' ' < "$1" | grep -o 'crate_wasm\.spec([^)]*)' \
  | sed -n 's/.*package *= *"\([^"]*\)".*/\1/p' | LC_ALL=C sort -u || true)
if [[ -z "$specs" ]]; then
  echo "no crate_wasm.spec found in $1: has the layout changed?" >&2
  exit 2
fi

# deps CARGO_TOML SECTION: the names of the non-optional, non-path dependencies in that section
deps() {
  awk -v want="$2" '
    /^\[/ { inside = ($0 == want); next }
    inside && /^[A-Za-z0-9_-]+ *=/ && !/optional *= *true/ && !/path *=/ { sub(/ *=.*/, ""); print }' "$1"
}
# The manifests, by how their dependencies are read: the app crate and those after `--both` from
# [dependencies], the rest from their wasm section.
app=$2
shift 2
wasm=()
both=()
for manifest in "$@"; do
  if [[ "$manifest" == --both ]]; then
    seen_both=1
  elif [[ -n "${seen_both:-}" ]]; then
    both+=("$manifest")
  else
    wasm+=("$manifest")
  fi
done
wanted=$( {
  for manifest in "$app" "${both[@]}"; do
    deps "$manifest" '[dependencies]'
  done
  for manifest in "${wasm[@]}"; do
    deps "$manifest" "[target.'cfg(target_arch = \"wasm32\")'.dependencies]"
  done
} | LC_ALL=C sort -u)

problems=$(
  LC_ALL=C comm -13 <(echo "$specs") <(echo "$wanted") | sed 's/$/: a dependency of the browser half, not in crate_wasm.spec/'
  LC_ALL=C comm -23 <(echo "$specs") <(echo "$wanted") | sed 's/$/: in crate_wasm.spec, not a dependency of the browser half/'
)
if [[ -n "$problems" ]]; then
  echo "$problems"
  echo "FAIL: add or remove the crate_wasm.spec lines in MODULE.bazel, then run \`tools/repo/repin.sh\`." >&2
  exit 1
fi
echo "OK: $(wc -l <<< "$specs" | tr -d ' ') dependencies"
