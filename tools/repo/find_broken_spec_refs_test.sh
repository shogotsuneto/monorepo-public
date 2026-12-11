#!/usr/bin/env bash
# Tests the tool, find_broken_spec_refs.sh, against its contract
# (specs/001-decision-records/contracts/find-broken-spec-refs.md).
# Each case builds a small fixture tree in a temporary directory, runs the tool
# on it, and compares the exit code and output with what the contract says.
set -uo pipefail

tool=$1  # path to find_broken_spec_refs.sh
failures=0

# The spec numbers are built at runtime so that this file holds no literal
# reference for the whole-tree check (repo_spec_refs_test) to read.
real="specs/$(printf '%03d' 1)-real-spec"
missing="specs/$((900 + 99))-gone"

# new_tree: an empty fixture root containing one existing spec directory.
new_tree() {
  local root
  root=$(mktemp -d "${TEST_TMPDIR:-/tmp}/tree.XXXXXX")
  mkdir -p "$root/$real"
  echo "decisions" > "$root/$real/research.md"
  echo "$root"
}

# expect NAME WANT_EXIT WANT_OUTPUT ROOT FILE...
#   Runs the tool on FILE... of ROOT. Passes when the exit code is WANT_EXIT
#   and, if WANT_OUTPUT is not empty, the output contains WANT_OUTPUT.
expect() {
  local name=$1 want_exit=$2 want_out=$3 root=$4
  shift 4
  local out code
  out=$(printf '%s\n' "$@" | bash "$tool" "$root" 2>&1)
  code=$?
  # Wrong exit code?
  if [[ $code -ne $want_exit ]]; then
    echo "FAIL [$name]: exit $code, want $want_exit; output:"$'\n'"$out" >&2
    failures=$((failures + 1))
  # An expected output was given, and the output does not contain it?
  elif [[ -n "$want_out" && "$out" != *"$want_out"* ]]; then
    echo "FAIL [$name]: output lacks '$want_out'; output:"$'\n'"$out" >&2
    failures=$((failures + 1))
  else
    echo "ok   [$name]"
  fi
}

# Cases. Each line of the fixture file is shown in the comment above it,
# with <real> = an existing spec directory and <missing> = one that is not there.

# "# see <missing>/research.md" -> exit 1, reported as "<file>: <reference>"
t=$(new_tree)
printf '# see %s/research.md\n' "$missing" > "$t/a.sh"
expect "missing file reference fails" 1 "a.sh: $missing/research.md" "$t" a.sh

# "see <real>/research.md for why" -> exit 0
t=$(new_tree)
printf 'see %s/research.md for why\n' "$real" > "$t/a.md"
expect "existing file reference passes" 0 "OK" "$t" a.md

# "see <real>" and "and <real>/" (a directory, without and with "/") -> exit 0
t=$(new_tree)
printf 'see %s\nand %s/\n' "$real" "$real" > "$t/a.md"
expect "existing directory reference passes" 0 "OK" "$t" a.md

# A period, ")", backtick or quote right after a reference -> still exit 0
t=$(new_tree)
printf 'Read %s/research.md. Or (%s/research.md), `%s/`, "%s".\n' "$real" "$real" "$real" "$real" > "$t/a.md"
expect "trailing punctuation is not part of the reference" 0 "OK" "$t" a.md

# Placeholders with no three-digit number -> not counted at all ("OK: 0")
t=$(new_tree)
printf 'Write it in specs/NNN-<slug>/ or /specs/[###-feature-name]/spec.md\n' > "$t/a.md"
expect "placeholders are not references" 0 "OK: 0" "$t" a.md

# One existing and one missing reference -> exit 1, and only one is reported
t=$(new_tree)
printf '%s/research.md\n%s/plan.md\n' "$real" "$missing" > "$t/a.md"
expect "only the missing one is reported" 1 "FAIL: 1 missing" "$t" a.md

# A listed path with no file behind it -> skipped, exit 0
t=$(new_tree)
expect "listed path that is not a regular file is skipped" 0 "OK" "$t" no-such-file

# ROOT does not exist -> exit 2 (usage error)
expect "missing root is a usage error" 2 "" "/nonexistent-root-$$"

# The test fails if any case failed.
if ((failures > 0)); then
  echo "$failures failing case(s)" >&2
  exit 1
fi
