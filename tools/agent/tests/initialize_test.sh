#!/usr/bin/env bash
# Checks .devcontainer/initialize.sh, the devcontainer initializeCommand that runs on the host,
# in throwaway repositories (specs/018-host-share-folder: FR-001, FR-002). Docker is not needed:
# the script only prepares files in the worktree.
. "${TEST_SRCDIR:?}/_main/tools/agent/tests/lib.sh"

SHARE=.devcontainer/.share

# Copies initialize.sh into the repository or worktree $1 and runs it there
run_initialize() {
  mkdir -p "$1/.devcontainer"
  cp -L "$SRC_ROOT/.devcontainer/initialize.sh" "$1/.devcontainer/initialize.sh"
  chmod +x "$1/.devcontainer/initialize.sh"
  (cd "$1" && .devcontainer/initialize.sh) >/dev/null 2>&1 || fail "initialize.sh failed in $1"
}

begin_case "A fresh repository gets both shared folders"
REPO=$(make_repo)
run_initialize "$REPO"
[ -d "$REPO/$SHARE/host-to-container" ] || fail "host-to-container not created"
[ -d "$REPO/$SHARE/container-to-host" ] || fail "container-to-host not created"

begin_case "Files already in the folders are kept, and a second run succeeds"
REPO=$(make_repo)
run_initialize "$REPO"
echo "from the host" > "$REPO/$SHARE/host-to-container/check.log"
echo "from the container" > "$REPO/$SHARE/container-to-host/ci.patch"
run_initialize "$REPO"
assert_eq "$(cat "$REPO/$SHARE/host-to-container/check.log" 2>/dev/null)" "from the host" "host file kept"
assert_eq "$(cat "$REPO/$SHARE/container-to-host/ci.patch" 2>/dev/null)" "from the container" "agent file kept"

begin_case "A linked worktree gets its own folders"
REPO=$(make_repo)
WT=$(add_worktree "$REPO" wt1)
run_initialize "$WT"
[ -d "$WT/$SHARE/host-to-container" ] || fail "host-to-container not created in the worktree"
[ -d "$WT/$SHARE/container-to-host" ] || fail "container-to-host not created in the worktree"
if [ -e "$REPO/$SHARE" ]; then fail "folders created in the main worktree instead"; fi

finish
