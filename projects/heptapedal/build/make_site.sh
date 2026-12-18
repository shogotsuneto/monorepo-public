#!/usr/bin/env bash
# The action of leptos_site (site.bzl): builds the site directory and hash.txt
# (specs/012-heptapedal-site-bazel/contracts/site.md).
#
#   make_site.sh WASM_BINDGEN TAILWINDCSS WASM_OPT WASM STYLESHEET NAME SITE HASH_FILE ASSET...
#
# WASM_OPT is empty except in -c opt builds, which also minify the stylesheet.
set -euo pipefail
bindgen=$1 tailwind=$2 wasm_opt=$3 wasm=$4 stylesheet=$5 name=$6 site=$7 hash_file=$8
shift 8

work="$site.work"
rm -rf "$work"
mkdir -p "$work" "$site/pkg"
trap 'rm -rf "$work"' EXIT

"$bindgen" --target web --no-typescript --out-dir "$work" --out-name "$name" "$wasm"
if [[ -n "$wasm_opt" ]]; then
  "$wasm_opt" -Oz --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext \
    --enable-mutable-globals --enable-reference-types --enable-multivalue \
    "$work/${name}_bg.wasm" -o "$work/${name}_bg.opt.wasm"
  mv "$work/${name}_bg.opt.wasm" "$work/${name}_bg.wasm"
fi
"$tailwind" --input "$stylesheet" --output "$work/$name.css" ${wasm_opt:+--minify} 2> "$work/tailwind.log" \
  || { cat "$work/tailwind.log" >&2; exit 1; }

# The first 16 hex digits of the SHA-256 of the contents
hash16() {
  if command -v sha256sum >/dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -c1-16
}
: > "$hash_file"
for kind in js wasm css; do
  src="$work/$name.$kind"
  [[ $kind == wasm ]] && src="$work/${name}_bg.wasm"
  h=$(hash16 "$src")
  cp "$src" "$site/pkg/$name.$h.$kind"
  echo "$kind: $h" >> "$hash_file"
done
for asset in "$@"; do
  cp "$asset" "$site/"
done
