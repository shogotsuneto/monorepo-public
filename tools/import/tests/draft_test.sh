#!/usr/bin/env bash
# Tests of the draft mode of tools/import/import.sh (--draft-rules) against
# specs/008-import-rule-drafts/contracts/import-cli.md and data-model.md. Throwaway repositories
# and the fake gitleaks of tests/lib.sh, whose "Secret" is the found value unless --redact is given.
. "${TEST_SRCDIR:?}/_main/tools/import/tests/lib.sh"

finish
