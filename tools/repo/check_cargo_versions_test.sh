#!/usr/bin/env bash
# Tests check_cargo_versions.sh on fixture trees (specs/009-heptapedal-bazel-build/research.md, R2).
set -uo pipefail

check=$1  # path to check_cargo_versions.sh
failures=0

# new_tree: a root workspace with one member whose dependencies all come from the workspace
new_tree() {
  local root
  root=$(mktemp -d "${TEST_TMPDIR:-/tmp}/tree.XXXXXX")
  mkdir -p "$root/projects/app/crates/one"
  printf '[workspace]\nmembers = ["projects/app/crates/one"]\n[workspace.dependencies]\nserde = "1"\n' > "$root/Cargo.toml"
  : > "$root/Cargo.lock"
  printf '# comment\n' > "$root/.bazelignore"
  printf '[package]\nname = "one"\nversion = "0.1.0"\n\n[dependencies]\nserde.workspace = true\n' \
    > "$root/projects/app/crates/one/Cargo.toml"
  echo "$root"
}

# crate LINES...: a new tree whose member has these lines after its [package] table
crate() {
  local root
  root=$(new_tree)
  printf '%s\n' '[package]' 'name = "one"' 'version = "0.1.0"' "$@" > "$root/projects/app/crates/one/Cargo.toml"
  echo "$root"
}

# expect NAME WANT_EXIT WANT_OUTPUT ROOT
expect() {
  local name=$1 want_exit=$2 want_out=$3 root=$4 out code
  out=$(bash "$check" "$root" 2>&1)
  code=$?
  if [[ $code -ne $want_exit ]]; then
    echo "FAIL [$name]: exit $code, want $want_exit; output:"$'\n'"$out" >&2
    failures=$((failures + 1))
  elif [[ -n "$want_out" && "$out" != *"$want_out"* ]]; then
    echo "FAIL [$name]: output lacks '$want_out'; output:"$'\n'"$out" >&2
    failures=$((failures + 1))
  else
    echo "ok   [$name]"
  fi
}

one="projects/app/crates/one/Cargo.toml"

expect "versions and lockfile only at the root" 0 "" "$(new_tree)"

t=$(mktemp -d "${TEST_TMPDIR:-/tmp}/tree.XXXXXX")
expect "a repository without Rust" 0 "" "$t"

t=$(new_tree); : > "$t/projects/app/Cargo.lock"
expect "a lockfile outside the root" 1 "projects/app/Cargo.lock: " "$t"

# What a crate may write
expect "workspace dependencies, in each notation" 0 "" "$(crate \
  '[dependencies]' 'serde.workspace = true' 'uuid = { workspace = true, features = ["v4"] }' \
  '[dev-dependencies.tokio]' 'workspace = true' 'features = [' '  "full", # "version = 1"' ']')"
expect "a path dependency" 0 "" "$(crate '[dependencies]' 'core = { path = "../core", features = ["ssr"] }')"
expect "'version' outside a dependency" 0 "" "$(crate \
  '[features]' 'version = []' '[package.metadata.tool]' 'version = "1"')"
expect "a version in a comment" 0 "" "$(crate '[dependencies]' '# serde = "1"' 'serde.workspace = true # = "1"')"

# What it may not
expect "a workspace outside the root" 1 "$one:4: " "$(crate '[workspace]')"
expect "a workspace table outside the root" 1 "$one:4: " "$(crate '[workspace.dependencies]' 'serde = "1"')"
expect "a plain version" 1 "$one:5: " "$(crate '[dependencies]' 'serde = "1"')"
expect "a version in single quotes" 1 "$one:5: " "$(crate '[dependencies]' "serde = '1'")"
expect "a version in an inline table" 1 "$one:5: " "$(crate '[dependencies]' 'serde = { features = ["derive"], version = "1" }')"
expect "a version after a list over several lines" 1 "$one:5: " \
  "$(crate '[dependencies]' 'serde = { features = [' '  "derive",' '], version = "1" }')"
expect "a version as a dotted key" 1 "$one:5: " "$(crate '[dependencies]' 'serde.version = "1"')"
expect "a version in a table of its own" 1 "$one:6: " "$(crate '[dependencies.serde]' 'default-features = false' 'version = "1"')"
expect "a git dependency" 1 "$one:5: " "$(crate '[dependencies]' 'serde = { git = "https://example.com/serde" }')"
expect "a dev dependency" 1 "$one:5: " "$(crate '[dev-dependencies]' 'serde = "1"')"
expect "a build dependency" 1 "$one:5: " "$(crate '[build-dependencies]' 'serde = "1"')"
expect "a dependency of one target" 1 "$one:5: " \
  "$(crate "[target.'cfg(target_arch = \"wasm32\")'.dependencies]" 'serde = "1"')"
expect "two versions are two problems" 1 "2 problem(s)" "$(crate '[dependencies]' 'a = "1"' 'b = "2"')"

# Projects Bazel does not load keep their own versions until their integration
t=$(crate '[workspace]' '[dependencies]' 'serde = "1"'); : > "$t/projects/app/Cargo.lock"
echo "projects/app" >> "$t/.bazelignore"
expect "a project in .bazelignore is skipped" 0 "" "$t"

t=$(crate '[dependencies]' 'serde = "1"'); echo "projects/ap" >> "$t/.bazelignore"
expect "a mark for a project with a shorter name does not cover it" 1 "$one:5: " "$t"

# Copies made by tools
t=$(new_tree); mkdir -p "$t/target/package/x" "$t/.cache/y"
: > "$t/target/package/x/Cargo.lock"; : > "$t/.cache/y/Cargo.lock"
expect "build output and hidden directories are skipped" 0 "" "$t"

if ((failures > 0)); then
  echo "$failures failure(s)" >&2
  exit 1
fi
echo "OK"
