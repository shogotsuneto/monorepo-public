#!/usr/bin/env bash
# Tests of tools/agent/run.sh through claude.sh and codex.sh: specs/003-agent-environment/contracts/launch.md,
# and for claude.sh's options specs/011-worktree-conversations/contracts/claude-launch.md
. "${TEST_SRCDIR:?}/_main/tools/agent/tests/lib.sh"

REPO=$(make_repo)
WT=$(add_worktree "$REPO" wt-a)
WT_DETACHED=$(add_worktree "$REPO" wt-b detach)

# docker ps -a answers with "state<TAB>label" lines (the argument goes through printf %b)
docker_ps_returns() {
  printf 'fake_docker() {\n  case "$1" in\n    ps) printf %%b %q ;;\n  esac\n}\n' "$1" | set_handler docker
}

# devcontainer exec runs the in-container part of run.sh here: WORKSPACE_DIR is a local directory
# standing in for the container's clone, HOME one for the container's home, and claude/codex are fakes
# that log their directory and arguments (claude: one [argument] each, and --settings to settings.json)
fake_container_exec() {
  CONTAINER_WS="$CASE_DIR/ws"
  CONTAINER_HOME="$CASE_DIR/home"
  RECORD="$CONTAINER_HOME/.cache/claude-conversations.tsv"
  mkdir -p "$CONTAINER_WS" "$CONTAINER_HOME/.cache" "$CASE_DIR/agentbin"
  printf '#!/usr/bin/env bash\necho "codex $PWD $*" >> "%s/agent.log"\n' "$CASE_DIR" > "$CASE_DIR/agentbin/codex"
  cat > "$CASE_DIR/agentbin/claude" <<FAKE
#!/usr/bin/env bash
out="claude \$PWD"
while [ \$# -gt 0 ]; do
  if [ "\$1" = --settings ]; then
    printf '%s' "\$2" > "$CASE_DIR/settings.json"
    shift 2
    continue
  fi
  out="\$out [\$1]"
  shift
done
echo "\$out" >> "$CASE_DIR/agent.log"
FAKE
  chmod +x "$CASE_DIR/agentbin/claude" "$CASE_DIR/agentbin/codex"
  : > "$CASE_DIR/agent.log"
  cat <<HANDLER | set_handler devcontainer
fake_devcontainer() {
  case "\$1" in
    exec)
      while [ \$# -gt 0 ] && [ "\$1" != bash ]; do shift; done
      HOME="$CONTAINER_HOME" WORKSPACE_DIR="$CONTAINER_WS" PATH="$CASE_DIR/agentbin:\$PATH" "\$@" ;;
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
run_claude "$WT" -C apps/web -- --model opus
assert_called devcontainer "_ claude apps/web new "
assert_called devcontainer " --model opus"

begin_case "Options are taken in any order (FR-001)"
docker_ps_returns "running\t$WT\n"
run_claude "$WT" -n review -C apps/web -- --model opus
assert_called devcontainer "_ claude apps/web new review --model opus"
run_claude "$WT" -C apps/web -r review
assert_called devcontainer "_ claude apps/web list review"
run_claude "$WT" -r -C docs
assert_called devcontainer "_ claude docs list "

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
run_claude "$WT" -C apps/web -n "my review" -- --model "a b"
assert_eq "$CODE" 0 "exit code"
assert_eq "$(cat "$CASE_DIR/agent.log")" "claude $CONTAINER_WS/apps/web [--permission-mode] [auto] [--name] [my review] [--model] [a b]" "agent call"

begin_case "In the container: -r opens the list, or the conversation with that name"
docker_ps_returns "running\t$WT\n"
fake_container_exec
mkdir -p "$CONTAINER_WS/.git"
run_claude "$WT" -r
run_claude "$WT" -r "my review"
assert_eq "$(cat "$CASE_DIR/agent.log")" "claude $CONTAINER_WS [--permission-mode] [auto] [--resume]
claude $CONTAINER_WS [--permission-mode] [auto] [--resume] [my review]" "agent calls"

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

# --- Names (specs/011-worktree-conversations, FR-005) ---

# The name of the new conversation the fake claude was last started with
last_name() {
  tail -n 1 "$CASE_DIR/agent.log" | sed -n 's/.*\[--name\] \[\([^]]*\)\].*/\1/p'
}

assert_default_name() {
  local name
  name=$(last_name)
  printf '%s\n' "$name" | grep -qE "^$(basename "$WT") [0-9]{2}-[0-9]{2} [0-9]{2}:[0-9]{2}\$" \
    || fail "$1: not the worktree's name and the time: '$name'"
}

begin_case "A new conversation is named after the worktree and the start time"
docker_ps_returns "running\t$WT\n"
fake_container_exec
mkdir -p "$CONTAINER_WS/.git" "$CONTAINER_WS/apps/web"
run_claude "$WT"
assert_default_name "at the root"
(cd "$WT/apps/web" && bash "$WT/tools/agent/claude.sh") 2>"$CASE_DIR/stderr" || fail "exit code in a subdirectory"
assert_default_name "in a subdirectory"
(cd "$OUTSIDE" && bash "$WT/tools/agent/claude.sh") 2>"$CASE_DIR/stderr" || fail "exit code outside the repository"
assert_default_name "outside the repository"

# --- The last-conversation record (specs/011-worktree-conversations/data-model.md) ---

# Runs the hooks the last launch gave to claude, as Claude Code would: event, source, ID
run_hooks() {
  local event=$1 source=$2 id=$3 command
  jq -r --arg e "$event" --arg s "$source" \
    '.hooks[$e][]? | select(.matcher == null or .matcher == "" or .matcher == $s) | .hooks[].command | @base64' \
    "$CASE_DIR/settings.json" | while IFS= read -r command; do
    jq -n --arg e "$event" --arg s "$source" --arg i "$id" --arg t "$CASE_DIR/transcripts/$id.jsonl" \
      '{session_id: $i, transcript_path: $t, cwd: "/elsewhere", hook_event_name: $e, source: $s}' \
      | HOME="$CONTAINER_HOME" sh -c "$(printf '%s' "$command" | base64 -d)" || echo "exit $?"
  done
}

# Adds a line to the record, with its transcript: ID, directory
add_record() {
  mkdir -p "$CASE_DIR/transcripts"
  : > "$CASE_DIR/transcripts/$1.jsonl"
  printf '%s\t%s\t%s\n' "$1" "$2" "$CASE_DIR/transcripts/$1.jsonl" >> "$RECORD"
}

recorded() {
  cut -f1,2 "$RECORD" 2>/dev/null | tr '\t\n' ': '
}

begin_case "The hook records a resumed conversation, and a new one at its first message (FR-006)"
docker_ps_returns "running\t$WT\n"
fake_container_exec
mkdir -p "$CONTAINER_WS/.git" "$CONTAINER_WS/apps/web"
run_claude "$WT"
OUT=$(run_hooks SessionStart startup id-1)
assert_eq "$(recorded)" "" "opened, nothing said"
OUT="$OUT$(run_hooks UserPromptSubmit "" id-1)"
assert_eq "$(recorded)" "id-1:. " "first message"
OUT="$OUT$(run_hooks UserPromptSubmit "" id-1)"
assert_eq "$(recorded)" "id-1:. " "second message"
OUT="$OUT$(run_hooks SessionStart clear id-2)"
assert_eq "$(recorded)" "id-1:. " "cleared, nothing said"
OUT="$OUT$(run_hooks UserPromptSubmit "" id-2)"
OUT="$OUT$(run_hooks SessionStart resume id-1)"
OUT="$OUT$(run_hooks UserPromptSubmit "" id-1)"
assert_eq "$(recorded)" "id-1:. id-2:. id-1:. " "after /clear and /resume"
assert_eq "$OUT" "" "output and failures of the hooks"
assert_eq "$(cut -f3 "$RECORD" | head -n 1)" "$CASE_DIR/transcripts/id-1.jsonl" "transcript"

begin_case "The hook records the directory the agent was opened in"
docker_ps_returns "running\t$WT\n"
fake_container_exec
mkdir -p "$CONTAINER_WS/.git" "$CONTAINER_WS/apps/web" "$CONTAINER_WS/it's here"
(cd "$WT/apps/web" && bash "$WT/tools/agent/claude.sh") 2>"$CASE_DIR/stderr" || fail "exit code"
run_hooks UserPromptSubmit "" id-1
run_claude "$WT" -C ./apps/web/ -r
run_hooks SessionStart resume id-2
run_claude "$WT" -C "it's here"
run_hooks UserPromptSubmit "" id-3
assert_eq "$(recorded)" "id-1:apps/web id-2:apps/web id-3:it's here " "directories"

begin_case "The hook stays silent and succeeds when it cannot write"
docker_ps_returns "running\t$WT\n"
fake_container_exec
run_claude "$WT"
rm -r "$CONTAINER_HOME/.cache"
assert_eq "$(run_hooks UserPromptSubmit "" id-1 2>&1)" "" "first message"
assert_eq "$(run_hooks SessionStart resume id-1 2>&1)" "" "resumed"

# --- -c (specs/011-worktree-conversations, FR-007) ---

begin_case "-c opens the conversation last opened in this worktree, in its directory"
docker_ps_returns "running\t$WT\n"
fake_container_exec
mkdir -p "$CONTAINER_WS/.git" "$CONTAINER_WS/apps/web" "$WT/only-on-host"
add_record id-1 .
add_record id-2 apps/web
run_claude "$WT" -c
assert_eq "$CODE" 0 "exit code"
(cd "$WT/only-on-host" && bash "$WT/tools/agent/claude.sh" -c -- --model opus) 2>"$CASE_DIR/stderr" || fail "from a directory missing in the clone"
add_record id-1 .
run_claude "$WT" -c
assert_eq "$(cat "$CASE_DIR/agent.log")" "claude $CONTAINER_WS/apps/web [--permission-mode] [auto] [--resume] [id-2]
claude $CONTAINER_WS/apps/web [--permission-mode] [auto] [--resume] [id-2] [--model] [opus]
claude $CONTAINER_WS [--permission-mode] [auto] [--resume] [id-1]" "agent calls"

begin_case "-c with -C opens the last one of that directory"
docker_ps_returns "running\t$WT\n"
fake_container_exec
mkdir -p "$CONTAINER_WS/.git" "$CONTAINER_WS/apps/web"
add_record id-1 .
add_record id-2 apps/web
add_record id-3 .
run_claude "$WT" -c -C apps/web/
run_claude "$WT" -C . -c
assert_eq "$(cat "$CASE_DIR/agent.log")" "claude $CONTAINER_WS/apps/web [--permission-mode] [auto] [--resume] [id-2]
claude $CONTAINER_WS [--permission-mode] [auto] [--resume] [id-3]" "agent calls"

begin_case "-c with nothing to return to points to -r and opens nothing"
docker_ps_returns "running\t$WT\n"
fake_container_exec
mkdir -p "$CONTAINER_WS/.git" "$CONTAINER_WS/apps/web"
run_claude "$WT" -c
assert_eq "$CODE" 1 "exit code without a record"
assert_contains "$ERR" "claude.sh -r" "without a record"
add_record id-1 .
run_claude "$WT" -C apps/web -c
assert_eq "$CODE" 1 "exit code without a record for the directory"
assert_contains "$ERR" "apps/web" "without a record for the directory"
assert_contains "$ERR" "claude.sh -r" "without a record for the directory"
add_record id-2 .
rm "$CASE_DIR/transcripts/id-2.jsonl"
run_claude "$WT" -c
assert_eq "$CODE" 1 "exit code when the conversation is gone"
assert_contains "$ERR" "no longer exists" "conversation gone"
assert_contains "$ERR" "claude.sh -r" "conversation gone"
assert_eq "$(cat "$CASE_DIR/agent.log")" "" "agent not started"

begin_case "-c keeps to its own worktree when two alternate (SC-001)"
docker_ps_returns "running\t$WT\nrunning\t$WT_DETACHED\n"
fake_container_exec
mkdir -p "$CONTAINER_WS/.git"
EXPECTED=
for i in 1 2 3 4 5 6 7 8 9 10; do
  for w in a b; do
    # Each worktree's container has a home of its own
    CONTAINER_HOME="$CASE_DIR/home-$w"
    RECORD="$CONTAINER_HOME/.cache/claude-conversations.tsv"
    mkdir -p "$CONTAINER_HOME/.cache"
    sed "s|HOME=\"[^\"]*\"|HOME=\"$CONTAINER_HOME\"|" "$CASE_DIR/devcontainer.handler" > "$CASE_DIR/handler-$w"
    cp "$CASE_DIR/handler-$w" "$CASE_DIR/devcontainer.handler"
    run_claude "$WT"
    run_hooks UserPromptSubmit "" "id-$w-$i"
    mkdir -p "$CASE_DIR/transcripts"
    : > "$CASE_DIR/transcripts/id-$w-$i.jsonl"
  done
  cp "$CASE_DIR/handler-a" "$CASE_DIR/devcontainer.handler"
  run_claude "$WT" -c
  EXPECTED="${EXPECTED}id-a-$i "
done
assert_eq "$(sed -n 's/.*\[--resume\] \[\(.*\)\]/\1/p' "$CASE_DIR/agent.log" | tr '\n' ' ')" "$EXPECTED" "conversations opened"

# --- Usage and errors on the host (specs/011-worktree-conversations/contracts/claude-launch.md) ---

begin_case "-h prints the top of the script and needs no Docker (FR-002)"
use_path_without docker
run_claude "$WT" -h
assert_eq "$CODE" 0 "exit code"
for form in "claude.sh  " "claude.sh -c" "claude.sh -r [name]" "claude.sh -n <name>" "claude.sh -C <dir>" "claude.sh -h" "-- <args>"; do
  assert_contains "$OUT" "$form" "usage"
done
while IFS= read -r line; do
  grep -qxF -- "#${line:+ $line}" "$WT/tools/agent/claude.sh" || fail "not a comment line of the script: $line"
done <<< "$OUT"
assert_eq "$(calls devcontainer)" "" "devcontainer calls"

# Arguments are refused before any container is touched: text the message must have, arguments...
assert_refused() {
  local text=$1
  shift
  run_claude "$WT" "$@"
  assert_eq "$CODE" 2 "exit code of '$*'"
  assert_contains "$(printf '%s\n' "$ERR" | head -n 1)" "$text" "message for '$*'"
  assert_contains "$ERR" "claude.sh -n <name>" "usage for '$*'"
  assert_eq "$(calls docker)$(calls devcontainer)" "" "calls for '$*'"
}

begin_case "Wrong options are refused (FR-003, FR-004)"
assert_refused "--bogus" --bogus
assert_refused "--continue" --continue
assert_refused "stray" stray
assert_refused "extra" -r name extra
assert_refused "-n" -n
assert_refused "-n" -n -C apps/web
assert_refused "-C" -C
assert_refused "combined" -c -r
assert_refused "combined" -n x -c
assert_refused "combined" -c -c
assert_refused "claude.sh -c" -- -c
assert_refused "claude.sh -c" -- --model opus --continue
assert_refused "claude.sh -r" -- -r
assert_refused "claude.sh -r" -- --resume some-id
assert_refused "claude.sh -r" -- --resume=some-id

finish
