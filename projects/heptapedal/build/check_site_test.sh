#!/usr/bin/env bash
# Tests check_site.sh on hand-made sites (specs/012-heptapedal-site-bazel/contracts/site.md).
set -uo pipefail

check=$1  # path to check_site.sh
failures=0
dir=$(mktemp -d "${TEST_TMPDIR:-/tmp}/site.XXXXXX")

hash16() {
  if command -v sha256sum >/dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -c1-16
}

# good: a complete site in $dir/site and $dir/hash.txt
good() {
  rm -rf "$dir/site" "$dir/hash.txt" "$dir/x"
  mkdir -p "$dir/site/pkg" "$dir/x"
  echo 'export default 1;' > "$dir/x/js"; echo 'wasm' > "$dir/x/wasm"; echo 'body{}' > "$dir/x/css"
  echo '<svg/>' > "$dir/site/favicon.svg"
  local kind h
  for kind in js wasm css; do
    h=$(hash16 "$dir/x/$kind")
    cp "$dir/x/$kind" "$dir/site/pkg/hepta.$h.$kind"
    echo "$kind: $h" >> "$dir/hash.txt"
  done
}

# expect NAME WANT_EXIT WANT_OUTPUT
expect() {
  local out code
  out=$(bash "$check" "$dir/site" "$dir/hash.txt" hepta favicon.svg 2>&1)
  code=$?
  if [[ $code -ne $2 || "$out" != *"$3"* ]]; then
    echo "FAIL [$1]: exit $code, want $2 with '$3'; output:"$'\n'"$out" >&2
    failures=$((failures + 1))
  else
    echo "ok   [$1]"
  fi
}

good
expect "a complete site" 0 "OK"

# Bazel's runfiles give the files as symlinks
good; mkdir "$dir/real"; mv "$dir"/site/pkg/* "$dir/real/"
for f in "$dir"/real/*; do ln -s "$f" "$dir/site/pkg/$(basename "$f")"; done
expect "files given as symlinks" 0 "OK"
rm -rf "$dir/real"

good; rm "$dir/site/favicon.svg"
expect "a missing asset" 1 "favicon.svg: missing or empty"

good; rm "$dir"/site/pkg/*.css
expect "a missing file" 1 "css: no file"

good; : > "$dir/site/favicon.svg"
expect "an empty asset" 1 "favicon.svg: missing or empty"

good; for f in "$dir"/site/pkg/*.wasm; do : > "$f"; done
expect "an empty file" 1 "is empty"

good; sed -i.bak 's/^js: .*/js: 0000000000000000/' "$dir/hash.txt"
expect "a name not in hash.txt" 1 "js: no file"

good; for f in "$dir"/site/pkg/*.js; do echo changed >> "$f"; done
expect "a hash that does not match" 1 "does not match its contents"

good; echo extra > "$dir/site/pkg/hepta.extra.js"
expect "a fourth file in pkg/" 1 "pkg/ holds 4 files, want 3"

good; printf 'wasm: x\njs: y\n' > "$dir/hash.txt"
expect "hash.txt in another layout" 1 "hash.txt: want the lines js, wasm, css"

if [[ $failures -gt 0 ]]; then
  echo "$failures case(s) failed" >&2
  exit 1
fi
