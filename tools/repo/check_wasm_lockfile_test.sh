#!/usr/bin/env bash
# Tests check_wasm_lockfile.sh on fixture lockfiles (specs/012-heptapedal-site-bazel/research.md, R1).
set -uo pipefail

check=$1  # path to check_wasm_lockfile.sh
failures=0
dir=$(mktemp -d "${TEST_TMPDIR:-/tmp}/wasmlock.XXXXXX")

# lock FILE "NAME VERSION"...: writes a Cargo lockfile
lock() {
  local file=$1 c
  shift
  printf 'version = 4\n' > "$dir/$file"
  for c in "$@"; do
    printf '\n[[package]]\nname = "%s"\nversion = "%s"\ndependencies = [\n "other 9.9.9",\n]\n' "${c% *}" "${c#* }"
  done >> "$dir/$file"
}

# expect NAME WANT_EXIT WANT_OUTPUT
expect() {
  local out code
  out=$(bash "$check" "$dir/Cargo.lock" "$dir/Cargo.wasm.lock" 2>&1)
  code=$?
  if [[ $code -ne $2 || "$out" != *"$3"* ]]; then
    echo "FAIL [$1]: exit $code, want $2 with '$3'; output:"$'\n'"$out" >&2
    failures=$((failures + 1))
  else
    echo "ok   [$1]"
  fi
}

root=("app 0.1.0" "leptos 0.8.2" "serde 1.0.1" "syn 2.0.0" "wasm-bindgen 0.2.130" "wasm-bindgen-cli 0.2.130")

lock Cargo.lock "${root[@]}"
lock Cargo.wasm.lock "direct-cargo-bazel-deps 0.0.1" "leptos 0.8.2" "serde 1.0.1" "wasm-bindgen 0.2.130"
expect "a subset at the same versions" 0 "OK"

lock Cargo.wasm.lock "direct-cargo-bazel-deps 0.0.1" "leptos 0.8.2" "js-sys 0.3.1" "wasm-bindgen 0.2.130"
expect "a package missing from Cargo.lock" 1 "js-sys 0.3.1: in Cargo.wasm.lock, not in Cargo.lock"
expect "the fix is named" 1 "tools/repo/repin.sh"

lock Cargo.wasm.lock "direct-cargo-bazel-deps 0.0.1" "leptos 0.8.1" "wasm-bindgen 0.2.130"
expect "a package at another version" 1 "leptos 0.8.1: in Cargo.wasm.lock, not in Cargo.lock"

lock Cargo.lock "app 0.1.0" "leptos 0.8.2" "wasm-bindgen 0.2.131" "wasm-bindgen-cli 0.2.130"
lock Cargo.wasm.lock "direct-cargo-bazel-deps 0.0.1" "leptos 0.8.2" "wasm-bindgen 0.2.131"
expect "the library and the command at different versions" 1 "wasm-bindgen 0.2.131 and wasm-bindgen-cli 0.2.130"

lock Cargo.lock "app 0.1.0" "leptos 0.8.2" "wasm-bindgen 0.2.130"
lock Cargo.wasm.lock "direct-cargo-bazel-deps 0.0.1" "leptos 0.8.2" "wasm-bindgen 0.2.130"
expect "no wasm-bindgen command" 1 "wasm-bindgen-cli: not in Cargo.lock"

# The sqlx command of heptapedal's image (specs/015-heptapedal-image-bazel/research.md, R3)
wasm=("direct-cargo-bazel-deps 0.0.1" "leptos 0.8.2" "wasm-bindgen 0.2.130")
lock Cargo.wasm.lock "${wasm[@]}"
lock Cargo.lock "${root[@]}" "sqlx 0.8.6" "sqlx-cli 0.8.6"
expect "sqlx and its command at the same version" 0 "OK"

lock Cargo.lock "${root[@]}" "sqlx 0.8.7" "sqlx-cli 0.8.6"
expect "sqlx and its command at different versions" 1 "sqlx 0.8.7 and sqlx-cli 0.8.6"

lock Cargo.lock "${root[@]}" "sqlx 0.8.6"
expect "sqlx without its command is fine" 0 "OK"

# A changed layout must not pass as an empty subset
lock Cargo.lock "${root[@]}"
lock Cargo.wasm.lock
expect "no packages found" 2 "no packages found"

if [[ $failures -gt 0 ]]; then
  echo "$failures case(s) failed" >&2
  exit 1
fi
