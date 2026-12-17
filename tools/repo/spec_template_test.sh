#!/usr/bin/env bash
# Checks that the project's spec template equals the one bundled with Spec Kit plus the section
# "Who Does What". The project's file replaces the bundled one entirely, so without this check a
# change that comes with a Spec Kit upgrade would be hidden.
# Why a copy and this check: specs/010-shared-picture/research.md (R4, R5).
set -euo pipefail

bundled=$1
override=$2
heading='## Who Does What'

count=$(grep -c "^$heading" "$override" || true)
if [[ "$count" != 1 ]]; then
  echo "FAIL: expected one section \"$heading\" in $override, found $count" >&2
  exit 1
fi

# The override without the section: from its heading up to the next "## " heading.
without_section() {
  awk -v heading="$heading" '
    /^## / { skip = (index($0, heading) == 1) }
    !skip
  ' "$override"
}

if ! diff -u --label "$bundled" --label "$override, without \"$heading\"" \
  "$bundled" <(without_section) >&2; then
  cat >&2 <<MESSAGE
FAIL: the two spec templates differ outside "$heading" (diff above).
After a Spec Kit upgrade, take the bundled template's changes into
  $override
and keep only "$heading" as the difference. Do not edit the bundled template.
MESSAGE
  exit 1
fi
echo "OK: the project's spec template is the bundled one plus \"$heading\""
