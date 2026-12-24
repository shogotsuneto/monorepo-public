# Isolated environment for coding agents (README "Coding agents in containers").
# The build context is the repository root, so that the mise files can be copied in.
#
# The image provides the isolation boundary (firewall, root-owned settings and hooks) and the
# tools. Setup such as cloning is done by the agent inside the container: the steps are in
# agent-bootstrap.md (installed as /etc/claude-code/CLAUDE.md), then the repository's AGENTS.md.
# Decisions behind this file: specs/003-agent-environment/research.md

# trixie's git handles SHA-256 repositories, which this repository is (R2)
FROM debian:trixie-slim

# - build-essential: the C toolchain rules_rust links with
# - iptables / ipset / bind9-dnsutils / aggregate / iproute2: for init-firewall.sh
RUN apt-get update && apt-get install -y --no-install-recommends \
      ca-certificates curl git sudo build-essential python3 zsh less jq procps unzip \
      iptables ipset iproute2 bind9-dnsutils aggregate \
    && rm -rf /var/lib/apt/lists/*

# The system libraries of the headless Chromium that heptapedal's browser tests run (Bazel brings the
# browser itself, not these): Playwright's list for Debian 13, with fontconfig and one font family
# so that pages render text (specs/017-heptapedal-nextjs-scaffold/research.md, R7)
RUN apt-get update && apt-get install -y --no-install-recommends \
      libasound2t64 libatk-bridge2.0-0t64 libatk1.0-0t64 libatspi2.0-0t64 libcairo2 libcups2t64 \
      libdbus-1-3 libdrm2 libgbm1 libglib2.0-0t64 libnspr4 libnss3 libpango-1.0-0 libx11-6 libxcb1 \
      libxcomposite1 libxdamage1 libxext6 libxfixes3 libxkbcommon0 libxrandr2 \
      libfontconfig1 fonts-liberation \
    && rm -rf /var/lib/apt/lists/*

ARG USERNAME=dev
# The firewall belongs to root. The agent (dev) may only re-run it through sudo, not change it.
RUN useradd -m -s /bin/zsh "$USERNAME" \
    && echo "$USERNAME ALL=(root) NOPASSWD: /usr/local/bin/init-firewall.sh" > /etc/sudoers.d/firewall \
    && chmod 0440 /etc/sudoers.d/firewall

# Everything below is root-owned, so the agent cannot change it (FR-005)
COPY .devcontainer/init-firewall.sh /usr/local/bin/
COPY .devcontainer/bazel.bazelrc /etc/bazel.bazelrc
# git over HTTPS authenticates with GH_TOKEN from .devcontainer/.env; gh reads the same variable.
# It also points core.hooksPath at /etc/git-hooks.
COPY .devcontainer/gitconfig /etc/gitconfig
# Secret scan before every push (R4)
COPY .devcontainer/git-hooks/ /etc/git-hooks/
# Instructions Claude Code always reads: setup before the clone exists, and the branch rules
COPY .devcontainer/agent-bootstrap.md /etc/claude-code/CLAUDE.md
# Claude Code's managed settings: connectors off, auto mode enforced, the classifier's rules (R7)
COPY .devcontainer/managed-settings.json /etc/claude-code/managed-settings.json
COPY .devcontainer/codex-config.toml /etc/codex/config.toml
COPY .devcontainer/codex-requirements.toml /etc/codex/requirements.toml
# Codex gets the same instructions; it also reads the repository's AGENTS.md as usual
RUN python3 -c 'import json, pathlib; p = pathlib.Path("/etc/claude-code/CLAUDE.md"); print("additional_developer_instructions = " + json.dumps(p.read_text()))' \
    | cat - /etc/codex/requirements.toml > /etc/codex/requirements.tmp \
    && mv /etc/codex/requirements.tmp /etc/codex/requirements.toml
RUN chmod 755 /usr/local/bin/init-firewall.sh /etc/git-hooks/* \
    # Create the volume mount points first; otherwise they are created root-owned and dev cannot clone
    && mkdir -p /workspaces/monorepo-public /home/$USERNAME/.claude /home/$USERNAME/.codex /home/$USERNAME/.cache /home/$USERNAME/.cache-shared \
    && chown -R $USERNAME:$USERNAME /workspaces /home/$USERNAME/.claude /home/$USERNAME/.codex /home/$USERNAME/.cache /home/$USERNAME/.cache-shared

USER $USERNAME
WORKDIR /home/$USERNAME

# Tool versions come from the repository's mise files (R3): .mise.toml as the global config, and
# the agent tools of .mise.agent.toml next to it. Nothing is pinned in this file.
ENV PATH=/home/$USERNAME/.local/bin:/home/$USERNAME/.local/share/mise/shims:$PATH
RUN curl -fsSL https://mise.run | sh
COPY --chown=$USERNAME .mise.toml /home/$USERNAME/.config/mise/config.toml
COPY --chown=$USERNAME .mise.agent.toml /home/$USERNAME/.config/mise/conf.d/agent.toml
RUN mise install node && mise install && mise reshim \
    # Tools such as rules_rust's rust-analyzer integration look for a `bazel` command
    && ln -s "$(mise which bazelisk)" /home/$USERNAME/.local/bin/bazel \
    # npm 12 skips install scripts, and Claude Code's fetches its native binary: run it explicitly
    && node "$(mise where npm:@anthropic-ai/claude-code)/node_modules/@anthropic-ai/claude-code/install.cjs" \
    && claude --version

# Updating Claude Code means bumping .mise.agent.toml and rebuilding, not self-updating
ENV DISABLE_AUTOUPDATER=1
# Each agent's login and settings live on their own volume
ENV CLAUDE_CONFIG_DIR=/home/$USERNAME/.claude
ENV CODEX_HOME=/home/$USERNAME/.codex
ENV SHELL=/bin/zsh
# pnpm would put its store under the work tree (inside the repository); keep it on the shared cache
# volume instead (several pnpm processes can share a store)
RUN mkdir -p /home/$USERNAME/.config/pnpm \
    && echo "store-dir=/home/$USERNAME/.cache-shared/pnpm-store" > /home/$USERNAME/.config/pnpm/rc
