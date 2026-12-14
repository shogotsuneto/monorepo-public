#!/usr/bin/env bash
# Checks that import.sh and host_check.sh, which run on the host, stay compatible with macOS's
# bash 3.2 (specs/005-import-procedure/research.md R5), with the rules of tools/agent's portability
# test:
# - no bash 4 features (associative arrays, mapfile/readarray, ${var,,} / ${var^^} case changes);
# - no non-ASCII character right after an unbraced variable: in a UTF-8 locale bash 3.2 reads it as
#   part of the name, which fails under set -u. Write ${VAR} instead.
. "${TEST_SRCDIR:?}/_main/tools/import/tests/lib.sh"

HOST_SCRIPTS="$IMPORT_SH $SRC_ROOT/tools/import/host_check.sh"

for f in $HOST_SCRIPTS; do
  begin_case "No bash 4 features in $(basename "$f")"
  hits=$(grep -nE 'declare -A|local -A|typeset -A|\bmapfile\b|\breadarray\b|\$\{[A-Za-z_][A-Za-z0-9_]*(,,|\^\^)' "$f" | grep -v '^[0-9]*:[[:space:]]*#' || true)
  [ -z "$hits" ] || fail "$(basename "$f") uses bash 4 syntax:
$hits"

  begin_case "No GNU-only options that BSD tools lack in $(basename "$f")"
  # sed -i without a suffix argument, readlink -f, date -d, stat -c: all differ on macOS
  hits=$(grep -nE "sed -i( |$)|sed -i '|readlink -f|date -d|stat -c|\bgrep -P\b" "$f" | grep -v '^[0-9]*:[[:space:]]*#' || true)
  [ -z "$hits" ] || fail "$(basename "$f") uses GNU-only options:
$hits"
done

begin_case "No non-ASCII character right after an unbraced variable"
for f in $HOST_SCRIPTS "$SRC_ROOT"/tools/import/tests/*.sh; do
  # In the C locale, non-ASCII bytes are neither [:print:] nor [:space:]
  hits=$(LC_ALL=C grep -n '\$[A-Za-z_][A-Za-z0-9_]*[^[:print:][:space:]]' "$f" || true)
  [ -z "$hits" ] || fail "$(basename "$f"): brace the variable as \${...}:
$hits"
done

finish
