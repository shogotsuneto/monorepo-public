#!/usr/bin/env bash
# The tool: checks that the root holds the only Cargo workspace, external crate versions and
# lockfile (constitution II; specs/009-heptapedal-bazel-build/research.md, R2).
#
#   check_cargo_versions.sh ROOT
#
# Outside the root, reports every Cargo.lock, every [workspace] table and every dependency that names
# a version or a git source. Projects marked in .bazelignore are skipped: they keep their own until
# their integration. Build output and hidden directories are skipped too.
#
# Prints one line per problem and exits 1 if there is any. Compatible with macOS bash 3.2 and awk.
set -euo pipefail

if [[ $# -ne 1 || ! -d "$1" ]]; then
  echo "usage: check_cargo_versions.sh ROOT (ROOT must be a directory)" >&2
  exit 2
fi
cd "$1"

marked=""
if [[ -f .bazelignore ]]; then
  marked=$(sed -n 's|^\(projects/[^/[:space:]]*\)/\{0,1\}[[:space:]]*$|\1|p' .bazelignore)
fi

# check_manifest FILE
check_manifest() {
  awk -v file="$1" '
    function report(what) { printf "%s:%d: %s: %s\n", file, start, what, shown }
    function trim(s) { sub(/^[[:space:]]+/, "", s); sub(/[[:space:]]+$/, "", s); return s }
    function count(s, re) { return gsub(re, "", s) }
    {
      # Without the contents of strings and without comments, so that neither is read as TOML
      line = $0
      gsub(/"([^"\\]|\\.)*"|\047[^\047]*\047/, "\"\"", line)
      sub(/#.*/, "", line)
      if (depth == 0) { start = FNR; shown = trim($0); entry = "" }
      entry = entry " " line
      # A list may continue over several lines: read on until every bracket is closed
      depth += count(line, "[[{]") - count(line, "[]}]")
      if (depth > 0) next
      depth = 0
      entry = trim(entry)

      if (entry ~ /^\[/) {
        section = entry
        gsub(/[][[:space:]]/, "", section)
        if (section ~ /^workspace(\.|$)/) report("a workspace belongs in the root Cargo.toml")
        next
      }
      eq = index(entry, "=")
      if (eq == 0) next
      key = substr(entry, 1, eq - 1)
      value = trim(substr(entry, eq + 1))
      gsub(/[[:space:]]/, "", key)
      path = (section == "" ? "" : section ".") key
      if (path !~ /^(target\..*\.)?(dev-|build-)?dependencies\./) next
      if (path ~ /dependencies\.[^.]+$/ \
          ? (value ~ /^"/ || value ~ /[{,[:space:]](version|git)[[:space:]]*=/) \
          : path ~ /\.(version|git)$/)
        report("write the version in the root Cargo.toml and use `workspace = true`")
    }' "$1"
}

problems=$(
  find . \( -name target -o -name node_modules -o -name '.?*' \) -prune \
    -o \( -name Cargo.toml -o -name Cargo.lock \) -print \
    | sed 's|^\./||' | LC_ALL=C sort \
    | while IFS= read -r file; do
      [[ "$file" == */* ]] || continue # the root
      project=$(cut -d/ -f1,2 <<< "$file")
      if grep -qxF -- "$project" <<< "$marked"; then continue; fi
      # Not `case`: bash 3.2 reads a pattern's ')' inside $(...) as the end of the substitution.
      if [[ "$file" == */Cargo.lock ]]; then
        echo "$file: the root Cargo.lock is the only Cargo lockfile"
      else
        check_manifest "$file"
      fi
    done
)
if [[ -n "$problems" ]]; then
  echo "$problems"
  echo "FAIL: $(grep -c . <<< "$problems") problem(s) in Cargo manifests" >&2
  exit 1
fi
echo "OK"
