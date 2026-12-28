#!/usr/bin/env bash
# Tests check_wasm_specs.sh on fixture files (specs/012-heptapedal-site-bazel/research.md, R1).
set -uo pipefail

check=$1  # path to check_wasm_specs.sh
failures=0
dir=$(mktemp -d "${TEST_TMPDIR:-/tmp}/wasmspecs.XXXXXX")

# module "NAME"...: writes MODULE.bazel with one crate_wasm.spec per name (the last over two lines)
module() {
  local n
  {
    printf 'crate = use_extension("@rules_rust//crate_universe:extensions.bzl", "crate")\n'
    printf 'crate.spec(package = "native_only", version = "1")\n'
    for n in "$@"; do
      printf 'crate_wasm.spec(package = "%s", version = "1", features = ["a"], repositories = ["crates_wasm"])\n' "$n"
    done
    printf 'crate_wasm.spec(\n    package = "multi_line",\n    version = "1",\n)\n'
  } > "$dir/MODULE.bazel"
}

cat > "$dir/app.toml" <<'TOML'
[package]
name = "hepta-app"

[dependencies]
leptos = { workspace = true }
serde = { workspace = true }
core = { path = "../core", optional = true }
axum = { workspace = true, optional = true }

[features]
ssr = ["dep:axum"]
TOML
cat > "$dir/frontend.toml" <<'TOML'
[package]
name = "hepta-frontend"

[target.'cfg(target_arch = "wasm32")'.dependencies]
app = { package = "hepta-app", path = "../app", default-features = false, features = ["hydrate"] }
leptos = { workspace = true, features = ["hydrate"] }
multi_line = { workspace = true }
wasm-bindgen = { workspace = true }
TOML

# expect NAME WANT_EXIT WANT_OUTPUT
expect() {
  local out code
  out=$(bash "$check" "$dir/MODULE.bazel" "$dir/app.toml" "$dir/frontend.toml" 2>&1)
  code=$?
  if [[ $code -ne $2 || "$out" != *"$3"* ]]; then
    echo "FAIL [$1]: exit $code, want $2 with '$3'; output:"$'\n'"$out" >&2
    failures=$((failures + 1))
  else
    echo "ok   [$1]"
  fi
}

module leptos serde wasm-bindgen
expect "the same names; optional and path dependencies left out" 0 "OK"

module leptos wasm-bindgen
expect "a dependency without a spec" 1 "serde: a dependency of the browser half, not in crate_wasm.spec"
expect "where to add it is named" 1 "MODULE.bazel"

module leptos serde wasm-bindgen gloo
expect "a spec no crate depends on" 1 "gloo: in crate_wasm.spec, not a dependency of the browser half"

cat > "$dir/ui.toml" <<'TOML'
[package]
name = "talknavi-ui"

[target.'cfg(target_arch = "wasm32")'.dependencies]
view = { path = "../view" }
js-sys = { workspace = true }
leptos = { workspace = true }
TOML
# expect_more NAME WANT_EXIT WANT_OUTPUT: with a second browser-side crate
expect_more() {
  local out code
  out=$(bash "$check" "$dir/MODULE.bazel" "$dir/app.toml" "$dir/frontend.toml" "$dir/ui.toml" 2>&1)
  code=$?
  if [[ $code -ne $2 || "$out" != *"$3"* ]]; then
    echo "FAIL [$1]: exit $code, want $2 with '$3'; output:"$'\n'"$out" >&2
    failures=$((failures + 1))
  else
    echo "ok   [$1]"
  fi
}
module leptos serde wasm-bindgen js-sys
expect_more "a second browser-side crate's dependencies count" 0 "OK"
module leptos serde wasm-bindgen
expect_more "a second browser-side crate's dependency without a spec" 1 "js-sys: a dependency of the browser half, not in crate_wasm.spec"

cat > "$dir/view.toml" <<'TOML'
[package]
name = "talknavi-view"

[dependencies]
serde = { workspace = true }
time = { workspace = true }
core = { path = "../core" }

[dev-dependencies]
serde_json = { workspace = true }
TOML
# expect_both NAME WANT_EXIT WANT_OUTPUT: with a crate built for both sides (`--both`), whose
# dependencies are read from [dependencies]
expect_both() {
  local out code
  out=$(bash "$check" "$dir/MODULE.bazel" "$dir/app.toml" "$dir/frontend.toml" "$dir/ui.toml" \
    --both "$dir/view.toml" 2>&1)
  code=$?
  if [[ $code -ne $2 || "$out" != *"$3"* ]]; then
    echo "FAIL [$1]: exit $code, want $2 with '$3'; output:"$'\n'"$out" >&2
    failures=$((failures + 1))
  else
    echo "ok   [$1]"
  fi
}
module leptos serde wasm-bindgen js-sys time
expect_both "a crate built for both sides: its dependencies count, not its dev or path ones" 0 "OK"
module leptos serde wasm-bindgen js-sys
expect_both "a crate built for both sides: a dependency without a spec" 1 "time: a dependency of the browser half, not in crate_wasm.spec"

module
printf '' > "$dir/MODULE.bazel"
expect "no specs found" 2 "no crate_wasm.spec found"

if [[ $failures -gt 0 ]]; then
  echo "$failures case(s) failed" >&2
  exit 1
fi
