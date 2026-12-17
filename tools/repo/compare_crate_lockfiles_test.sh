#!/usr/bin/env bash
# Tests compare_crate_lockfiles.sh on fixture lockfiles (specs/009-heptapedal-bazel-build/research.md, R1).
set -uo pipefail

compare=$1  # path to compare_crate_lockfiles.sh
failures=0
dir=$(mktemp -d "${TEST_TMPDIR:-/tmp}/locks.XXXXXX")

# cargo_lock "NAME VERSION"...: writes Cargo.lock
cargo_lock() {
  printf 'version = 4\n' > "$dir/Cargo.lock"
  local c
  for c in "$@"; do
    printf '\n[[package]]\nname = "%s"\nversion = "%s"\ndependencies = [\n "other 9.9.9",\n]\n' "${c% *}" "${c#* }"
  done >> "$dir/Cargo.lock"
}

# bazel_lock "NAME VERSION"...: writes cargo-bazel-lock.json, in the layout crate_universe writes
bazel_lock() {
  local c sep=""
  {
    printf '{\n  "checksum": "x",\n  "crates": {\n'
    for c in "$@"; do
      printf '%s    "%s": {\n      "name": "%s",\n      "common_attrs": {\n        "deps": {}\n      }\n    }' "$sep" "$c" "${c% *}"
      sep=$',\n'
    done
    printf '\n  },\n  "workspace_members": {\n    "app 0.1.0": {\n    }\n  }\n}\n'
  } > "$dir/cargo-bazel-lock.json"
}

# expect NAME WANT_EXIT WANT_OUTPUT
expect() {
  local out code
  out=$(bash "$compare" "$dir/Cargo.lock" "$dir/cargo-bazel-lock.json" 2>&1)
  code=$?
  if [[ $code -ne $2 || "$out" != *"$3"* ]]; then
    echo "FAIL [$1]: exit $code, want $2 with '$3'; output:"$'\n'"$out" >&2
    failures=$((failures + 1))
  else
    echo "ok   [$1]"
  fi
}

cargo_lock "app 0.1.0" "serde 1.0.1" "syn 1.0.0" "syn 2.0.0"
bazel_lock "syn 2.0.0" "app 0.1.0" "serde 1.0.1" "syn 1.0.0"
expect "the same crates, in any order" 0 "OK"

cargo_lock "app 0.1.0" "serde 1.0.2"; bazel_lock "app 0.1.0" "serde 1.0.1"
expect "a version updated only in Cargo.lock" 1 "serde 1.0.2: only in Cargo.lock"
expect "the version Bazel still uses is named" 1 "serde 1.0.1: only in cargo-bazel-lock.json"
expect "the fix is named" 1 "CARGO_BAZEL_REPIN=1 bazel build --nobuild //..."

cargo_lock "app 0.1.0" "serde 1.0.1" "new 0.1.0"; bazel_lock "app 0.1.0" "serde 1.0.1"
expect "a crate added only to Cargo.lock" 1 "new 0.1.0: only in Cargo.lock"

# A changed layout must not look like two equal, empty lists
cargo_lock; bazel_lock
expect "no crates found" 2 "no crates found"
cargo_lock "app 0.1.0"; echo '{"crates":{"app 0.1.0":{}}}' > "$dir/cargo-bazel-lock.json"
expect "a layout it cannot read" 2 "no crates found"

if ((failures > 0)); then
  echo "$failures failure(s)" >&2
  exit 1
fi
echo "OK"
