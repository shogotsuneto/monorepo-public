#!/usr/bin/env bash
# Refreshes every crate lockfile after a change to a Rust dependency, from anywhere in the checkout:
#
#   tools/repo/repin.sh
#
# 1. Repin: Cargo.lock and cargo-bazel-lock.json follow the root Cargo.toml.
# 2. Copy Cargo.lock to Cargo.wasm.lock, so the browser-only universe (MODULE.bazel, crates_wasm)
#    starts from the versions of the rest of the repository.
# 3. Repin again: Cargo.wasm.lock keeps only what the browser half uses, and
#    cargo-bazel-lock-wasm.json follows it.
# Commit every lockfile afterwards (specs/012-heptapedal-site-bazel/research.md, R1).
set -euo pipefail
cd "$(git -C "$(dirname "$0")" rev-parse --show-toplevel)"

[[ -f Cargo.wasm.lock ]] || cp Cargo.lock Cargo.wasm.lock
[[ -f cargo-bazel-lock-wasm.json ]] || echo '{}' > cargo-bazel-lock-wasm.json

CARGO_BAZEL_REPIN=1 bazel build --nobuild //...
cp Cargo.lock Cargo.wasm.lock
CARGO_BAZEL_REPIN=1 bazel build --nobuild //...
bazel build --nobuild //...  # MODULE.bazel.lock
echo "Done. Commit Cargo.lock, Cargo.wasm.lock, cargo-bazel-lock.json, cargo-bazel-lock-wasm.json and MODULE.bazel.lock."
