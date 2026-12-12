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

exec devcontainer exec --workspace-folder "$FOLDER" --remote-env "AGENT_BRANCH=$BRANCH" bash -c '
  agent=$1
  shift
  if [ ! -d "$WORKSPACE_DIR/.git" ] && [ "$1" != . ]; then
    echo "The container'"'"'s work tree has not been cloned yet. Run tools/agent/$agent.sh at the repository root and ask for setup" >&2
    exit 1
  fi
  cd "$WORKSPACE_DIR/$1" 2>/dev/null || { echo "$1 does not exist in the container'"'"'s work tree (it may be on another branch)" >&2; exit 1; }
  shift
  case "$agent" in
    claude) exec claude --permission-mode auto "$@" ;;
    codex) exec codex "$@" ;;
  esac
' _ "$AGENT" "${DIR:-.}" "$@"
