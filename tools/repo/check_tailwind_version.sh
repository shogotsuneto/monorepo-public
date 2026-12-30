#!/usr/bin/env bash
# Checks that Tailwind has one version in the repository (constitution II): the standalone command
# pinned in MODULE.bazel (heptapedal's Leptos side) and the npm packages in the pnpm catalog
# (heptapedal's Next.js side): `tailwindcss`, and `@tailwindcss/postcss`, which compiles the Next.js
# stylesheet with the Tailwind of its own version. Renovate updates the npm package but not the standalone pins, so the
# two would otherwise drift (specs/017-heptapedal-nextjs-scaffold/research.md, R6).
#
#   check_tailwind_version.sh MODULE.bazel pnpm-workspace.yaml
#
# Prints the versions found and exits 1 if they differ or either is missing. Compatible with macOS
# bash 3.2 and BSD sed.
set -euo pipefail

if [[ $# -ne 2 || ! -f "$1" || ! -f "$2" ]]; then
  echo "usage: check_tailwind_version.sh MODULE.bazel pnpm-workspace.yaml" >&2
  exit 2
fi
module=$1
workspace=$2

# Every standalone pin: the version in each release download URL.
pins=$(sed -n 's|.*tailwindlabs/tailwindcss/releases/download/v\([^/]*\)/.*|\1|p' "$module" | sort -u)
if [[ -z "$pins" ]]; then
  echo "no standalone Tailwind pin in $module" >&2
  exit 1
fi

# catalog_entry NAME: the version of `NAME: X` or `"NAME": "X"` (or '…'), indented under `catalog:`.
# NAME is a sed pattern (the / of a scope escaped by the caller).
catalog_entry() {
  sed -n "s/^  [\"']\\{0,1\\}$1[\"']\\{0,1\\}: *[\"']\\{0,1\\}\\([^\"'[:space:]]*\\)[\"']\\{0,1\\}[[:space:]]*\$/\\1/p" "$workspace"
}
catalog=$(catalog_entry 'tailwindcss')
postcss=$(catalog_entry '@tailwindcss\/postcss')
for entry in "tailwindcss:$catalog" "@tailwindcss/postcss:$postcss"; do
  if [[ -z "${entry##*:}" ]]; then
    echo "no ${entry%:*} in the catalog of $workspace" >&2
    exit 1
  fi
done

versions=$(printf '%s\n%s\n%s\n' "$pins" "$catalog" "$postcss" | sort -u)
if [[ $(printf '%s\n' "$versions" | wc -l) -ne 1 ]]; then
  echo "Tailwind has more than one version:" >&2
  echo "  standalone pins in $module: $(echo $pins)" >&2
  echo "  npm catalog in $workspace: tailwindcss $catalog, @tailwindcss/postcss $postcss" >&2
  echo "Change them together: both catalog entries, then every tailwindcss_* pin (URL and sha256)." >&2
  exit 1
fi
echo "Tailwind $versions everywhere"
