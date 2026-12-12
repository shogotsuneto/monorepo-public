#!/usr/bin/env bash
# Checks that the scripts run on the host stay compatible with macOS's bash 3.2 (FR-019):
# - no bash 4 features (associative arrays, mapfile/readarray, ${var,,} / ${var^^} case changes);
# - no non-ASCII character right after an unbraced variable: in a UTF-8 locale bash 3.2 reads it as
#   part of the name, which fails under set -u. Write ${VAR} instead.
. "${TEST_SRCDIR:?}/_main/tools/agent/tests/lib.sh"

SCRIPTS="$AGENT_SRC_DIR/run.sh $AGENT_SRC_DIR/claude.sh $AGENT_SRC_DIR/codex.sh $AGENT_SRC_DIR/prune.sh $SRC_ROOT/.devcontainer/initialize.sh"

begin_case "No bash 4 features in the host scripts"
for f in $SCRIPTS; do
  hits=$(grep -nE 'declare -A|local -A|typeset -A|\bmapfile\b|\breadarray\b|\$\{[A-Za-z_][A-Za-z0-9_]*(,,|\^\^)' "$f" | grep -v '^[0-9]*:[[:space:]]*#' || true)
  [ -z "$hits" ] || fail "$(basename "$f") uses bash 4 syntax:
$hits"
done

begin_case "No non-ASCII character right after an unbraced variable"
for f in $SCRIPTS "$AGENT_SRC_DIR"/tests/*.sh; do
  # In the C locale, non-ASCII bytes are neither [:print:] nor [:space:]
  hits=$(LC_ALL=C grep -n '\$[A-Za-z_][A-Za-z0-9_]*[^[:print:][:space:]]' "$f" || true)
  [ -z "$hits" ] || fail "$(basename "$f"): brace the variable as \${...}:
$hits"
done

finish
