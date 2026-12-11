#!/usr/bin/env bash
# Tests check_spec_refs.sh against its contract
# (specs/001-decision-records/contracts/check-spec-refs.md) on fixture trees.
set -uo pipefail

checker=$1
failures=0

# The spec numbers are built at runtime so that this file holds no literal
# reference for the whole-tree check (spec_refs_check) to read.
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

# expect NAME WANT_EXIT WANT_STDOUT_SUBSTRING ROOT FILE...: run the checker on
# the given files of ROOT and compare.
expect() {
  local name=$1 want_exit=$2 want_out=$3 root=$4
  shift 4
  local out code
  out=$(printf '%s\n' "$@" | bash "$checker" "$root" 2>&1)
  code=$?
  if [[ $code -ne $want_exit ]]; then
    echo "FAIL [$name]: exit $code, want $want_exit; output:"$'\n'"$out" >&2
    failures=$((failures + 1))
  elif [[ -n "$want_out" && "$out" != *"$want_out"* ]]; then
    echo "FAIL [$name]: output lacks '$want_out'; output:"$'\n'"$out" >&2
    failures=$((failures + 1))
  else
    echo "ok   [$name]"
  fi
}

t=$(new_tree)
printf '# see %s/research.md\n' "$missing" > "$t/a.sh"
expect "missing file reference fails" 1 "a.sh: $missing/research.md" "$t" a.sh

t=$(new_tree)
printf 'see %s/research.md for why\n' "$real" > "$t/a.md"
expect "existing file reference passes" 0 "OK" "$t" a.md

t=$(new_tree)
printf 'see %s\nand %s/\n' "$real" "$real" > "$t/a.md"
expect "existing directory reference passes" 0 "OK" "$t" a.md

t=$(new_tree)
printf 'Read %s/research.md. Or (%s/research.md), `%s/`, "%s".\n' "$real" "$real" "$real" "$real" > "$t/a.md"
expect "trailing punctuation is not part of the reference" 0 "OK" "$t" a.md

t=$(new_tree)
printf 'Write it in specs/NNN-<slug>/ or /specs/[###-feature-name]/spec.md\n' > "$t/a.md"
expect "placeholders are not references" 0 "OK: 0" "$t" a.md

t=$(new_tree)
printf '%s/research.md\n%s/plan.md\n' "$real" "$missing" > "$t/a.md"
expect "only the missing one is reported" 1 "FAIL: 1 missing" "$t" a.md

t=$(new_tree)
expect "listed path that is not a regular file is skipped" 0 "OK" "$t" no-such-file

expect "missing root is a usage error" 2 "" "/nonexistent-root-$$"

if ((failures > 0)); then
  echo "$failures failing case(s)" >&2
  exit 1
fi
