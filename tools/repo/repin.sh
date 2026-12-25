#!/usr/bin/env bash
# Refreshes every lockfile after a change to a Rust or npm dependency, from anywhere in the checkout:
#
#   tools/repo/repin.sh
#
# 1. Repin: Cargo.lock and cargo-bazel-lock.json follow the root Cargo.toml.
# 2. Copy Cargo.lock to Cargo.wasm.lock, so the browser-only universe (MODULE.bazel, crates_wasm)
#    starts from the versions of the rest of the repository.
# 3. Repin again: Cargo.wasm.lock keeps only what the browser half uses, and
#    cargo-bazel-lock-wasm.json follows it.
# 4. pnpm-lock.yaml follows pnpm-workspace.yaml's catalog and the packages' package.json, written by
#    the pnpm Bazel provides (the one rules_js reads it with), then deduplicated
#    (specs/017-heptapedal-nextjs-scaffold/research.md, R2).
# Commit every lockfile afterwards (specs/012-heptapedal-site-bazel/research.md, R1).
set -euo pipefail
cd "$(git -C "$(dirname "$0")" rev-parse --show-toplevel)"

[[ -f Cargo.wasm.lock ]] || cp Cargo.lock Cargo.wasm.lock
[[ -f cargo-bazel-lock-wasm.json ]] || echo '{}' > cargo-bazel-lock-wasm.json

CARGO_BAZEL_REPIN=1 bazel build --nobuild //...
cp Cargo.lock Cargo.wasm.lock
CARGO_BAZEL_REPIN=1 bazel build --nobuild //...
# Step 4: the npm lockfile.
bazel run -- @pnpm --dir "$PWD" install --lockfile-only
bazel run -- @pnpm --dir "$PWD" dedupe --lockfile-only
bazel build --nobuild //...  # MODULE.bazel.lock
echo "Done. Commit Cargo.lock, Cargo.wasm.lock, cargo-bazel-lock.json, cargo-bazel-lock-wasm.json, pnpm-lock.yaml and MODULE.bazel.lock."
