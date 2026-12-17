#!/usr/bin/env bash
# The tool: checks that Cargo.lock and cargo-bazel-lock.json hold the same crates.
#
#   compare_crate_lockfiles.sh CARGO_LOCK CARGO_BAZEL_LOCK
#
# Bazel itself does not notice when only Cargo.lock changed, which is what Renovate does: it would
# go on building the old versions, and CI would pass without trying the new ones
# (specs/009-heptapedal-bazel-build/research.md, R1).
set -euo pipefail

# One "<name> <version>" per line
in_cargo=$(awk -F'"' '
  /^\[\[package\]\]/ { name = "" }
  /^name = "/ { name = $2 }
  /^version = "/ && name != "" { print name " " $2 }' "$1" | LC_ALL=C sort -u)
in_bazel=$(awk -F'"' '
  /^  "crates": \{$/ { inside = 1; next }
  /^  \}/ { inside = 0 }
  inside && /^    "[^"]+": \{$/ { print $2 }' "$2" | LC_ALL=C sort -u)
if [[ -z "$in_cargo" || -z "$in_bazel" ]]; then
  echo "no crates found in $1 or $2: has the layout changed?" >&2
  exit 2
fi

different=$(
  LC_ALL=C comm -23 <(echo "$in_cargo") <(echo "$in_bazel") | sed 's/$/: only in Cargo.lock/'
  LC_ALL=C comm -13 <(echo "$in_cargo") <(echo "$in_bazel") | sed 's/$/: only in cargo-bazel-lock.json/'
)
if [[ -n "$different" ]]; then
  echo "$different"
  echo "FAIL: the lockfiles differ. Run \`CARGO_BAZEL_REPIN=1 bazel build --nobuild //...\` and commit both." >&2
  exit 1
fi
echo "OK: $(wc -l <<< "$in_cargo" | tr -d ' ') crates"
