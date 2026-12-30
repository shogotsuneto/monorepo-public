#!/usr/bin/env bash
# Tests check_npm_versions.sh on fixture files (specs/017-heptapedal-nextjs-scaffold, SC-005).
set -uo pipefail

check=$1  # path to check_npm_versions.sh
failures=0
dir=$(mktemp -d "${TEST_TMPDIR:-/tmp}/npm_versions.XXXXXX")
mkdir -p "$dir/apps/a"

# --- Fixture writers -------------------------------------------------------------------------------

# workspace PACKAGES_LINES CATALOG_LINES: writes pnpm-workspace.yaml
workspace() {
  printf '# comment\npackages:\n%s\n\ncatalog:\n%s\n\nallowBuilds: {}\n' "$1" "$2" > "$dir/pnpm-workspace.yaml"
}

# lock ENTRIES [A_DEPENDENCIES]: writes pnpm-lock.yaml whose default catalog holds ENTRIES ("name
# spec" per line), and whose importers record `y` for the root and A_DEPENDENCIES (default:
# '@scope/x' and b) for apps/a
lock() {
  local a_deps=${2-"'@scope/x' b"} name spec
  {
    printf "lockfileVersion: '9.0'\n\ncatalogs:\n  default:\n"
    printf '%s\n' "$1" | while read -r name spec; do
      [[ -n "$name" ]] && printf "    %s:\n      specifier: %s\n      version: %s\n" "$name" "$spec" "$spec"
    done
    printf "\nimporters:\n\n  .:\n    devDependencies:\n      y:\n        specifier: 'catalog:'\n        version: 4.5.6\n"
    printf "\n  apps/a:\n    devDependencies:\n"
    for name in $a_deps; do
      printf "      %s:\n        specifier: 'catalog:'\n        version: 1.0.0\n" "$name"
    done
    printf "\npackages:\n\n  y@4.5.6:\n    resolution: {integrity: sha512-x}\n"
  } > "$dir/pnpm-lock.yaml"
}

# package FILE DEPENDENCY_LINES: writes a package.json with those devDependencies lines
package() {
  printf '{\n  "name": "x",\n  "private": true,\n  "devDependencies": {\n%s\n  }\n}\n' "$2" > "$dir/$1"
}

# expect NAME WANT_EXIT WANT_OUTPUT [PACKAGE_JSON...]: runs the check (default: both package.json)
expect() {
  local name=$1 want=$2 text=$3 out code
  shift 3
  [[ $# -gt 0 ]] || set -- "$dir/package.json" "$dir/apps/a/package.json"
  out=$(bash "$check" "$dir/pnpm-workspace.yaml" "$dir/pnpm-lock.yaml" "$@" 2>&1)
  code=$?
  if [[ $code -ne $want || "$out" != *"$text"* ]]; then
    echo "FAIL [$name]: exit $code, want $want with '$text'; output:"$'\n'"$out" >&2
    failures=$((failures + 1))
  else
    echo "ok   [$name]"
  fi
}

# A consistent repository: two catalog entries (one quoted, one commented), both locked.
reset() {
  workspace '  - apps/a' '  "@scope/x": 1.2.3
  # a comment
  y: 4.5.6  # trailing'
  lock "'@scope/x' 1.2.3
y 4.5.6"
  package package.json '    "y": "catalog:"'
  package apps/a/package.json '    "@scope/x": "catalog:",
    "b": "workspace:*"'
}

# --- Cases -----------------------------------------------------------------------------------------

reset
expect "consistent" 0 "2 in the catalog"

reset
workspace '  - apps/a' '  "@scope/x": 1.2.4
  y: 4.5.6'
expect "catalog changed, lockfile not refreshed" 1 "@scope/x is 1.2.3, the catalog says 1.2.4"

reset
workspace '  - apps/a' '  "@scope/x": 1.2.3
  y: 4.5.6
  z: 7.0.0'
expect "catalog entry added, not locked" 1 "no catalog entry for z"

reset
workspace '  - apps/a' '  y: 4.5.6'
expect "catalog entry removed, still locked" 1 "@scope/x (1.2.3) is no longer in the catalog"

reset
package apps/a/package.json '    "@scope/x": "1.2.3"'
expect "version written in a package" 1 '@scope/x is "1.2.3"'

reset
printf '{\n  "dependencies": { "y": "catalog:" }\n}\n' > "$dir/package.json"
expect "dependencies on one line" 1 "write one dependency per line"

reset
expect "workspace package not given" 1 "packages: apps/a has no package.json" "$dir/package.json"

reset
package apps/a/package.json '    "@scope/x": "catalog:",
    "b": "workspace:*",
    "y": "catalog:"'
expect "dependency added, lockfile not refreshed" 1 "dependencies recorded for apps/a differ"

reset
lock "'@scope/x' 1.2.3
y 4.5.6" "'@scope/x' b old"
expect "dependency removed, still recorded" 1 "dependencies recorded for apps/a differ"

reset
workspace '  - "apps/*"' '  "@scope/x": 1.2.3
  y: 4.5.6'
expect "pattern in packages" 1 "apps/* is a pattern"

if [[ $failures -gt 0 ]]; then
  echo "$failures failure(s)" >&2
  exit 1
fi
