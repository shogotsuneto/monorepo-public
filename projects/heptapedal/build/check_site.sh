#!/usr/bin/env bash
# Checks a built site against specs/012-heptapedal-site-bazel/contracts/site.md:
#
#   check_site.sh SITE_DIR HASH_FILE OUTPUT_NAME ASSET...
#
# hash.txt holds the lines js, wasm, css in that order; pkg/ holds exactly those three files, named
# OUTPUT_NAME.<hash>.<kind>; each hash is the first 16 hex digits of the SHA-256 of the file; the
# files and the assets are not empty.
set -euo pipefail
site=$1 hash_file=$2 name=$3
shift 3

hash16() {
  if command -v sha256sum >/dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -c1-16
}

problems=()
if [[ "$(cut -d: -f1 "$hash_file" | tr '\n' ' ')" != "js wasm css " ]]; then
  problems+=("hash.txt: want the lines js, wasm, css, in that order")
else
  while IFS=': ' read -r kind h; do
    f="$site/pkg/$name.$h.$kind"
    if [[ ! -f "$f" ]]; then
      problems+=("$kind: no file $name.$h.$kind in pkg/")
    elif [[ ! -s "$f" ]]; then
      problems+=("$kind: $name.$h.$kind is empty")
    elif [[ "$(hash16 "$f")" != "$h" ]]; then
      problems+=("$kind: $name.$h.$kind does not match its contents")
    fi
  done < "$hash_file"
fi
count=$(find -L "$site/pkg" -type f | wc -l | tr -d ' ')
[[ "$count" == 3 ]] || problems+=("pkg/ holds $count files, want 3")
for a in "$@"; do
  [[ -s "$site/$a" ]] || problems+=("$a: missing or empty")
done

if [[ ${#problems[@]} -gt 0 ]]; then
  printf '%s\n' "${problems[@]}"
  echo "FAIL: the site does not match specs/012-heptapedal-site-bazel/contracts/site.md" >&2
  exit 1
fi
echo "OK: $(tr '\n' ' ' < "$hash_file")"
