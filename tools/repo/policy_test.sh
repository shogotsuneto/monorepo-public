#!/usr/bin/env bash
# Checks repository-level invariants:
#   - the Rust version in .mise.toml (IDE/cargo) equals the one in MODULE.bazel
#     (Bazel), so there is one Rust version in the repository (constitution II);
#   - Claude Code's bypass-permissions mode stays disabled in .claude/settings.json.
set -euo pipefail

mise_toml=$1
module_bazel=$2
claude_settings=$3

failures=0
fail() {
  echo "FAIL: $*" >&2
  failures=$((failures + 1))
}

mise_rust=$(sed -n 's/^rust *= *"\([^"]*\)".*/\1/p' "$mise_toml")
module_rust=$(sed -n 's/^ *versions *= *\["\([^"]*\)"\].*/\1/p' "$module_bazel")

# Each version must be found, and the two must be equal.
if [[ -z "$mise_rust" ]]; then          # nothing extracted from .mise.toml
  fail "no rust version found in .mise.toml"
elif [[ -z "$module_rust" ]]; then      # nothing extracted from MODULE.bazel
  fail "no rust toolchain version found in MODULE.bazel"
elif [[ "$mise_rust" != "$module_rust" ]]; then  # both found, but different
  fail "rust version differs: .mise.toml has $mise_rust, MODULE.bazel has $module_rust"
fi

if ! grep -Eq '"disableBypassPermissionsMode" *: *"disable"' "$claude_settings"; then
  fail ".claude/settings.json must set \"disableBypassPermissionsMode\": \"disable\""
fi

if ((failures > 0)); then
  exit 1
fi
echo "OK: rust $mise_rust in both places; bypass mode disabled"
