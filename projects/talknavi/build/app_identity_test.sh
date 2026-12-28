#!/usr/bin/env bash
# Checks that talknavi's identifier and version are the same everywhere they are written
# (review of #23): macOS ties the permissions to Info.plist's CFBundleIdentifier, Tauri derives
# the app's data and config directories from tauri.conf.json's identifier, and a mismatch would
# give no error.
#   $1 build/Info.plist   $2 crates/shell/tauri.conf.json   $3 crates/shell/Cargo.toml
set -euo pipefail

info_plist=$1
tauri_conf=$2
shell_cargo=$3

failures=0
fail() {
  echo "FAIL: $*" >&2
  failures=$((failures + 1))
}

# The <string> on the line after a <key> in Info.plist.
plist_value() {
  sed -n "/<key>$1<\/key>/{n;s/.*<string>\(.*\)<\/string>.*/\1/p;}" "$info_plist"
}
# A top-level string field of tauri.conf.json (one field per line, as the file is written).
conf_value() {
  sed -n "s/^  \"$1\": *\"\([^\"]*\)\".*/\1/p" "$tauri_conf"
}

# Compares two values, each of which must have been found.
same() {
  local what=$1 left_name=$2 left=$3 right_name=$4 right=$5
  if [[ -z "$left" ]]; then            # nothing found on the left
    fail "no $what found in $left_name"
  elif [[ -z "$right" ]]; then         # nothing found on the right
    fail "no $what found in $right_name"
  elif [[ "$left" != "$right" ]]; then # both found, but different
    fail "$what differs: $left_name has $left, $right_name has $right"
  fi
}

# The identifier: Info.plist and tauri.conf.json.
same identifier Info.plist "$(plist_value CFBundleIdentifier)" \
  tauri.conf.json "$(conf_value identifier)"

# The version: Info.plist, tauri.conf.json and the shell's manifest.
plist_version=$(plist_value CFBundleShortVersionString)
same version Info.plist "$plist_version" tauri.conf.json "$(conf_value version)"
same version Info.plist "$plist_version" \
  "the shell's Cargo.toml" "$(sed -n 's/^version *= *"\([^"]*\)".*/\1/p' "$shell_cargo")"

# The result.
if ((failures > 0)); then
  exit 1
fi
echo "OK: identifier and version agree"
