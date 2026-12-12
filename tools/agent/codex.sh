#!/usr/bin/env bash
# Starts Codex CLI inside this worktree's agent container (run on the host).
#   tools/agent/codex.sh -C . -- login --device-auth
#   tools/agent/codex.sh -C projects/foo
exec bash "$(dirname "$0")/run.sh" codex "$@"
