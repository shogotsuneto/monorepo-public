# Quickstart: checking the shared folder

## 1. In the agent container (automatic)

```sh
bazel test //tools/agent/... //tools/repo/...
```

- `initialize_test`: the start-up script creates both folders, keeps existing files, runs twice, and
  gives a linked worktree its own folders.
- `config_test`: the mounts (sources, targets, read-only flag), the ignore rule, the build context,
  the auto-mode lines and the documents.

## 2. On the host, with real Docker (person)

Run at the root of a worktree that has this branch checked out. It recreates this worktree's
container (the clone and caches are volumes and are kept), checks both directions and the read-only
side, and removes its test files. Close any agent session in this worktree first.

```sh
bash <<'EOF'
set -u
ok=0; bad=0
check() { if eval "$2"; then echo "ok   $1"; ok=$((ok+1)); else echo "FAIL $1"; bad=$((bad+1)); fi; }
# </dev/null: the script itself comes on stdin, and devcontainer would read the rest of it
in_container() { devcontainer exec --workspace-folder . sh -c "$1" </dev/null >/dev/null 2>&1; }

devcontainer up --workspace-folder . --remove-existing-container </dev/null >/dev/null || { echo "FAIL devcontainer up"; exit 1; }

check "folders exist on the host" '[ -d .devcontainer/.share/host-to-container ] && [ -d .devcontainer/.share/container-to-host ]'
check "folder is ignored by git" '[ -z "$(git status --porcelain --ignored=no .devcontainer/.share)" ]'

echo "from the host" > .devcontainer/.share/host-to-container/quickstart-check.txt
check "container reads host-to-container" 'in_container "grep -q \"from the host\" /host-share/host-to-container/quickstart-check.txt"'
check "container cannot write host-to-container" '! in_container "echo x > /host-share/host-to-container/quickstart-check.txt"'
check "container cannot delete in host-to-container" '! in_container "rm /host-share/host-to-container/quickstart-check.txt"'
check "host file unchanged" 'grep -q "from the host" .devcontainer/.share/host-to-container/quickstart-check.txt'

check "container writes container-to-host" 'in_container "echo from the container > /host-share/container-to-host/quickstart-check.txt"'
check "host reads it" 'grep -q "from the container" .devcontainer/.share/container-to-host/quickstart-check.txt'
check "host can remove it" 'rm .devcontainer/.share/container-to-host/quickstart-check.txt'

rm -f .devcontainer/.share/host-to-container/quickstart-check.txt
echo "$ok ok, $bad FAIL"
[ "$bad" -eq 0 ]
EOF
```

## 3. In a conversation (person, once)

- Put a log in `host-to-container/` and ask the agent to read it: it answers from the file and does
  not commit it.
- Ask for a small check script: it appears in `container-to-host/`, and the agent gives the command
  to run it.
- Without asking, nothing appears in `container-to-host/`.
