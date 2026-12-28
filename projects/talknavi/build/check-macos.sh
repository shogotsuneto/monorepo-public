#!/usr/bin/env bash
# Type-checks talknavi's macOS-only code from Linux, with Cargo
# (specs/014-talknavi-transcript/research.md, R11).
#
#   projects/talknavi/build/check-macos.sh
#
# A convenience for whoever works in the agent container: it catches type errors in the capture and
# shell crates before a person builds on a Mac. It is not a check Bazel or CI runs, and it does not
# link or run anything.
set -euo pipefail
cd "$(dirname "$0")/../../.."

target=aarch64-apple-darwin
rustup target list --installed | grep -qx "$target" || rustup target add "$target"

# Two dependencies compile a little Objective-C or C++ in their build scripts (the window toolkit's
# exception helper, the tokenizer's suffix array). A type-check uses no object code, so a "compiler"
# and an "archiver" that only create the file they are asked for are enough.
stub=$(mktemp -d)
trap 'rm -rf "$stub"' EXIT
cat > "$stub/cc" <<'SH'
#!/bin/sh
while [ $# -gt 0 ]; do
  if [ "$1" = "-o" ]; then : > "$2"; fi
  shift
done
SH
cat > "$stub/ar" <<'SH'
#!/bin/sh
for arg in "$@"; do
  case "$arg" in *.a) : >> "$arg" ;; esac
done
SH
chmod +x "$stub/cc" "$stub/ar"

CC_aarch64_apple_darwin="$stub/cc" CXX_aarch64_apple_darwin="$stub/cc" AR_aarch64_apple_darwin="$stub/ar" \
  cargo check --target "$target" -p talknavi-capture -p talknavi-app -p talknavi-shell
echo "OK: talknavi type-checks for $target"
