#!/usr/bin/env bash
# The devcontainer initializeCommand: runs on the host before the container is created or started.
# - --env-file fails when the file is missing, so make sure .devcontainer/.env exists. A git
#   worktree (for example one made by Orca) has no copy of the ignored .env, so link it to the
#   main worktree's.
# - Link .devcontainer/.host-git to the repository's git data shared by all worktrees.
#   devcontainer.json mounts it read-only at /host-git, from where the container fetches the
#   host's local commits.
# - Create the folders shared with the container (.devcontainer/.share/, ignored by git), so the
#   bind mounts do not fail on a fresh worktree. Files already there are kept. README "Files by
#   hand".
set -euo pipefail

cd "$(dirname "$0")/.."
ENV_FILE=.devcontainer/.env
COMMON_DIR=$(git rev-parse --path-format=absolute --git-common-dir)
MAIN=$(dirname "$COMMON_DIR")

ln -sfn "$COMMON_DIR" .devcontainer/.host-git
mkdir -p .devcontainer/.share/host-to-container .devcontainer/.share/container-to-host

if [ ! -e "$ENV_FILE" ]; then
  if [ "$MAIN" != "$(pwd -P)" ] && [ -f "$MAIN/$ENV_FILE" ]; then
    ln -s "$MAIN/$ENV_FILE" "$ENV_FILE"
    echo "initialize: $ENV_FILE -> $MAIN/$ENV_FILE"
  else
    touch "$ENV_FILE"
  fi
fi
[ -L "$ENV_FILE" ] || chmod 600 "$ENV_FILE"
