# Quickstart: checking the change

## Automatic

```sh
bazel test //...
bazel build --config=lint //...
```

`//tools/agent:run_test` covers every row of [contracts/claude-launch.md](contracts/claude-launch.md) and
[data-model.md](data-model.md) with fakes for Docker and Claude Code, and runs the hook with sample input.

## On the host, with real containers

In two worktrees, with their containers as they are (not recreated). Before the merge, get the change in
each with `git fetch origin && git switch --detach origin/feature/011-worktree-conversations` (detached,
because two worktrees cannot have the same branch checked out), and go back with `git switch -` afterwards.

1. In worktree A: `tools/agent/claude.sh`, send any message, quit. In worktree B: the same.
2. In worktree A: `tools/agent/claude.sh -c` opens A's conversation, not B's. Quit.
3. In worktree A: `tools/agent/claude.sh -r` lists both, each named after its worktree and start time, and
   the older conversations. Open an older one: it opens as before. Quit.
4. Paste this in worktree A. It starts no conversation and changes nothing. (The last
   check assumes that no conversation was opened with `-C specs` there.)

   ```sh
   bash <<'EOS'
   sh=$(git rev-parse --show-toplevel)/tools/agent/claude.sh
   check() { # description, expected exit code, expected text, arguments...
     d=$1 code=$2 text=$3; shift 3
     out=$(bash "$sh" "$@" </dev/null 2>&1); got=$?
     case "$out" in *"$text"*) found=1 ;; *) found=0 ;; esac
     if [ "$got" = "$code" ] && [ "$found" = 1 ]; then echo "ok   $d"; else echo "FAIL $d (exit $got): $out"; fi
   }
   check "help"                      0 "claude.sh -c"  -h
   check "unknown option"            2 "--bogus"       --bogus
   check "old form"                  2 "claude.sh -c"  -- -c
   check "contradicting options"     2 "combined"      -c -n x
   check "no record in a directory"  1 "claude.sh -r"  -C specs -c
   EOS
   ```

Expected: five lines starting with `ok`.
