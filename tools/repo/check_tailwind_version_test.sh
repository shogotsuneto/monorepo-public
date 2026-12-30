#!/usr/bin/env bash
# Tests check_tailwind_version.sh on fixture files (specs/017-heptapedal-nextjs-scaffold/research.md,
# R6).
set -uo pipefail

check=$1  # path to check_tailwind_version.sh
failures=0
dir=$(mktemp -d "${TEST_TMPDIR:-/tmp}/tailwind.XXXXXX")

# module VERSION...: writes a MODULE.bazel with one standalone Tailwind pin per VERSION
module() {
  local v
  : > "$dir/MODULE.bazel"
  for v in "$@"; do
    printf 'http_file(\n    name = "tailwindcss_x",\n    url = "https://github.com/tailwindlabs/tailwindcss/releases/download/v%s/tailwindcss-linux-x64",\n)\n' "$v"
  done >> "$dir/MODULE.bazel"
}

# catalog LINE [POSTCSS_LINE]: writes a pnpm-workspace.yaml whose catalog holds LINE (empty: no
# tailwindcss entry) and POSTCSS_LINE (default: @tailwindcss/postcss at 4.3.5; empty: none)
catalog() {
  local postcss=${2-'  "@tailwindcss/postcss": 4.3.5'}
  printf 'packages:\n  - a\n\ncatalog:\n%s\n%s\n  typescript: 6.0.3\n' "$postcss" "$1" > "$dir/pnpm-workspace.yaml"
}

# expect NAME WANT_EXIT WANT_OUTPUT
expect() {
  local out code
  out=$(bash "$check" "$dir/MODULE.bazel" "$dir/pnpm-workspace.yaml" 2>&1)
  code=$?
  if [[ $code -ne $2 || "$out" != *"$3"* ]]; then
    echo "FAIL [$1]: exit $code, want $2 with '$3'; output:"$'\n'"$out" >&2
    failures=$((failures + 1))
  else
    echo "ok   [$1]"
  fi
}

module 4.3.5 4.3.5 4.3.5
catalog '  tailwindcss: 4.3.5'
expect "equal versions" 0 ""

catalog '  "tailwindcss": "4.3.5"'
expect "quoted key and value" 0 ""

catalog '  tailwindcss: 4.4.0'
expect "catalog differs" 1 "4.4.0"

module 4.3.5 4.4.0 4.3.5
catalog '  tailwindcss: 4.3.5'
expect "pins differ among themselves" 1 "4.4.0"

module
expect "no standalone pin" 1 "no standalone Tailwind pin"

module 4.3.5
catalog ''
expect "no catalog entry" 1 "no tailwindcss in the catalog"

catalog '  tailwindcss: 4.3.5' '  "@tailwindcss/postcss": 9.9.9'
expect "postcss plugin differs" 1 "@tailwindcss/postcss 9.9.9"

catalog '  tailwindcss: 4.3.5' "  '@tailwindcss/postcss': '4.3.5'"
expect "postcss plugin in single quotes" 0 ""

catalog '  tailwindcss: 4.3.5' ''
expect "no postcss plugin entry" 1 "no @tailwindcss/postcss in the catalog"

if [[ $failures -gt 0 ]]; then
  echo "$failures failure(s)" >&2
  exit 1
fi
