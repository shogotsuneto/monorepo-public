#!/usr/bin/env bash
# Shared launch for claude.sh and codex.sh (specs/003-agent-environment/contracts/launch.md).
# Starts this worktree's container with devcontainer up if it is missing or stopped, then starts
# the agent inside it. devcontainer exec has no working-directory option, so the agent is started
# after a cd inside the container.
# Each git worktree (for example one made by Orca) gets its own container. The host worktree's
# branch goes in as AGENT_BRANCH (empty when detached); the agent's setup and branch rules use it
# (.devcontainer/agent-bootstrap.md).
# Works with macOS's bash 3.2: no associative arrays or mapfile.
set -euo pipefail

AGENT=$1
shift

ROOT=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
DIR=$(git rev-parse --show-prefix 2>/dev/null || true)   # empty (the root) when run outside the repository

if [ "${1:-}" = "-C" ]; then
  DIR=${2:?"-C needs a directory relative to the repository root"}
  shift 2
fi
[ "${1:-}" = "--" ] && shift

for cmd in docker devcontainer; do
  if ! command -v "$cmd" >/dev/null 2>&1; then
    echo "$cmd not found. It is needed to start the agent container (README \"Coding agents in containers\")" >&2
    exit 1
  fi
done

BRANCH=$(git -C "$ROOT" branch --show-current)

# Find this worktree's container. The label devcontainer.local_folder keeps the path given at
# creation, so compare with symlinks resolved (for example macOS's /var → /private/var). When found,
# keep using the label's path.
ROOT_REAL=$(cd "$ROOT" && pwd -P)
FOLDER=$ROOT
STATE=
while IFS=$'\t' read -r state label; do
  [ -n "$label" ] || continue
  real=$(cd "$label" 2>/dev/null && pwd -P) || continue
  [ "$real" = "$ROOT_REAL" ] || continue
  if [ -z "$STATE" ] || [ "$state" = running ]; then
    FOLDER=$label
    STATE=$state
  fi
done < <(docker ps -a --filter label=devcontainer.local_folder --format '{{.State}}	{{.Label "devcontainer.local_folder"}}' 2>/dev/null || true)

if [ "$STATE" != running ]; then
  echo "Starting the container (${FOLDER})" >&2
  if ! devcontainer up --workspace-folder "$FOLDER" >&2; then
    echo "Could not start the container. Check that Docker is running" >&2
    exit 1
  fi
fi

# What runs inside the container: agent, directory, then the agent's arguments. For claude these are the
# mode and value from claude.sh (new <name>, list [name], last any|dir), then arguments for claude.
IFS= read -r -d '' IN_CONTAINER <<'EOF' || true
agent=$1 dir=$2
shift 2
dir=${dir#./} dir=${dir%/}
[ -n "$dir" ] || dir=.
if [ ! -d "$WORKSPACE_DIR/.git" ] && [ "$dir" != . ]; then
  echo "The container's work tree has not been cloned yet. Run tools/agent/$agent.sh at the repository root and ask for setup" >&2
  exit 1
fi

open_dir() {
  cd "$WORKSPACE_DIR/$1" 2>/dev/null || { echo "$1 does not exist in the container's work tree (it may be on another branch)" >&2; exit 1; }
}

if [ "$agent" = codex ]; then
  open_dir "$dir"
  exec codex "$@"
fi

mode=$1 value=$2
shift 2

# Conversations opened in this container, the last one at the end: ID, directory, transcript
# (specs/011-worktree-conversations/data-model.md). ~/.cache belongs to this container, while
# ~/.claude and the conversations in it are shared by all.
record=$HOME/.cache/claude-conversations.tsv

case "$mode" in
  new) set -- --name "$value" "$@" ;;
  list) set -- --resume ${value:+"$value"} "$@" ;;
  last)
    id= where="this worktree"
    [ "$value" = any ] || where="$dir in this worktree"
    if [ -f "$record" ]; then
      while IFS=$'\t' read -r r_id r_dir r_transcript; do
        [ "$value" = any ] || [ "$r_dir" = "$dir" ] || continue
        id=$r_id last_dir=$r_dir transcript=$r_transcript
      done < "$record"
    fi
    if [ -z "$id" ]; then
      echo "No conversation is recorded for $where yet. Choose one with claude.sh -r" >&2
      exit 1
    fi
    if [ ! -f "$transcript" ]; then
      echo "The conversation last opened in $where no longer exists. Choose another with claude.sh -r" >&2
      exit 1
    fi
    dir=$last_dir
    set -- --resume "$id" "$@" ;;
esac
open_dir "$dir"

# The hook that keeps the record. It gets the directory, the record and when to write: always, or only
# for an ID not there yet. A new conversation is recorded at its first message: one in which nothing was
# said is not worth returning to, and Claude Code does not always keep it. Silent and successful whatever happens: output would enter the
# conversation, and a failure could block the message. (specs/011-worktree-conversations/research.md, R2)
IFS= read -r -d '' hook <<'HOOK' || true
{
  line=$(jq -r --arg dir "$1" '[.session_id, $dir, .transcript_path] | @tsv')
  [ -n "$line" ] || exit 0
  if [ "$3" = unseen ] && grep -qF -- "${line%%$'\t'*}" "$2"; then exit 0; fi
  printf '%s\n' "$line" >> "$2"
} >/dev/null 2>&1
exit 0
HOOK
settings=$(jq -nc --arg hook "$hook" --arg dir "$dir" --arg record "$record" '
  def run($when): [{type: "command", command: (["bash", "-c", $hook, "_", $dir, $record, $when] | @sh)}];
  {hooks: {
    SessionStart: [{matcher: "resume", hooks: run("always")}],
    UserPromptSubmit: [{hooks: run("unseen")}]
  }}')

exec claude --permission-mode auto --settings "$settings" "$@"
EOF

exec devcontainer exec --workspace-folder "$FOLDER" --remote-env "AGENT_BRANCH=$BRANCH" \
  bash -c "$IN_CONTAINER" _ "$AGENT" "${DIR:-.}" "$@"
