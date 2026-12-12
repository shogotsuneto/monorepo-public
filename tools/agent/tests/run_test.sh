#!/usr/bin/env bash
# Tests of tools/agent/run.sh through claude.sh and codex.sh (specs/003-agent-environment/contracts/launch.md).
. "${TEST_SRCDIR:?}/_main/tools/agent/tests/lib.sh"

REPO=$(make_repo)
WT=$(add_worktree "$REPO" wt-a)
WT_DETACHED=$(add_worktree "$REPO" wt-b detach)

# docker ps -a answers with "state<TAB>label" lines (the argument goes through printf %b)
docker_ps_returns() {
  printf 'fake_docker() {\n  case "$1" in\n    ps) printf %%b %q ;;\n  esac\n}\n' "$1" | set_handler docker
}

# devcontainer exec runs the in-container part of run.sh here: WORKSPACE_DIR is a local directory
# standing in for the container's clone, and claude/codex are fakes that log their directory and
# arguments
fake_container_exec() {
  CONTAINER_WS="$CASE_DIR/ws"
  mkdir -p "$CONTAINER_WS" "$CASE_DIR/agentbin"
  for agent in claude codex; do
    printf '#!/usr/bin/env bash\necho "%s $PWD $*" >> "%s/agent.log"\n' "$agent" "$CASE_DIR" > "$CASE_DIR/agentbin/$agent"
    chmod +x "$CASE_DIR/agentbin/$agent"
  done
  : > "$CASE_DIR/agent.log"
  cat <<HANDLER | set_handler devcontainer
fake_devcontainer() {
  case "\$1" in
    exec)
      while [ \$# -gt 0 ] && [ "\$1" != bash ]; do shift; done
      WORKSPACE_DIR="$CONTAINER_WS" PATH="$CASE_DIR/agentbin:\$PATH" "\$@" ;;
  esac
}
HANDLER
}

run_claude() {
  local dir=$1
  shift
  set +e
  OUT=$(cd "$dir" && bash "$dir/tools/agent/claude.sh" "$@" 2>"$CASE_DIR/stderr")
  CODE=$?
  set -e
  ERR=$(cat "$CASE_DIR/stderr")
}

subcommands() {
  calls devcontainer | cut -d' ' -f1 | tr '\n' ' '
}

begin_case "A running container is reused without devcontainer up (FR-001)"
docker_ps_returns "running\t$WT\n"
run_claude "$WT"
assert_eq "$CODE" 0 "exit code"
assert_not_called devcontainer "up "
assert_called devcontainer "exec --workspace-folder $WT "
assert_called docker "ps -a --filter label=devcontainer.local_folder"

begin_case "Without a container, devcontainer up runs before exec (FR-001)"
docker_ps_returns ""
run_claude "$WT"
assert_eq "$CODE" 0 "exit code"
assert_eq "$(subcommands)" "up exec " "call order"
assert_called devcontainer "up --workspace-folder $WT"
assert_contains "$ERR" "Starting the container"

begin_case "A stopped container is restarted with devcontainer up"
docker_ps_returns "exited\t$WT\n"
run_claude "$WT"
assert_eq "$(subcommands)" "up exec " "call order"

begin_case "If devcontainer up fails, the agent is not started"
docker_ps_returns ""
set_handler devcontainer <<'END'
fake_devcontainer() {
  case "$1" in
    up) echo "up failed: Cannot connect to the Docker daemon" >&2; return 1 ;;
  esac
}
END
run_claude "$WT"
[ "$CODE" -ne 0 ] || fail "should exit non-zero"
assert_not_called devcontainer "exec "
assert_contains "$ERR" "Could not start the container"
assert_contains "$ERR" "Cannot connect to the Docker daemon"

begin_case "Without docker, exits non-zero"
use_path_without docker
run_claude "$WT"
[ "$CODE" -ne 0 ] || fail "should exit non-zero"
assert_contains "$ERR" "docker"
assert_contains "$ERR" "README"
assert_not_called devcontainer "exec "

begin_case "Without devcontainer, exits non-zero"
use_path_without devcontainer
run_claude "$WT"
[ "$CODE" -ne 0 ] || fail "should exit non-zero"
assert_contains "$ERR" "devcontainer"

begin_case "The branch is passed as AGENT_BRANCH (FR-012)"
docker_ps_returns "running\t$WT\n"
run_claude "$WT"
assert_called devcontainer "--remote-env AGENT_BRANCH=wt-a bash"

begin_case "A detached worktree passes an empty AGENT_BRANCH (FR-012)"
docker_ps_returns "running\t$WT_DETACHED\n"
run_claude "$WT_DETACHED"
assert_called devcontainer "--remote-env AGENT_BRANCH= bash"

begin_case "-C picks the directory and arguments after -- go to the agent (FR-013)"
docker_ps_returns "running\t$WT\n"
run_claude "$WT" -C apps/web -- -c
assert_called devcontainer "_ claude apps/web -c"

begin_case "The host's current directory is used when -C is not given (FR-013)"
mkdir -p "$WT/apps/web"
docker_ps_returns "running\t$WT\n"
set +e
(cd "$WT/apps/web" && bash "$WT/tools/agent/claude.sh") 2>"$CASE_DIR/stderr"
set -e
assert_called devcontainer "_ claude apps/web/"

begin_case "A label with a symlinked path is the same container"
LINK="$TEST_TMPDIR/link-to-wt-a"
ln -sfn "$WT" "$LINK"
docker_ps_returns "exited\t$TEST_TMPDIR/no-such-dir\nrunning\t$LINK\n"
run_claude "$WT"
assert_not_called devcontainer "up "
assert_called devcontainer "exec --workspace-folder $LINK "

begin_case "Another worktree's container is not used"
docker_ps_returns "running\t$REPO\n"
run_claude "$WT"
assert_called devcontainer "up --workspace-folder $WT"

begin_case "Run from outside the repository, the agent opens at the root"
docker_ps_returns "running\t$WT\n"
OUTSIDE=$(mktemp -d "$TEST_TMPDIR/outside.XXXXXX")
set +e
(cd "$OUTSIDE" && bash "$WT/tools/agent/claude.sh") 2>"$CASE_DIR/stderr"
CODE=$?
set -e
assert_eq "$CODE" 0 "exit code"
assert_called devcontainer "_ claude ."

begin_case "codex.sh uses the same launch"
docker_ps_returns ""
set +e
(cd "$WT" && bash "$WT/tools/agent/codex.sh") 2>"$CASE_DIR/stderr"
set -e
assert_called devcontainer "up --workspace-folder $WT"
assert_called devcontainer "_ codex ."

# --- The part that runs inside the container ---

begin_case "In the container: Claude Code opens in auto mode in the chosen directory"
docker_ps_returns "running\t$WT\n"
fake_container_exec
mkdir -p "$CONTAINER_WS/.git" "$CONTAINER_WS/apps/web"
run_claude "$WT" -C apps/web -- -c
assert_eq "$CODE" 0 "exit code"
assert_eq "$(cat "$CASE_DIR/agent.log")" "claude $CONTAINER_WS/apps/web --permission-mode auto -c" "agent call"

begin_case "In the container: Codex opens with the arguments as given"
docker_ps_returns "running\t$WT\n"
fake_container_exec
mkdir -p "$CONTAINER_WS/.git"
set +e
(cd "$WT" && bash "$WT/tools/agent/codex.sh" -C . -- login --device-auth) 2>"$CASE_DIR/stderr"
set -e
assert_eq "$(cat "$CASE_DIR/agent.log")" "codex $CONTAINER_WS login --device-auth" "agent call"

begin_case "In the container: before setup, only the root can be opened"
docker_ps_returns "running\t$WT\n"
fake_container_exec
run_claude "$WT" -C apps/web
[ "$CODE" -ne 0 ] || fail "should exit non-zero"
assert_contains "$ERR" "not been cloned yet"
assert_eq "$(cat "$CASE_DIR/agent.log")" "" "agent not started"
run_claude "$WT"
assert_eq "$CODE" 0 "the root opens before setup"

begin_case "In the container: a directory missing from the clone is reported"
docker_ps_returns "running\t$WT\n"
fake_container_exec
mkdir -p "$CONTAINER_WS/.git"
run_claude "$WT" -C no/such/dir
[ "$CODE" -ne 0 ] || fail "should exit non-zero"
assert_contains "$ERR" "no/such/dir"
assert_contains "$ERR" "another branch"

finish
