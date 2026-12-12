#!/usr/bin/env bash
# Cleanup of the agent Dev Containers (run on the host).
#   tools/agent/prune.sh                    # removes containers of removed worktrees, with their own volumes; lists orphaned volumes
#   tools/agent/prune.sh --volumes          # also removes orphaned volumes (per-container volumes no container uses)
#   tools/agent/prune.sh --force            # removes even with uncommitted, unpushed or stashed work
#   tools/agent/prune.sh --worktree <path>  # removes only that worktree's container and volumes (the orca.yaml archive hook);
#                                           # exits non-zero when it kept them because of work (Orca then stops the removal)
#
# Work is checked without starting the container: a throwaway container from the same image mounts
# the work tree volume read-only and runs git with no network and no secrets. Shared volumes
# (shared-cache, claude, codex) are never removed.
# Spec: specs/003-agent-environment (contracts/prune.md, data-model.md)
set -euo pipefail
# Works with macOS's bash 3.2: no associative arrays or mapfile.

usage() {
  sed -n '2,6p' "$0" | sed 's/^# //' >&2
}

OPT_VOLUMES=false
OPT_FORCE=false
OPT_WORKTREE=
while [ $# -gt 0 ]; do
  case "$1" in
    --volumes) OPT_VOLUMES=true ;;
    --force) OPT_FORCE=true ;;
    --worktree)
      if [ $# -lt 2 ] || [ -z "$2" ]; then echo "--worktree needs the worktree's path" >&2; exit 1; fi
      OPT_WORKTREE=$2
      shift ;;
    -h|--help) usage; exit 0 ;;
    *) echo "unknown option: $1" >&2; usage; exit 1 ;;
  esac
  shift
done
if [ -n "$OPT_WORKTREE" ] && $OPT_VOLUMES; then
  echo "--worktree and --volumes cannot be combined" >&2
  exit 1
fi

if ! command -v docker >/dev/null 2>&1; then
  echo "docker not found" >&2
  exit 1
fi
if ! docker info --format '{{.ServerVersion}}' >/dev/null 2>&1; then
  echo "Cannot connect to Docker. Check that Docker is running" >&2
  exit 1
fi
if ! ROOT=$(git -C "$(dirname "$0")" rev-parse --show-toplevel 2>/dev/null); then
  echo "run the prune.sh inside a git repository" >&2
  exit 1
fi

# Distinct from the GitLab monorepo's monorepo-agent-* (specs/003-agent-environment/research.md R6)
PREFIX=monorepo-public-agent-
WORKSPACE_PREFIX=${PREFIX}workspace-
CACHE_PREFIX=${PREFIX}cache-

# Real paths of this repository's worktrees (one per line)
WORKTREES=$(git -C "$ROOT" worktree list --porcelain | sed -n 's/^worktree //p' | while IFS= read -r p; do
  (cd "$p" 2>/dev/null && pwd -P) || printf '%s\n' "$p"
done)

realpath_of() {
  (cd "$1" 2>/dev/null && pwd -P)
}

is_worktree() {
  printf '%s\n' "$WORKTREES" | grep -qxF -- "$1"
}

TARGET=
if [ -n "$OPT_WORKTREE" ]; then
  if ! TARGET=$(realpath_of "$OPT_WORKTREE") || ! is_worktree "$TARGET"; then
    echo "$OPT_WORKTREE is not a worktree of this repository. Nothing removed" >&2
    exit 1
  fi
fi

FOUND=false   # whether anything was reported (for "nothing to do")
FAILED=false
SKIPPED=false # whether something was kept because of work (non-zero exit with --worktree)
IMAGE_ANY=    # image to check orphaned volumes with (from an existing agent container)

say() {
  FOUND=true
  printf '%s\n' "$*"
}

# Checks a work tree volume. Sets CHECK_STATE (clean / dirty / unknown) and CHECK_WORK (what work is left).
# "Unpushed" means not on origin (GitHub): commits that only the host copy has still count.
check_workspace() {
  local volume=$1 image=$2 out code line
  CHECK_STATE=unknown
  CHECK_WORK=
  if [ -z "$image" ]; then
    CHECK_WORK="cannot check (no image to check with)"
    return
  fi
  set +e
  out=$(docker run --rm --network none --user dev --entrypoint sh \
    -e GIT_OPTIONAL_LOCKS=0 \
    --mount "type=volume,src=$volume,dst=/w,readonly" \
    "$image" -c '
      cd /w || exit 3
      [ -d .git ] || { echo CLEAN; exit 0; }
      s=$(git status --porcelain) || exit 3
      u=$(git log --branches --not --remotes=origin --oneline) || exit 3
      t=$(git stash list) || exit 3
      [ -z "$s" ] || echo UNCOMMITTED
      [ -z "$u" ] || echo UNPUSHED
      [ -z "$t" ] || echo STASH
      echo DONE
    ' </dev/null 2>&1)
  code=$?
  set -e
  if [ "$code" -ne 0 ]; then
    CHECK_WORK="cannot check ($(printf '%s' "$out" | tail -1))"
    return
  fi
  if printf '%s\n' "$out" | grep -qx CLEAN; then
    CHECK_STATE=clean
    return
  fi
  if ! printf '%s\n' "$out" | grep -qx DONE; then
    CHECK_WORK="cannot check (unexpected git output)"
    return
  fi
  CHECK_STATE=clean
  while IFS= read -r line; do
    case "$line" in
      UNCOMMITTED) CHECK_WORK="${CHECK_WORK:+${CHECK_WORK}, }uncommitted changes" ;;
      UNPUSHED) CHECK_WORK="${CHECK_WORK:+${CHECK_WORK}, }commits not on GitHub" ;;
      STASH) CHECK_WORK="${CHECK_WORK:+${CHECK_WORK}, }stash" ;;
    esac
  done <<< "$out"
  [ -z "$CHECK_WORK" ] || CHECK_STATE=dirty
}

# Decides from the check and --force whether to remove, and reports a skip. Returns 0 to remove.
decide() {
  local what=$1
  case "$CHECK_STATE" in
    clean) return 0 ;;
    dirty)
      if $OPT_FORCE; then
        FORCED_NOTE="lost: $CHECK_WORK"
        return 0
      fi ;;
    *)
      if $OPT_FORCE; then
        FORCED_NOTE="removed although $CHECK_WORK"
        return 0
      fi ;;
  esac
  say "skipped: $what: ${CHECK_WORK} (--force to remove)"
  SKIPPED=true
  return 1
}

remove_container() {
  local id=$1 what=$2 vols=$3 label
  if ! docker rm -f "$id" >/dev/null; then
    say "failed: could not remove $what"
    FAILED=true
    return
  fi
  # shellcheck disable=SC2086 # vols holds space-separated volume names
  if [ -n "$vols" ] && ! docker volume rm $vols >/dev/null; then
    say "failed: could not remove the volumes of $what (${vols})"
    FAILED=true
    return
  fi
  label="removed"
  [ -z "$FORCED_NOTE" ] || label="force-removed"
  say "$label: ${what}, volumes ${vols}${FORCED_NOTE:+: $FORCED_NOTE}"
}

# --- Containers ---
IN_USE=   # volumes mounted by any container (one per line)
IDS=$(docker ps -aq)
if [ -n "$IDS" ]; then
  # shellcheck disable=SC2086
  INSPECT=$(docker inspect --format '{{.Id}}|{{.Name}}|{{index .Config.Labels "devcontainer.local_folder"}}|{{.Image}}|{{range .Mounts}}{{if eq .Type "volume"}}{{.Name}},{{end}}{{end}}' $IDS)
else
  INSPECT=
fi

while IFS='|' read -r id name label image mounts; do
  [ -n "$id" ] || continue
  IN_USE="$IN_USE$(printf '%s' "$mounts" | tr ',' '\n')
"
  workspace= own=
  for v in $(printf '%s' "$mounts" | tr ',' ' '); do
    case "$v" in
      "$WORKSPACE_PREFIX"*) workspace=$v; own="$own $v" ;;
      "$CACHE_PREFIX"*) own="$own $v" ;;
    esac
  done
  [ -n "$workspace" ] || continue   # not one of our agent containers
  [ -n "$IMAGE_ANY" ] || IMAGE_ANY=$image
  name=${name#/}
  what="container ${name} (${label})"
  if [ -n "$TARGET" ]; then
    # One worktree: only the container of that path (labels compared with symlinks resolved)
    [ -n "$label" ] && [ "$(realpath_of "$label" || true)" = "$TARGET" ] || continue
  elif [ -n "$label" ] && [ -e "$label" ]; then
    real=$(realpath_of "$label" || printf '%s' "$label")
    if ! is_worktree "$real"; then
      say "left alone: $what: not among this repository's worktrees (possibly another clone)"
    fi
    continue   # still in use
  fi
  FORCED_NOTE=
  check_workspace "$workspace" "$image"
  if decide "$what"; then
    remove_container "$id" "$what" "${own# }"
  fi
done <<< "$INSPECT"

# --- Orphaned volumes (not with --worktree) ---
# bash 3.2 can misread a case inside $( ), so this is a function called from there
list_orphans() {
  local v
  docker volume ls -q --filter "name=$PREFIX" | while IFS= read -r v; do
    case "$v" in
      "$WORKSPACE_PREFIX"*|"$CACHE_PREFIX"*) ;;
      *) continue ;;
    esac
    printf '%s\n' "$IN_USE" | grep -qxF -- "$v" || printf '%s\n' "$v"
  done
}
ORPHANS=
[ -n "$TARGET" ] || ORPHANS=$(list_orphans)

LISTED_ORPHANS=false
while IFS= read -r v; do
  [ -n "$v" ] || continue
  if ! $OPT_VOLUMES; then
    say "orphaned volume: $v"
    LISTED_ORPHANS=true
    continue
  fi
  FORCED_NOTE=
  case "$v" in
    "$WORKSPACE_PREFIX"*)
      check_workspace "$v" "$IMAGE_ANY"
      decide "volume $v" || continue ;;
  esac
  if docker volume rm "$v" >/dev/null; then
    if [ -n "$FORCED_NOTE" ]; then say "force-removed: volume $v: $FORCED_NOTE"; else say "removed: volume $v"; fi
  else
    say "failed: could not remove volume $v"
    FAILED=true
  fi
done <<< "$ORPHANS"

$FOUND || echo "nothing to do"
if $LISTED_ORPHANS; then
  echo "To remove orphaned volumes, run again with --volumes"
fi
if $FAILED; then
  exit 1
fi
if [ -n "$TARGET" ] && $SKIPPED; then
  echo "Work is left, so the container of $OPT_WORKTREE was kept. Push it, or remove it anyway with --force" >&2
  exit 1
fi
