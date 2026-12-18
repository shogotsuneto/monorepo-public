#!/usr/bin/env bash
# `bazel run //projects/heptapedal:serve`: starts the server with the site Bazel built
# (specs/012-heptapedal-site-bazel/contracts/site.md). Bazel runs it in its runfiles, where the
# server and the site sit at the paths below. A variable already set in the shell wins; everything
# else (DATABASE_URL, RUST_LOG, …) comes from the shell, as with cargo-leptos. Arguments go to the
# server.
set -euo pipefail
here=$PWD

export LEPTOS_OUTPUT_NAME="${LEPTOS_OUTPUT_NAME:-hepta}"
export LEPTOS_SITE_ROOT="${LEPTOS_SITE_ROOT:-$here/projects/heptapedal/site}"
export LEPTOS_SITE_PKG_DIR="${LEPTOS_SITE_PKG_DIR:-pkg}"
export LEPTOS_HASH_FILES="${LEPTOS_HASH_FILES:-true}"
# Leptos reads it relative to the server binary unless it is absolute.
export LEPTOS_HASH_FILE_NAME="${LEPTOS_HASH_FILE_NAME:-$here/projects/heptapedal/hash.txt}"
export LEPTOS_SITE_ADDR="${LEPTOS_SITE_ADDR:-127.0.0.1:3000}"

echo "› serving http://$LEPTOS_SITE_ADDR (Ctrl-C to stop)" >&2
exec "$here/projects/heptapedal/crates/server/hepta" "$@"
