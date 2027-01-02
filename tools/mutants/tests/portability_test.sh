#!/usr/bin/env bash
# Checks that the mutation testing script and its tests stay compatible with macOS's bash 3.2: a
# person runs it on the host (specs/020-mutation-testing/research.md, R4). The same checks as
# tools/agent/tests/portability_test.sh:
# - no bash 4 features (associative arrays, mapfile/readarray, ${var,,} / ${var^^} case changes);
# - no non-ASCII character right after an unbraced variable: in a UTF-8 locale bash 3.2 reads it as
#   part of the name, which fails under set -u. Write ${VAR} instead.
. "${TEST_SRCDIR:?}/_main/tools/mutants/tests/lib.sh"

SCRIPTS="$MUTANTS_SRC_DIR/mutants.sh $MUTANTS_SRC_DIR/tests/lib.sh $MUTANTS_SRC_DIR/tests/mutants_test.sh $MUTANTS_SRC_DIR/tests/config_test.sh"

_case_name="No bash 4 features"
for f in $SCRIPTS; do
  [ -f "$f" ] || { fail "$f is missing"; continue; }
  hits=$(grep -nE 'declare -A|local -A|typeset -A|\bmapfile\b|\breadarray\b|\$\{[A-Za-z_][A-Za-z0-9_]*(,,|\^\^)' "$f" | grep -v '^[0-9]*:[[:space:]]*#' || true)
  [ -z "$hits" ] || fail "$(basename "$f") uses bash 4 syntax:
$hits"
done

_case_name="No non-ASCII character right after an unbraced variable"
for f in $SCRIPTS; do
  [ -f "$f" ] || continue
  # In the C locale, non-ASCII bytes are neither [:print:] nor [:space:]
  hits=$(LC_ALL=C grep -n '\$[A-Za-z_][A-Za-z0-9_]*[^[:print:][:space:]]' "$f" || true)
  [ -z "$hits" ] || fail "$(basename "$f"): brace the variable as \${...}:
$hits"
done

finish
