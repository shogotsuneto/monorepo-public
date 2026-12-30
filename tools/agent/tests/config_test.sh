#!/usr/bin/env bash
# Checks the agent container's configuration files (specs/003-agent-environment: FR-004 to FR-010,
# FR-014, FR-018). What Claude Code, Codex, Docker or Orca do with them cannot be tested here; this
# catches a setting that disappears or changes. Uses grep and awk only, so it runs without jq.
. "${TEST_SRCDIR:?}/_main/tools/agent/tests/lib.sh"

# Prints the file, or fails the case when it is missing
read_file() {
  if [ -f "$SRC_ROOT/$1" ]; then cat "$SRC_ROOT/$1"; else fail "$1 is missing"; fi
}

# Lines of a JSON file inside the block "<key>": { ... } or "<key>": [ ... ] (formatted JSON:
# cut by bracket depth)
json_block() {
  awk -v key="\"$2\"" '
    !inside && index($0, key) && /[\[{][[:space:]]*$/ { inside = 1; depth = 0 }
    inside {
      print
      line = $0
      depth += gsub(/[\[{]/, "", line)
      line = $0
      depth -= gsub(/[\]}]/, "", line)
      if (depth <= 0) exit
    }
  ' "$SRC_ROOT/$1"
}

begin_case "Host Claude Code: bypass disabled, credentials file unreadable"
SETTINGS=$(read_file .claude/settings.json)
printf '%s\n' "$SETTINGS" | grep -qE '"disableBypassPermissionsMode"[[:space:]]*:[[:space:]]*"disable"' \
  || fail ".claude/settings.json does not disable bypass mode"
assert_contains "$SETTINGS" '"Read(./.devcontainer/.env)"' "deny rule for the credentials file"

begin_case "Managed settings: connectors off, auto mode, bypass off (FR-008)"
MANAGED=$(read_file .devcontainer/managed-settings.json)
printf '%s\n' "$MANAGED" | grep -qE '"disableClaudeAiConnectors"[[:space:]]*:[[:space:]]*true' || fail "connectors not disabled"
printf '%s\n' "$MANAGED" | grep -qE '"defaultMode"[[:space:]]*:[[:space:]]*"auto"' || fail "auto mode not the default"
printf '%s\n' "$MANAGED" | grep -qE '"disableBypassPermissionsMode"[[:space:]]*:[[:space:]]*"disable"' || fail "bypass mode not disabled"

begin_case "Managed settings: the classifier is told about this repository and its limits (FR-008, R7)"
ENVIRONMENT=$(json_block .devcontainer/managed-settings.json environment)
assert_contains "$ENVIRONMENT" "github.com/shogotsuneto/monorepo-public" "trusted repository"
assert_contains "$ENVIRONMENT" "public" "pushes are publications"
SOFT_DENY=$(json_block .devcontainer/managed-settings.json soft_deny)
assert_contains "$SOFT_DENY" "other than github.com/shogotsuneto/monorepo-public" "other repositories"
assert_contains "$SOFT_DENY" "main branch" "pushing to main"
assert_contains "$SOFT_DENY" "--no-verify" "bypassing the pre-push hook"
assert_contains "$SOFT_DENY" "core.hooksPath" "replacing the hooks"
assert_contains "$SOFT_DENY" "WebSearch" "internals in web queries"
assert_contains "$SOFT_DENY" "Spec Kit" "catalog installs"
assert_not_contains "$MANAGED" "gitlab" "no GitLab left from the reference"

begin_case "Work branches: feature/*, docs/* and fix/* are routine for the classifier and the instructions"
# see specs/004-small-change-exception/research.md (R6, R7): no-spec changes use docs/* and fix/*
assert_contains "$ENVIRONMENT" '`feature/*`, `docs/*`, `fix/*`' "auto-mode context names all work branches"
BOOTSTRAP=$(read_file .devcontainer/agent-bootstrap.md)
assert_contains "$BOOTSTRAP" 'work branch (`feature/*`, `docs/*` or `fix/*`)' "instructions define the work branches"
assert_contains "$BOOTSTRAP" "## When asked for a change without a spec" "instructions say how a no-spec change starts"

begin_case "Firewall: the allowlist covers the agents, GitHub and the build, and nothing of GitLab (FR-004)"
FIREWALL=$(read_file .devcontainer/init-firewall.sh)
for domain in api.anthropic.com api.openai.com github.com api.github.com bcr.bazel.build \
  static.rust-lang.org index.crates.io registry.npmjs.org nodejs.org mise.jdx.dev pypi.org; do
  assert_contains "$FIREWALL" " $domain" "allowlist entry"
done
assert_not_contains "$FIREWALL" "gitlab" "GitLab is not allowed"
assert_contains "$FIREWALL" "REJECT" "other connections refused immediately"
assert_contains "$FIREWALL" "https://example.com" "self-check that the rest is blocked"

begin_case "git: token from GH_TOKEN for GitHub only, host copy trusted, hooks root-owned (FR-003, FR-007, FR-014)"
GITCONFIG=$(read_file .devcontainer/gitconfig)
assert_contains "$GITCONFIG" '[credential "https://github.com"]' "credential scoped to github.com"
assert_contains "$GITCONFIG" '${GH_TOKEN}' "token read from the environment"
assert_contains "$GITCONFIG" "directory = /host-git" "safe.directory for the host copy"
assert_contains "$GITCONFIG" "hooksPath = /etc/git-hooks" "root-owned hooks"
if printf '%s\n' "$GITCONFIG" | grep -qE 'gh[pousr]_[A-Za-z0-9]|github_pat_'; then
  fail "gitconfig holds a token"
fi

begin_case "Codex: limited profile, approvals kept, no apps, plugins or MCP, cached search (FR-009)"
CODEX=$(read_file .devcontainer/codex-requirements.toml)
assert_contains "$CODEX" 'default_permissions = "monorepo_public_agent"' "default profile"
assert_contains "$CODEX" 'allowed_approval_policies = ["on-request"]' "approvals cannot be turned off"
assert_contains "$CODEX" 'allowed_web_search_modes = ["cached", "disabled"]' "cached web search only"
assert_contains "$CODEX" "apps = false" "apps off"
assert_contains "$CODEX" "plugins = false" "plugins off"
assert_contains "$CODEX" "[mcp_servers]" "no MCP servers"
WRITABLE=$(awk '/^\[permissions\.monorepo_public_agent\.filesystem\]/ {inside = 1; next} /^\[/ {inside = 0} inside && /= "write"/ {print $1}' "$SRC_ROOT/.devcontainer/codex-requirements.toml" | tr '\n' ' ')
assert_eq "$WRITABLE" '"/workspaces/monorepo-public" "/home/dev/.cache" "/home/dev/.cache-shared" ' "writable paths"
assert_contains "$(read_file .devcontainer/codex-config.toml)" 'default_permissions = "monorepo_public_agent"' "config uses the profile"

begin_case "Container definition: names, read-only host copy, own clone (FR-002, FR-003, R6)"
DEVCONTAINER=$(read_file .devcontainer/devcontainer.json)
assert_contains "$DEVCONTAINER" 'source=monorepo-public-agent-workspace-${devcontainerId},target=/workspaces/monorepo-public,type=volume' "work tree volume"
assert_contains "$DEVCONTAINER" 'source=monorepo-public-agent-cache-${devcontainerId},' "per-container cache volume"
assert_contains "$DEVCONTAINER" 'target=/host-git,type=bind,readonly' "host copy read-only"
assert_contains "$DEVCONTAINER" '"workspaceMount": "type=tmpfs' "host checkout not mounted"
assert_contains "$DEVCONTAINER" '"WORKSPACE_DIR": "/workspaces/monorepo-public"' "work tree path"
assert_not_contains "$DEVCONTAINER" "monorepo-agent-" "names distinct from the reference's"

begin_case "Shared folder: two mounts, ignored by git, outside the build context (specs/018-host-share-folder: FR-003, FR-004)"
DEVCONTAINER=$(read_file .devcontainer/devcontainer.json)
assert_contains "$DEVCONTAINER" '"source=${localWorkspaceFolder}/.devcontainer/.share/host-to-container,target=/host-share/host-to-container,type=bind,readonly"' "host-to-container read-only"
assert_contains "$DEVCONTAINER" '"source=${localWorkspaceFolder}/.devcontainer/.share/container-to-host,target=/host-share/container-to-host,type=bind"' "container-to-host writable"
assert_not_contains "$DEVCONTAINER" '/.devcontainer/.share,' "the parent folder is not mounted"
printf '%s\n' "$(read_file .gitignore)" | grep -qxF '/.devcontainer/.share' || fail ".gitignore does not ignore /.devcontainer/.share"
assert_not_contains "$(read_file .devcontainer/Dockerfile.dockerignore)" ".share" "not in the image build context"

begin_case "Shared folder: the automated check and the agent's instructions know it (specs/018-host-share-folder: FR-006, FR-007, FR-011)"
ENVIRONMENT=$(json_block .devcontainer/managed-settings.json environment)
assert_contains "$ENVIRONMENT" "/host-share/host-to-container" "auto-mode context: material from the person"
assert_contains "$ENVIRONMENT" "/host-share/container-to-host" "auto-mode context: hand-over folder"
SOFT_DENY=$(json_block .devcontainer/managed-settings.json soft_deny)
assert_contains "$SOFT_DENY" "/host-share/container-to-host" "unrequested writes blocked"
BOOTSTRAP=$(read_file .devcontainer/agent-bootstrap.md)
assert_contains "$BOOTSTRAP" "/host-share/host-to-container" "instructions: host-to-container"
assert_contains "$BOOTSTRAP" "/host-share/container-to-host" "instructions: container-to-host"

begin_case "Shared folder: no document says that no files are shared (specs/018-host-share-folder: FR-010, SC-006)"
README=$(read_file README.md)
assert_not_contains "$BOOTSTRAP" "No files are shared" "instructions"
assert_not_contains "$README" "No files are shared" "README"
assert_contains "$README" ".devcontainer/.share/host-to-container/" "README: host-to-container"
assert_contains "$README" ".devcontainer/.share/container-to-host/" "README: container-to-host"
assert_contains "$README" "--remove-existing-container" "README: recreate once"

begin_case "Image: SHA-256-capable git, agent versions from .mise.agent.toml, hooks and settings root-owned (FR-005, FR-010, R2, R3)"
DOCKERFILE=$(read_file .devcontainer/Dockerfile)
assert_contains "$DOCKERFILE" "FROM debian:trixie" "base with a SHA-256-capable git"
assert_contains "$DOCKERFILE" ".mise.agent.toml" "agent tools from the mise file"
assert_not_contains "$DOCKERFILE" "@anthropic-ai/claude-code@" "no version pinned in the Dockerfile"
assert_contains "$DOCKERFILE" "DISABLE_AUTOUPDATER=1" "Claude Code self-updater off"
assert_contains "$DOCKERFILE" "/etc/git-hooks/" "pre-push hook installed"
assert_contains "$DOCKERFILE" "/etc/claude-code/managed-settings.json" "managed settings installed"
MISE_AGENT=$(read_file .mise.agent.toml)
assert_contains "$MISE_AGENT" '"npm:@anthropic-ai/claude-code" = "' "Claude Code pinned"
assert_contains "$MISE_AGENT" '"npm:@openai/codex" = "' "Codex pinned"

begin_case "Orca: the archive hook runs the cleanup (FR-018)"
ORCA=$(read_file orca.yaml)
# Top-level keys and the keys under scripts, without comments and blank lines
TOP=$(printf '%s\n' "$ORCA" | grep -vE '^[[:space:]]*(#|$)' | grep -E '^[^[:space:]]' | sed 's/:.*//' | tr '\n' ' ' || true)
assert_eq "$TOP" "scripts " "only the scripts key at the top"
SCRIPT_KEYS=$(printf '%s\n' "$ORCA" | awk '/^scripts:/ {inside = 1; next} /^[^[:space:]#]/ {inside = 0} inside && /^  [^[:space:]#]/ {sub(/:.*/, ""); sub(/^  /, ""); print}' | tr '\n' ' ')
assert_eq "$SCRIPT_KEYS" "archive " "only the archive script"
assert_contains "$ORCA" 'bash tools/agent/prune.sh --worktree "$PWD"' "archive command"

finish
