#!/usr/bin/env bash
# The tool: checks that the browser half uses the versions of the rest of the repository.
#
#   check_wasm_lockfile.sh CARGO_LOCK CARGO_WASM_LOCK
#
# Cargo.wasm.lock is the lockfile of the browser-only crate universe (MODULE.bazel, crates_wasm). It is
# copied from Cargo.lock by tools/repo/repin.sh, so every package in it must be in Cargo.lock at the
# same version; and the wasm-bindgen library must be at the version of the wasm-bindgen command that
# processes its output (specs/012-heptapedal-site-bazel/research.md, R1 and R2). The sqlx command must
# be at the sqlx library's version too.
set -euo pipefail

# One "<name> <version>" per line
packages() {
  awk -F'"' '
    /^\[\[package\]\]/ { name = "" }
    /^name = "/ { name = $2 }
    /^version = "/ && name != "" { print name " " $2 }' "$1" | LC_ALL=C sort -u
}
in_root=$(packages "$1")
# The universe's own placeholder package is not a crate of the repository
in_wasm=$(packages "$2" | grep -v '^direct-cargo-bazel-deps ' || true)
if [[ -z "$in_root" || -z "$in_wasm" ]]; then
  echo "no packages found in $1 or $2: has the layout changed?" >&2
  exit 2
fi

problems=$(LC_ALL=C comm -23 <(echo "$in_wasm") <(echo "$in_root") | sed 's/$/: in Cargo.wasm.lock, not in Cargo.lock/')
library=$(awk '$1 == "wasm-bindgen" { print $2 }' <<< "$in_wasm")
command=$(awk '$1 == "wasm-bindgen-cli" { print $2 }' <<< "$in_root")
if [[ -z "$command" ]]; then
  problems+=$'\n'"wasm-bindgen-cli: not in Cargo.lock"
elif [[ -n "$library" && "$library" != "$command" ]]; then
  problems+=$'\n'"wasm-bindgen $library and wasm-bindgen-cli $command: the command must be at the library's version"
fi
# The sqlx command of heptapedal's image runs the migrations the sqlx library embeds
# (specs/015-heptapedal-image-bazel/research.md, R3).
sqlx_library=$(awk '$1 == "sqlx" { print $2 }' <<< "$in_root")
sqlx_command=$(awk '$1 == "sqlx-cli" { print $2 }' <<< "$in_root")
if [[ -n "$sqlx_library" && -n "$sqlx_command" && "$sqlx_library" != "$sqlx_command" ]]; then
  problems+=$'\n'"sqlx $sqlx_library and sqlx-cli $sqlx_command: the command must be at the library's version"
fi
problems=$(sed '/^$/d' <<< "$problems")

if [[ -n "$problems" ]]; then
  echo "$problems"
  echo "FAIL: run \`tools/repo/repin.sh\` and commit the lockfiles; set wasm-bindgen-cli and sqlx-cli in the root Cargo.toml to their libraries' versions." >&2
  exit 1
fi
echo "OK: $(wc -l <<< "$in_wasm" | tr -d ' ') packages"
