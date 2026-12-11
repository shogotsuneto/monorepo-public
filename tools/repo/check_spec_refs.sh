#!/usr/bin/env bash
# Reports references to spec paths that do not exist.
# Contract: specs/001-decision-records/contracts/check-spec-refs.md
#
#   check_spec_refs.sh ROOT < file-list
#
# Reads paths relative to ROOT on stdin, finds every `specs/NNN-<slug>[/path]`
# in those files (NNN = three digits, so placeholders such as specs/NNN-<slug>/
# never match), and checks that each target exists under ROOT.
set -euo pipefail

if [[ $# -ne 1 || ! -d "$1" ]]; then
  echo "usage: check_spec_refs.sh ROOT < file-list (ROOT must be a directory)" >&2
  exit 2
fi
root=$1
pattern='specs/[0-9]{3}-[a-z0-9-]+(/[A-Za-z0-9._/-]*)?'

# Regular files only (skips submodules, symlinked dirs, deleted paths), as a
# NUL-separated list so any file name is safe.
files=$(mktemp)
trap 'rm -f "$files"' EXIT
while IFS= read -r path; do
  [[ -n "$path" && -f "$root/$path" ]] && printf '%s\0' "$path"
done > "$files"

checked=0
missing=0
# grep --null puts a NUL between file name and match; -I skips binary files.
# xargs exits 123 when a grep finds nothing, which is not an error here.
while IFS= read -r -d '' file && IFS= read -r ref; do
  # Drop sentence punctuation and trailing slashes: "specs/x/." -> "specs/x"
  while [[ "$ref" == *. || "$ref" == */ ]]; do ref=${ref%?}; done
  checked=$((checked + 1))
  if [[ ! -e "$root/$ref" ]]; then
    echo "$file: $ref"
    missing=$((missing + 1))
  fi
done < <(cd "$root" && { xargs -0 -r grep -oIHE --null -- "$pattern" < "$files" || [[ $? -eq 123 ]]; })

if ((missing > 0)); then
  echo "FAIL: $missing missing spec references ($checked checked)"
  exit 1
fi
echo "OK: $checked spec references checked"
