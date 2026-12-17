#!/usr/bin/env bash
# Shared helpers for the tools/agent tests (sourced by each sh_test).
# - Replaces docker and devcontainer with fakes that log their arguments and answer through a
#   handler the test writes (CI and the agent container have no Docker).
# - Builds throwaway repositories and worktrees with real git.
# - Assertions.
set -euo pipefail

: "${TEST_TMPDIR:=$(mktemp -d)}"
BASE_PATH=$PATH
export HOME="$TEST_TMPDIR/home"
mkdir -p "$HOME"
export GIT_CONFIG_NOSYSTEM=1
export GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@example.com
export GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@example.com

# Runfiles of the repository root and of the scripts under test
SRC_ROOT="${TEST_SRCDIR:?}/_main"
AGENT_SRC_DIR="$SRC_ROOT/tools/agent"

_fail_count=0
_case_name=""

fail() {
  echo "FAIL [${_case_name}]: $*" >&2
  _fail_count=$((_fail_count + 1))
}

# Starts a test case: fresh fakes and logs
begin_case() {
  _case_name=$1
  export PATH="$BASE_PATH"
  CASE_DIR=$(mktemp -d "$TEST_TMPDIR/case.XXXXXX")
  FAKE_BIN="$CASE_DIR/bin"
  mkdir -p "$FAKE_BIN"
  : > "$CASE_DIR/docker.log"
  : > "$CASE_DIR/devcontainer.log"
  for cmd in docker devcontainer; do
    # The handler ($CASE_DIR/<cmd>.handler) defines fake_<cmd>. Without one the fake prints
    # nothing and exits 0.
    cat > "$FAKE_BIN/$cmd" <<FAKE
#!/usr/bin/env bash
# Log the arguments on one line (newlines become spaces)
printf '%s ' "\$@" | tr '\n' ' ' >> "$CASE_DIR/$cmd.log"
echo >> "$CASE_DIR/$cmd.log"
if [ -f "$CASE_DIR/$cmd.handler" ]; then
  . "$CASE_DIR/$cmd.handler"
  fake_$cmd "\$@"
fi
FAKE
    chmod +x "$FAKE_BIN/$cmd"
  done
  export PATH="$FAKE_BIN:$BASE_PATH"
}

# Sets how a fake behaves; the handler's body comes on stdin:
#   set_handler docker <<'END'
#   fake_docker() { case "$1" in ps) echo abc ;; esac; }
#   END
set_handler() {
  cat > "$CASE_DIR/$1.handler"
}

# Makes PATH hold only basic commands plus the fakes, without the one named
use_path_without() {
  local missing=$1 dir="$CASE_DIR/minbin" cmd path
  mkdir -p "$dir"
  for cmd in bash sh git dirname basename cat sed grep awk tr sort mktemp rm cut head tail wc env readlink ls mkdir printf date; do
    path=$(command -v "$cmd" 2>/dev/null || true)
    case "$path" in /*) ln -sf "$path" "$dir/$cmd" ;; esac
  done
  for cmd in docker devcontainer; do
    [ "$cmd" = "$missing" ] || ln -sf "$FAKE_BIN/$cmd" "$dir/$cmd"
  done
  export PATH="$dir"
}

# Creates a repository with a copy of the tools/agent scripts, committed. Prints its path.
make_repo() {
  local repo f
  repo=$(mktemp -d "$TEST_TMPDIR/repo.XXXXXX")
  repo=$(cd "$repo" && pwd -P)
  git -C "$repo" init -q -b main
  mkdir -p "$repo/tools/agent"
  for f in run.sh claude.sh codex.sh prune.sh; do
    [ -e "$AGENT_SRC_DIR/$f" ] && cp -L "$AGENT_SRC_DIR/$f" "$repo/tools/agent/$f"
  done
  git -C "$repo" add -A
  git -C "$repo" commit -q --allow-empty -m init
  echo "$repo"
}

# Adds a worktree and prints its path ($3 = detach for a detached HEAD)
add_worktree() {
  local repo=$1 name=$2 mode=${3:-branch} path
  path="$(dirname "$repo")/$(basename "$repo")-$name"
  if [ "$mode" = detach ]; then
    git -C "$repo" worktree add -q --detach "$path" >/dev/null 2>&1
  else
    git -C "$repo" worktree add -q -b "$name" "$path" >/dev/null 2>&1
  fi
  echo "$path"
}

assert_eq() {
  [ "$1" = "$2" ] || fail "${3:-values differ}: expected '$2', got '$1'"
}

assert_contains() {
  case "$1" in *"$2"*) ;; *) fail "${3:-missing}: no '$2' in:
$1" ;; esac
}

assert_not_contains() {
  case "$1" in *"$2"*) fail "${3:-unexpected}: '$2' found in:
$1" ;; esac
}

# The fakes' call logs
calls() {
  cat "$CASE_DIR/$1.log"
}

assert_called() {
  grep -qF -- "$2" "$CASE_DIR/$1.log" || fail "${3:-not called}: $1 $2. Log:
$(calls "$1")"
}

assert_not_called() {
  if grep -qF -- "$2" "$CASE_DIR/$1.log"; then
    fail "${3:-called}: $1 $2. Log:
$(calls "$1")"
  fi
}

finish() {
  if [ "$_fail_count" -gt 0 ]; then
    echo "$_fail_count failure(s)" >&2
    exit 1
  fi
  echo "OK"
}
