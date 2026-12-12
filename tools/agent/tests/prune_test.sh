#!/usr/bin/env bash
# Tests of tools/agent/prune.sh (specs/003-agent-environment/contracts/prune.md and data-model.md).
. "${TEST_SRCDIR:?}/_main/tools/agent/tests/lib.sh"

REPO=$(make_repo)
LIVE=$(add_worktree "$REPO" wt-live)
GONE=$(add_worktree "$REPO" wt-gone)
GONE2=$(add_worktree "$REPO" wt-gone2)
git -C "$REPO" worktree remove --force "$GONE"
git -C "$REPO" worktree remove --force "$GONE2"
OTHER_CLONE=$(mktemp -d "$TEST_TMPDIR/other-clone.XXXXXX")
P=monorepo-public-agent
SHARED="$P-shared-cache"

# A fake docker whose state lives in files of the case directory (removals stick, so running twice can be tested):
#   containers: lines "id|/name|label|image|volume,volume,"
#   volumes: one volume name per line
#   check/<volume>: output of the check container (default: DONE only); check/<volume>.code: its exit code
#   missing_images: images that do not exist; fail_rm: ids or volumes whose removal fails; docker_down: no daemon
setup_docker() {
  mkdir -p "$CASE_DIR/check"
  : > "$CASE_DIR/containers"
  : > "$CASE_DIR/volumes"
  : > "$CASE_DIR/missing_images"
  : > "$CASE_DIR/fail_rm"
  echo "D=\"$CASE_DIR\"" > "$CASE_DIR/docker.handler"
  cat >> "$CASE_DIR/docker.handler" <<'END'
fake_docker() {
  case "$1" in
    info)
      if [ -f "$D/docker_down" ]; then echo "Cannot connect to the Docker daemon" >&2; return 1; fi
      echo 28.0.0 ;;
    ps) cut -d'|' -f1 "$D/containers" ;;
    inspect)
      shift 3   # inspect --format <fmt>
      local id
      for id in "$@"; do grep "^$id|" "$D/containers" || true; done ;;
    volume)
      case "$2" in
        ls) cat "$D/volumes" ;;
        rm)
          shift 2
          local v
          for v in "$@"; do
            [ "$v" = -f ] && continue
            if grep -qx "$v" "$D/fail_rm"; then echo "volume is in use" >&2; return 1; fi
            grep -vx "$v" "$D/volumes" > "$D/volumes.tmp" || true
            mv "$D/volumes.tmp" "$D/volumes"
          done ;;
      esac ;;
    rm)
      shift
      local id
      for id in "$@"; do
        [ "$id" = -f ] && continue
        if grep -qx "$id" "$D/fail_rm"; then echo "removal failed" >&2; return 1; fi
        grep -v "^$id|" "$D/containers" > "$D/containers.tmp" || true
        mv "$D/containers.tmp" "$D/containers"
      done ;;
    run)
      local a vol= image= prev=
      for a in "$@"; do
        case "$prev" in --mount) vol=$(printf '%s' "$a" | sed -n 's/.*src=\([^,]*\).*/\1/p') ;; esac
        prev=$a
      done
      image=$(printf '%s\n' "$@" | grep '^img-' | head -1)
      if grep -qx "$image" "$D/missing_images"; then echo "Unable to find image '$image'" >&2; return 125; fi
      if [ -f "$D/check/$vol" ]; then cat "$D/check/$vol"; else echo DONE; fi
      return "$(cat "$D/check/$vol.code" 2>/dev/null || echo 0)" ;;
  esac
}
END
}

# Adds an agent container: id label image [noagent: without a work tree volume]
add_container() {
  local id=$1 label=$2 image=$3 kind=${4:-agent} vols
  if [ "$kind" = agent ]; then
    vols="$P-workspace-$id,$P-cache-$id,$SHARED,$P-claude,"
    printf '%s\n' "$P-workspace-$id" "$P-cache-$id" >> "$CASE_DIR/volumes"
  else
    vols="some-other-volume,"
  fi
  echo "$id|/c-$id|$label|$image|$vols" >> "$CASE_DIR/containers"
}

add_volume() {
  echo "$1" >> "$CASE_DIR/volumes"
}

# Sets the result of checking a work tree volume: volume, output (\n-separated), [exit code]
check_result() {
  printf '%b' "$2" > "$CASE_DIR/check/$1"
  echo "${3:-0}" > "$CASE_DIR/check/$1.code"
}

run_prune() {
  set +e
  OUT=$(cd "$LIVE" && bash "$LIVE/tools/agent/prune.sh" "$@" </dev/null 2>"$CASE_DIR/stderr")
  CODE=$?
  set -e
  ERR=$(cat "$CASE_DIR/stderr")
}

begin_new() {
  begin_case "$1"
  setup_docker
}

# --- Default run ---

begin_new "A container of a removed worktree with no work is removed with its own volumes (FR-015)"
add_container g1 "$GONE" img-a
run_prune
assert_eq "$CODE" 0 "exit code"
assert_called docker "rm -f g1"
assert_called docker "volume rm $P-workspace-g1 $P-cache-g1"
assert_contains "$OUT" "removed: container c-g1 (${GONE})"

begin_new "Shared volumes are never removed (FR-017)"
add_container g1 "$GONE" img-a
add_volume "$SHARED"
add_volume "$P-claude"
add_volume "$P-codex"
run_prune --volumes --force
assert_not_called docker "$SHARED"
assert_not_called docker "volume rm $P-claude"
assert_not_called docker "volume rm $P-codex"
assert_not_contains "$OUT" "$SHARED"

begin_new "Containers with work are skipped with the reason, the rest go on (FR-016)"
add_container g1 "$GONE" img-a
add_container g2 "$GONE2" img-a
check_result "$P-workspace-g1" "UNPUSHED\nUNCOMMITTED\nSTASH\nDONE\n"
run_prune
assert_eq "$CODE" 0 "exit code"
assert_not_called docker "rm -f g1"
assert_called docker "rm -f g2"
assert_contains "$OUT" "skipped: container c-g1 (${GONE})"
assert_contains "$OUT" "commits not on GitHub"
assert_contains "$OUT" "uncommitted changes"
assert_contains "$OUT" "stash"
assert_contains "$OUT" "--force"

begin_new "Unpushed means not on origin: commits only on the host copy still count"
add_container g1 "$GONE" img-a
run_prune
assert_called docker "--remotes=origin"

begin_new "Skipped when it cannot be checked (the image is missing) (FR-016)"
add_container g1 "$GONE" img-missing
echo img-missing > "$CASE_DIR/missing_images"
run_prune
assert_not_called docker "rm -f g1"
assert_contains "$OUT" "skipped: container c-g1 (${GONE})"
assert_contains "$OUT" "cannot check"

begin_new "Skipped when it cannot be checked (git fails) (FR-016)"
add_container g1 "$GONE" img-a
check_result "$P-workspace-g1" "fatal: not a git repository\n" 3
run_prune
assert_not_called docker "rm -f g1"
assert_contains "$OUT" "cannot check"

begin_new "--force removes containers with work and says what was lost (FR-016)"
add_container g1 "$GONE" img-a
check_result "$P-workspace-g1" "UNPUSHED\nDONE\n"
run_prune --force
assert_eq "$CODE" 0 "exit code"
assert_called docker "rm -f g1"
assert_contains "$OUT" "force-removed: container c-g1 (${GONE})"
assert_contains "$OUT" "lost: commits not on GitHub"

begin_new "Containers whose path exists are left alone; outside this repository's worktrees they are listed (FR-017)"
add_container l1 "$LIVE" img-a
add_container o1 "$OTHER_CLONE" img-a
run_prune --force
assert_not_called docker "rm "
assert_not_called docker "volume rm"
assert_not_contains "$OUT" "c-l1"
assert_contains "$OUT" "left alone: container c-o1 (${OTHER_CLONE})"
assert_contains "$OUT" "another clone"

begin_new "Containers without a work tree volume of ours are ignored"
add_container x1 "$GONE" img-a noagent
run_prune --force
assert_not_called docker "rm -f x1"
assert_not_contains "$OUT" "c-x1"

begin_new "The GitLab monorepo's agent volumes are not ours (R6)"
add_volume monorepo-agent-workspace-zzz
add_volume monorepo-agent-cache-zzz
run_prune --volumes --force
assert_not_called docker "volume rm"
assert_not_contains "$OUT" "monorepo-agent-workspace-zzz"

begin_new "The check runs without network or secrets, read-only, and does not start the container (FR-015)"
add_container g1 "$GONE" img-a
run_prune
RUN_LINE=$(calls docker | grep '^run ' || true)
assert_contains "$RUN_LINE" "--rm"
assert_contains "$RUN_LINE" "--network none"
assert_contains "$RUN_LINE" "src=$P-workspace-g1"
assert_contains "$RUN_LINE" "readonly"
assert_contains "$RUN_LINE" "GIT_OPTIONAL_LOCKS=0"
assert_contains "$RUN_LINE" "img-a"
assert_not_contains "$RUN_LINE" "--env-file"
assert_not_called docker "start "
assert_not_called docker "exec "

begin_new "A work tree never cloned (CLEAN) has no work"
add_container g1 "$GONE" img-a
check_result "$P-workspace-g1" "CLEAN\n"
run_prune
assert_called docker "rm -f g1"

# --- Orphaned volumes ---

begin_new "Orphaned volumes are only listed by default"
add_container l1 "$LIVE" img-a
add_volume "$P-workspace-old"
add_volume "$P-cache-old"
run_prune
assert_eq "$CODE" 0 "exit code"
assert_not_called docker "volume rm"
assert_contains "$OUT" "orphaned volume: $P-workspace-old"
assert_contains "$OUT" "orphaned volume: $P-cache-old"
assert_contains "$OUT" "--volumes"

begin_new "--volumes removes orphaned volumes, skipping those with work"
add_container l1 "$LIVE" img-a
add_volume "$P-workspace-old"
add_volume "$P-cache-old"
add_volume "$P-workspace-dirty"
check_result "$P-workspace-dirty" "UNCOMMITTED\nDONE\n"
run_prune --volumes
assert_called docker "volume rm $P-workspace-old"
assert_called docker "volume rm $P-cache-old"
assert_not_called docker "volume rm $P-workspace-dirty"
assert_contains "$OUT" "skipped: volume $P-workspace-dirty"
assert_called docker "src=$P-workspace-old"
assert_not_called docker "src=$P-cache-old"

begin_new "--volumes --force removes orphaned volumes with work too"
add_container l1 "$LIVE" img-a
add_volume "$P-workspace-dirty"
check_result "$P-workspace-dirty" "UNCOMMITTED\nDONE\n"
run_prune --volumes --force
assert_called docker "volume rm $P-workspace-dirty"
assert_contains "$OUT" "force-removed: volume $P-workspace-dirty"

begin_new "--force alone does not remove orphaned volumes"
add_volume "$P-workspace-old"
run_prune --force
assert_not_called docker "volume rm"

begin_new "Without an image to check with, orphaned work tree volumes are skipped"
add_volume "$P-workspace-old"
add_volume "$P-cache-old"
run_prune --volumes
assert_not_called docker "volume rm $P-workspace-old"
assert_called docker "volume rm $P-cache-old"
assert_contains "$OUT" "cannot check"

# --- Idempotence, output, errors ---

begin_new "Nothing to do: says so and exits 0"
add_container l1 "$LIVE" img-a
run_prune
assert_eq "$CODE" 0 "exit code"
assert_contains "$OUT" "nothing to do"

begin_new "A second run removes nothing"
add_container g1 "$GONE" img-a
run_prune
: > "$CASE_DIR/docker.log"
run_prune
assert_eq "$CODE" 0 "exit code"
assert_not_called docker "rm "
assert_contains "$OUT" "nothing to do"

begin_new "Without docker, removes nothing and exits non-zero"
use_path_without docker
run_prune
[ "$CODE" -ne 0 ] || fail "should exit non-zero"
assert_contains "$ERR" "docker"

begin_new "Without a Docker daemon, removes nothing and exits non-zero"
add_container g1 "$GONE" img-a
touch "$CASE_DIR/docker_down"
run_prune
[ "$CODE" -ne 0 ] || fail "should exit non-zero"
assert_not_called docker "rm "

begin_new "An unknown option removes nothing and exits non-zero"
add_container g1 "$GONE" img-a
run_prune --bogus
[ "$CODE" -ne 0 ] || fail "should exit non-zero"
assert_not_called docker "rm "

begin_new "Outside a git repository, removes nothing and exits non-zero"
add_container g1 "$GONE" img-a
NOGIT=$(mktemp -d "$TEST_TMPDIR/nogit.XXXXXX")
cp -L "$AGENT_SRC_DIR/prune.sh" "$NOGIT/prune.sh"
set +e
(cd "$NOGIT" && bash "$NOGIT/prune.sh" </dev/null) >/dev/null 2>&1
CODE=$?
set -e
[ "$CODE" -ne 0 ] || fail "should exit non-zero"
assert_not_called docker "rm "

begin_new "A failed removal does not stop the rest, and the exit is non-zero"
add_container g1 "$GONE" img-a
add_container g2 "$GONE2" img-a
echo g1 > "$CASE_DIR/fail_rm"
run_prune
[ "$CODE" -ne 0 ] || fail "should exit non-zero"
assert_called docker "rm -f g2"
assert_contains "$OUT$ERR" "failed"

# --- One worktree (the Orca archive hook, FR-018) ---

DEL=$(add_worktree "$REPO" wt-del)

begin_new "--worktree: no work → removed although the path exists, exit 0"
add_container d1 "$DEL" img-a
add_container l1 "$LIVE" img-a
add_container g1 "$GONE" img-a
add_volume "$P-workspace-old"
run_prune --worktree "$DEL"
assert_eq "$CODE" 0 "exit code"
assert_called docker "rm -f d1"
assert_called docker "volume rm $P-workspace-d1 $P-cache-d1"
assert_not_called docker "rm -f l1"
assert_not_called docker "rm -f g1"
assert_not_called docker "volume rm $P-workspace-old"
assert_not_contains "$OUT" "orphaned volume"

begin_new "--worktree: work left → nothing removed, exit non-zero (Orca stops)"
add_container d1 "$DEL" img-a
check_result "$P-workspace-d1" "UNPUSHED\nDONE\n"
run_prune --worktree "$DEL"
[ "$CODE" -ne 0 ] || fail "should exit non-zero"
assert_not_called docker "rm -f d1"
assert_contains "$OUT" "commits not on GitHub"

begin_new "--worktree: cannot check → nothing removed, exit non-zero"
add_container d1 "$DEL" img-missing
echo img-missing > "$CASE_DIR/missing_images"
run_prune --worktree "$DEL"
[ "$CODE" -ne 0 ] || fail "should exit non-zero"
assert_not_called docker "rm -f d1"

begin_new "--worktree --force: removed despite work, exit 0"
add_container d1 "$DEL" img-a
check_result "$P-workspace-d1" "UNPUSHED\nDONE\n"
run_prune --worktree "$DEL" --force
assert_eq "$CODE" 0 "exit code"
assert_called docker "rm -f d1"
assert_contains "$OUT" "lost: commits not on GitHub"

begin_new "--worktree: no container → nothing removed, exit 0"
add_container l1 "$LIVE" img-a
run_prune --worktree "$DEL"
assert_eq "$CODE" 0 "exit code"
assert_not_called docker "rm "
assert_contains "$OUT" "nothing to do"

begin_new "--worktree: not a worktree of this repository → nothing removed, exit non-zero"
add_container o1 "$OTHER_CLONE" img-a
run_prune --worktree "$OTHER_CLONE"
[ "$CODE" -ne 0 ] || fail "should exit non-zero"
assert_not_called docker "rm "
run_prune --worktree "$TEST_TMPDIR/no-such-dir"
[ "$CODE" -ne 0 ] || fail "a missing path should exit non-zero too"

begin_new "--worktree: finds a container labelled with a symlinked path"
DEL_LINK="$TEST_TMPDIR/link-to-wt-del"
ln -sfn "$DEL" "$DEL_LINK"
add_container d1 "$DEL_LINK" img-a
run_prune --worktree "$DEL"
assert_eq "$CODE" 0 "exit code"
assert_called docker "rm -f d1"

begin_new "--worktree takes a relative path (like the archive hook's \$PWD)"
add_container d1 "$DEL" img-a
set +e
OUT=$(cd "$DEL" && bash "$LIVE/tools/agent/prune.sh" --worktree . </dev/null 2>"$CASE_DIR/stderr")
CODE=$?
set -e
assert_eq "$CODE" 0 "exit code"
assert_called docker "rm -f d1"

begin_new "--worktree and --volumes cannot be combined"
add_container d1 "$DEL" img-a
run_prune --worktree "$DEL" --volumes
[ "$CODE" -ne 0 ] || fail "should exit non-zero"
assert_not_called docker "rm "

begin_new "--worktree without a path exits non-zero"
run_prune --worktree
[ "$CODE" -ne 0 ] || fail "should exit non-zero"

finish
