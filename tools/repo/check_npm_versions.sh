#!/usr/bin/env bash
# The tool: checks that each npm dependency's version is written once, in the root pnpm catalog
# (constitution II; specs/017-heptapedal-nextjs-scaffold, SC-005), and that the lockfile was
# refreshed after the catalog changed (tools/repo/repin.sh).
#
#   check_npm_versions.sh pnpm-workspace.yaml pnpm-lock.yaml ROOT_PACKAGE_JSON [PACKAGE_JSON...]
#
# Reports:
#   - a catalog entry whose lockfile specifier (`catalogs: default:`) differs or is missing, and a
#     lockfile entry the catalog no longer has;
#   - a dependency in a package.json (dependencies, devDependencies, optionalDependencies) whose
#     value is not "catalog:" or "workspace:…" (peerDependencies are ranges, not versions: not read);
#   - a package whose dependency names differ from the ones the lockfile records for it
#     (`importers:`): a dependency added or removed without refreshing the lockfile;
#   - an entry of `packages:` with no PACKAGE_JSON given for it, so that a new package is not left
#     out of the check (its package.json goes into //tools/repo:npm_versions_test).
#
# The files are read line by line as the repository writes them: package.json with one dependency
# per line, the YAML in block style. Prints one line per problem and exits 1 if there is any.
# Compatible with macOS bash 3.2, BSD sed and awk.
set -euo pipefail

if [[ $# -lt 3 ]]; then
  echo "usage: check_npm_versions.sh pnpm-workspace.yaml pnpm-lock.yaml ROOT_PACKAGE_JSON [PACKAGE_JSON...]" >&2
  exit 2
fi
for f in "$@"; do
  [[ -f "$f" ]] || { echo "not a file: $f" >&2; exit 2; }
done
workspace=$1
lock=$2
shift 2
problems=0
report() { echo "$1"; problems=$((problems + 1)); }

# --- The catalog and the lockfile's record of it ----------------------------------------------------

# "name version" for each entry under `catalog:` (two-space indent), quotes removed, comments skipped.
catalog=$(awk '
  /^[^[:space:]#]/ { in_catalog = ($0 ~ /^catalog:[[:space:]]*$/); next }
  in_catalog && /^  [^[:space:]#]/ {
    line = $0
    sub(/[[:space:]]+#.*$/, "", line)
    split(line, kv, /:[[:space:]]+/)
    name = kv[1]; value = kv[2]
    gsub(/^[[:space:]]+|["\047]/, "", name)
    gsub(/["\047[:space:]]/, "", value)
    print name, value
  }
' "$workspace" | sort)
if grep -q '^catalogs:' "$workspace"; then
  report "$workspace: named catalogs (catalogs:) are not checked; use the default catalog (catalog:)"
fi
if [[ -z "$catalog" ]]; then
  report "$workspace: no catalog: entries"
fi

# "name specifier" for each entry under `catalogs:` → `  default:` in the lockfile: the name at
# four spaces, its `specifier:` at six.
locked=$(awk '
  /^[^[:space:]]/ { in_catalogs = ($0 ~ /^catalogs:/); next }
  in_catalogs && /^  [^[:space:]]/ { in_default = ($0 ~ /^  default:/); next }
  in_catalogs && in_default && /^    [^[:space:]]/ {
    name = $0
    gsub(/^[[:space:]]+|:[[:space:]]*$|["\047]/, "", name)
    next
  }
  in_catalogs && in_default && /^      specifier:/ {
    value = $0
    sub(/^[[:space:]]*specifier:[[:space:]]*/, "", value)
    gsub(/["\047[:space:]]/, "", value)
    print name, value
  }
' "$lock" | sort)

# Entries present on one side only, or with different versions, in the two "name version" lists.
while read -r name version; do
  [[ -n "$name" ]] || continue
  other=$(printf '%s\n' "$locked" | awk -v n="$name" '$1 == n { print $2 }')
  if [[ -z "$other" ]]; then
    report "$lock: no catalog entry for $name (catalog: $version); run tools/repo/repin.sh"
  elif [[ "$other" != "$version" ]]; then
    report "$lock: $name is $other, the catalog says $version; run tools/repo/repin.sh"
  fi
done <<< "$catalog"
while read -r name version; do
  [[ -n "$name" ]] || continue
  if ! printf '%s\n' "$catalog" | awk -v n="$name" '$1 == n { found = 1 } END { exit !found }'; then
    report "$lock: $name ($version) is no longer in the catalog; run tools/repo/repin.sh"
  fi
done <<< "$locked"

# --- Every dependency of every package comes from the catalog ----------------------------------------

found=$(for package in "$@"; do
  awk -v file="$package" '
    /"(dependencies|devDependencies|optionalDependencies)"[[:space:]]*:/ {
      if ($0 ~ /\{[^}]*"[^"]+"[[:space:]]*:/) {
        printf "%s:%d: write one dependency per line\n", file, FNR
      } else if ($0 !~ /\{\}/) {
        inside = 1
      }
      next
    }
    inside && /^[[:space:]]*}/ { inside = 0; next }
    inside && /"[^"]+"[[:space:]]*:/ {
      line = $0
      sub(/^[[:space:]]*"/, "", line)
      name = line; sub(/".*/, "", name)
      value = line; sub(/^[^"]*"[[:space:]]*:[[:space:]]*"/, "", value); sub(/".*/, "", value)
      if (value != "catalog:" && value !~ /^workspace:/)
        printf "%s:%d: %s is \"%s\": write the version in the root catalog and \"catalog:\" here\n", file, FNR, name, value
    }
  ' "$package"
done)
while IFS= read -r line; do
  [[ -n "$line" ]] && report "$line"
done <<< "$found"

# --- Each package's dependencies are the ones the lockfile records -----------------------------------

# The dependency names of one package.json, sorted (the same lines as read above).
names_in_package() {
  awk '
    /"(dependencies|devDependencies|optionalDependencies)"[[:space:]]*:/ { inside = ($0 !~ /[{][^}]*[}]/); next }
    inside && /^[[:space:]]*}/ { inside = 0; next }
    inside && /"[^"]+"[[:space:]]*:/ { line = $0; sub(/^[[:space:]]*"/, "", line); sub(/".*/, "", line); print line }
  ' "$1" | sort -u
}

# The dependency names the lockfile records for one importer (`importers:` → `  DIR:` →
# `    dependencies:` and the like → `      NAME:`), sorted.
names_in_lock() {
  awk -v dir="$1" '
    /^[^[:space:]]/ { in_importers = ($0 ~ /^importers:/); next }
    in_importers && /^  [^[:space:]]/ {
      name = $0; gsub(/^[[:space:]]+|:[[:space:]]*$|["\047]/, "", name); mine = (name == dir); next
    }
    in_importers && mine && /^    [^[:space:]]/ { listed = ($0 ~ /^    (dependencies|devDependencies|optionalDependencies):/); next }
    in_importers && mine && listed && /^      [^[:space:]]/ {
      name = $0; gsub(/^[[:space:]]+|:[[:space:]]*$|["\047]/, "", name); print name
    }
  ' "$lock" | sort -u
}

base=$(dirname "$workspace")
for package in "$@"; do
  # The package's directory relative to the workspace file, as the lockfile names it ("." for the root).
  dir=$(dirname "$package")
  if [[ "$base" != "." ]]; then
    if [[ "$dir" == "$base" ]]; then dir=.; else dir=${dir#"$base"/}; fi
  fi
  declared=$(names_in_package "$package")
  recorded=$(names_in_lock "$dir")
  if [[ "$declared" != "$recorded" ]]; then
    # Names on one side only: comm -23 keeps those of the first list, -13 those of the second.
    added=$(comm -23 <(printf '%s\n' "$declared") <(printf '%s\n' "$recorded") | tr '\n' ' ')
    removed=$(comm -13 <(printf '%s\n' "$declared") <(printf '%s\n' "$recorded") | tr '\n' ' ')
    report "$lock: the dependencies recorded for $dir differ from $package (not locked: ${added:-none}; locked, no longer declared: ${removed:-none}); run tools/repo/repin.sh"
  fi
done

# --- Every workspace package is given --------------------------------------------------------------

# The packages' directories relative to the workspace file, which `packages:` entries are relative to.
given=""
for package in "$@"; do
  dir=$(dirname "$package")
  [[ "$base" == "." ]] || dir=${dir#"$base"/}
  given="$given $dir "
done
# Each `  - path` under `packages:`, quotes removed.
for entry in $(awk '
  /^[^[:space:]#]/ { in_packages = ($0 ~ /^packages:/); next }
  in_packages && /^  - / { sub(/^  - [[:space:]]*/, ""); gsub(/["\047[:space:]]/, ""); print }
' "$workspace"); do
  case "$entry" in
    *'*'*) report "$workspace: packages: $entry is a pattern; list each package's directory" ;;
    *) [[ "$given" == *" $entry "* ]] || report "$workspace: packages: $entry has no package.json in the check (//tools/repo:npm_versions_test)" ;;
  esac
done

if [[ $problems -gt 0 ]]; then
  exit 1
fi
echo "npm versions: $(printf '%s\n' "$catalog" | wc -l | tr -d ' ') in the catalog, all locked; $# package.json, all \"catalog:\""
