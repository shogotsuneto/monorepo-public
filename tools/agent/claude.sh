#!/usr/bin/env bash
# Starts Claude Code inside this worktree's agent container (run on the host).
#
#   claude.sh                  new conversation, named after the worktree and the start time
#   claude.sh -c               return to the conversation last opened in this worktree
#   claude.sh -r [name]        choose from the conversations of all worktrees, or open one by name
#   claude.sh -n <name>        new conversation with this name
#   claude.sh -C <dir>         open this directory (relative to the repository root; default: where
#                              you are). Works with the others; with -c: the last one opened there
#   claude.sh -h               this help
#   claude.sh ... -- <args>    pass anything else to claude as it is

# -h prints the comment above, up to the first empty line.
# The options become a mode and its value for run.sh, which does the rest inside the container.
# Why: specs/011-worktree-conversations/research.md
set -euo pipefail

usage() {
  sed -n '2,/^$/s/^# \{0,1\}//p' "$0"
}

refuse() {
  echo "claude.sh: $1" >&2
  echo >&2
  usage >&2
  exit 2
}

MODE=
VALUE=
DIR=

set_mode() {
  [ -z "$MODE" ] || refuse "-c, -r and -n cannot be combined"
  MODE=$1
}

# The value of option $1 is $2; another option there means the value was left out
need_value() {
  case "${2:-}" in ''|-*) refuse "$1 needs a value" ;; esac
}

while [ $# -gt 0 ]; do
  case "$1" in
    -h) usage; exit 0 ;;
    -c) set_mode last; shift ;;
    -r)
      set_mode list
      shift
      case "${1:-}" in ''|-*) ;; *) VALUE=$1; shift ;; esac ;;
    -n) need_value "$@"; set_mode new; VALUE=$2; shift 2 ;;
    -C) need_value "$@"; DIR=$2; shift 2 ;;
    --) shift; break ;;
    *) refuse "unknown argument: $1 (arguments for claude itself go after --)" ;;
  esac
done

# Claude Code's own -c knows no worktrees: all containers share its conversations
for arg in "$@"; do
  case "$arg" in
    -c|--continue) refuse "use claude.sh -c instead of $arg after --" ;;
    -r|--resume|--resume=*) refuse "use claude.sh -r instead of $arg after --" ;;
  esac
done

HERE=$(dirname "$0")
case "$MODE" in
  ''|new)
    MODE=new
    [ -n "$VALUE" ] || VALUE="$(basename "$(git -C "$HERE" rev-parse --show-toplevel)") $(date '+%m-%d %H:%M')" ;;
  last)
    # Without -C, any directory of the worktree will do, so where you are does not matter
    if [ -n "$DIR" ]; then VALUE=dir; else VALUE=any DIR=.; fi ;;
esac

if [ -n "$DIR" ]; then
  exec bash "$HERE/run.sh" claude -C "$DIR" -- "$MODE" "$VALUE" "$@"
fi
exec bash "$HERE/run.sh" claude -- "$MODE" "$VALUE" "$@"
