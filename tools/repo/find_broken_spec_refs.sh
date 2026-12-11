#!/usr/bin/env bash
# The tool: reports references to spec paths that do not exist.
# Contract: specs/001-decision-records/contracts/find-broken-spec-refs.md
#
#   find_broken_spec_refs.sh ROOT < file-list
#
# Reads paths relative to ROOT on stdin, finds every `specs/NNN-<slug>[/path]`
# in those files (NNN = three digits, so placeholders such as specs/NNN-<slug>/
# never match), and checks that each target exists under ROOT.
#
# It does not decide which files to read; the caller does:
#   - find_broken_spec_refs_test.sh gives it fixture files,
#   - repo_spec_refs_test.sh gives it the tracked files of the checkout.
set -euo pipefail

# Usage check: exactly one argument, and it must be an existing directory.
if [[ $# -ne 1 || ! -d "$1" ]]; then
  echo "usage: find_broken_spec_refs.sh ROOT < file-list (ROOT must be a directory)" >&2
  exit 2
fi
root=$1
pattern='specs/[0-9]{3}-[a-z0-9-]+(/[A-Za-z0-9._/-]*)?'

# Keep only listed paths that are regular files (skips submodules, symlinked
# directories, deleted paths), written NUL-separated so any file name is safe.
files=$(mktemp)
trap 'rm -f "$files"' EXIT
while IFS= read -r path; do
  # Non-empty line, and ROOT/path is a regular file.
  [[ -n "$path" && -f "$root/$path" ]] && printf '%s\0' "$path"
done > "$files"

checked=0
missing=0
# grep prints "<file>NUL<match>" per match (--null), skipping binary files (-I).
# xargs exits 123 when grep found nothing in some batch, which is not an error.
while IFS= read -r -d '' file && IFS= read -r ref; do
  # Strip trailing "." and "/" one character at a time:
  # "specs/x/research.md." -> "specs/x/research.md", "specs/x/" -> "specs/x".
  while [[ "$ref" == *. || "$ref" == */ ]]; do ref=${ref%?}; done
  checked=$((checked + 1))
  # The reference is broken if nothing (no file, no directory) is at ROOT/ref.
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
