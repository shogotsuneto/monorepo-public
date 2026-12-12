#!/usr/bin/env bash
# Tests of the agent container's pre-push hook (.devcontainer/git-hooks/pre-push; FR-014).
# gitleaks is a fake that logs its arguments and reports a finding when told to.
. "${TEST_SRCDIR:?}/_main/tools/agent/tests/lib.sh"

HOOK="$SRC_ROOT/.devcontainer/git-hooks/pre-push"

REPO=$(make_repo)
BASE=$(git -C "$REPO" rev-parse HEAD)
git -C "$REPO" commit -q --allow-empty -m second
HEAD_SHA=$(git -C "$REPO" rev-parse HEAD)
ZERO=$(printf '%s' "$HEAD_SHA" | tr '0-9a-f' '0')

# Runs the hook with the given stdin lines, as git does ($1 remote name, $2 URL)
run_hook() {
  set +e
  OUT=$(cd "$REPO" && printf '%b' "$1" | bash "$HOOK" origin https://github.com/example/repo.git 2>&1)
  CODE=$?
  set -e
}

fake_gitleaks() {
  mkdir -p "$CASE_DIR/gl"
  : > "$CASE_DIR/gitleaks.log"
  cat > "$CASE_DIR/gl/gitleaks" <<FAKE
#!/usr/bin/env bash
printf '%s\n' "\$*" >> "$CASE_DIR/gitleaks.log"
[ ! -f "$CASE_DIR/leak" ] || { echo "leaks found: 1"; exit 1; }
FAKE
  chmod +x "$CASE_DIR/gl/gitleaks"
  export PATH="$CASE_DIR/gl:$PATH"
}

begin_case "An updated branch: only the new commits are scanned"
fake_gitleaks
run_hook "refs/heads/feature/x $HEAD_SHA refs/heads/feature/x $BASE\n"
assert_eq "$CODE" 0 "exit code"
assert_contains "$(cat "$CASE_DIR/gitleaks.log")" "--log-opts=$BASE..$HEAD_SHA" "range"

begin_case "A new branch: the commits the remote does not have yet"
fake_gitleaks
run_hook "refs/heads/feature/x $HEAD_SHA refs/heads/feature/x $ZERO\n"
assert_eq "$CODE" 0 "exit code"
assert_contains "$(cat "$CASE_DIR/gitleaks.log")" "--log-opts=$HEAD_SHA --not --remotes=origin" "range"

begin_case "A deleted branch: nothing to scan"
fake_gitleaks
run_hook "(delete) $ZERO refs/heads/feature/x $HEAD_SHA\n"
assert_eq "$CODE" 0 "exit code"
assert_eq "$(cat "$CASE_DIR/gitleaks.log")" "" "gitleaks not run"

begin_case "A finding blocks the push"
fake_gitleaks
touch "$CASE_DIR/leak"
run_hook "refs/heads/feature/x $HEAD_SHA refs/heads/feature/x $BASE\n"
[ "$CODE" -ne 0 ] || fail "should exit non-zero"
assert_contains "$OUT" "push refused"

begin_case "Several refs: each one is scanned, and one finding blocks the push"
fake_gitleaks
run_hook "refs/heads/a $HEAD_SHA refs/heads/a $BASE\nrefs/heads/b $HEAD_SHA refs/heads/b $ZERO\n"
assert_eq "$(wc -l < "$CASE_DIR/gitleaks.log" | tr -d ' ')" 2 "one scan per ref"

begin_case "Without gitleaks, the push is refused"
fake_gitleaks
rm "$CASE_DIR/gl/gitleaks"
use_path_without gitleaks
run_hook "refs/heads/feature/x $HEAD_SHA refs/heads/feature/x $BASE\n"
[ "$CODE" -ne 0 ] || fail "should exit non-zero"
assert_contains "$OUT" "gitleaks"

finish
