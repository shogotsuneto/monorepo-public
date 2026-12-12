#!/usr/bin/env bash
# Starts Claude Code inside this worktree's agent container (run on the host).
#   tools/agent/claude.sh                    # opens where you are (run in projects/foo → projects/foo)
#   tools/agent/claude.sh -C projects/foo    # opens the given directory (relative to the repository root)
#   tools/agent/claude.sh -C . -- -c         # arguments after -- go to claude (here: resume the last conversation)
exec bash "$(dirname "$0")/run.sh" claude "$@"
