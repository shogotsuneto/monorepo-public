#!/usr/bin/env bash
# Checks that import.sh, which runs on the host, stays compatible with macOS's bash 3.2
# (specs/005-import-procedure/research.md R5), with the rules of tools/agent's portability test:
# - no bash 4 features (associative arrays, mapfile/readarray, ${var,,} / ${var^^} case changes);
# - no non-ASCII character right after an unbraced variable: in a UTF-8 locale bash 3.2 reads it as
#   part of the name, which fails under set -u. Write ${VAR} instead.
. "${TEST_SRCDIR:?}/_main/tools/import/tests/lib.sh"

begin_case "No bash 4 features in import.sh"
hits=$(grep -nE 'declare -A|local -A|typeset -A|\bmapfile\b|\breadarray\b|\$\{[A-Za-z_][A-Za-z0-9_]*(,,|\^\^)' "$IMPORT_SH" | grep -v '^[0-9]*:[[:space:]]*#' || true)
[ -z "$hits" ] || fail "import.sh uses bash 4 syntax:
$hits"

begin_case "No GNU-only options that BSD tools lack"
# sed -i without a suffix argument, readlink -f, date -d, stat -c: all differ on macOS
hits=$(grep -nE "sed -i( |$)|sed -i '|readlink -f|date -d|stat -c|\bgrep -P\b" "$IMPORT_SH" | grep -v '^[0-9]*:[[:space:]]*#' || true)
[ -z "$hits" ] || fail "import.sh uses GNU-only options:
$hits"

begin_case "No \$'...' inside a double-quoted \${...}"
# bash 3.2 does not expand $'\t' in "${var%$'\t'*}" (bash 4.3 and later do), so the pattern
# silently fails to match on macOS. Assign the character to a variable instead: "${var%"$tab"*}".
hits=$(grep -n "\"[^\"]*\\\${[^}\"]*\\$'" "$IMPORT_SH" | grep -v '^[0-9]*:[[:space:]]*#' || true)
[ -z "$hits" ] || fail "import.sh uses \$'...' inside a double-quoted \${...}:
$hits"

begin_case "No non-ASCII character right after an unbraced variable"
for f in "$IMPORT_SH" "$SRC_ROOT"/tools/import/tests/*.sh; do
  # In the C locale, non-ASCII bytes are neither [:print:] nor [:space:]
  hits=$(LC_ALL=C grep -n '\$[A-Za-z_][A-Za-z0-9_]*[^[:print:][:space:]]' "$f" || true)
  [ -z "$hits" ] || fail "$(basename "$f"): brace the variable as \${...}:
$hits"
done

finish
