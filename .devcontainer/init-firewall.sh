#!/usr/bin/env bash
# Limits outbound connections to the allowlisted domains (the same method as Anthropic's reference
# Dev Container for Claude Code). Domains are resolved to IPs at start and put into an ipset; if a
# CDN's addresses change, re-run it (postStartCommand runs it on every start).
# Need another domain? Ask a person to add it here and rebuild; do not work around the firewall.
set -euo pipefail
IFS=$'\n\t'

DOMAINS=(
  # Claude Code
  api.anthropic.com claude.ai console.anthropic.com platform.claude.com sentry.io
  # Codex CLI (API, ChatGPT sign-in, device-code login)
  api.openai.com chatgpt.com auth.openai.com
  # GitHub: clone, push, pull requests, and release assets (Bazel rulesets, toolchains, mise tools)
  github.com api.github.com codeload.github.com objects.githubusercontent.com
  release-assets.githubusercontent.com raw.githubusercontent.com
  # Bazel and the Bazel Central Registry
  releases.bazel.build bcr.bazel.build mirror.bazel.build
  # Rust (rules_rust toolchains, crates)
  static.rust-lang.org static.crates.io index.crates.io crates.io
  # Node and npm
  nodejs.org registry.npmjs.org
  # Chrome for Testing's headless shell, which heptapedal's browser tests run, from Google's
  # downloads (chrome-for-testing-public). Like every entry here it is allowed by address, and its
  # addresses are Google's shared front ends: all of Google Cloud Storage and other *.googleapis.com
  # APIs answer on them too. Accepted by the maintainer (specs/017-heptapedal-nextjs-scaffold)
  storage.googleapis.com
  # mise
  mise.jdx.dev mise-versions.jdx.dev
  # PyPI (the Spec Kit CLI, installed by mise's pypi backend when .mise.toml differs from the image)
  pypi.org files.pythonhosted.org
  # Hugging Face: speech models for talknavi's recognition test and their checksums
  # (specs/014-talknavi-transcript/research.md, R7). Large files are served from the second.
  huggingface.co us.aws.cdn.hf.co
  # Base image of heptapedal's application image (specs/015-heptapedal-image-bazel): Google's
  # distroless registry, which serves the layers itself
  gcr.io
  # Helm's release binaries, pinned in MODULE.bazel for heptapedal's chart test
  # (specs/021-heptapedal-web-deploy/research.md, "Found during implementation")
  get.helm.sh
)

# Start from scratch (idempotent: runs on every start). Keep Docker's NAT rules for its internal DNS.
DOCKER_DNS_RULES=$(iptables-save -t nat | grep "127\.0\.0\.11" || true)
# -F does not reset the policies, so from the second run on the curl below would hit DROP. Reset them first.
iptables -P INPUT ACCEPT; iptables -P FORWARD ACCEPT; iptables -P OUTPUT ACCEPT
iptables -F; iptables -X
iptables -t nat -F; iptables -t nat -X
ipset destroy allowed-domains 2>/dev/null || true
if [ -n "$DOCKER_DNS_RULES" ]; then
  iptables -t nat -N DOCKER_OUTPUT 2>/dev/null || true
  iptables -t nat -N DOCKER_POSTROUTING 2>/dev/null || true
  echo "$DOCKER_DNS_RULES" | xargs -L 1 iptables -t nat
fi

# DNS and loopback
iptables -A OUTPUT -p udp --dport 53 -j ACCEPT
iptables -A INPUT -p udp --sport 53 -j ACCEPT
iptables -A OUTPUT -p tcp --dport 53 -j ACCEPT
iptables -A INPUT -p tcp --sport 53 -j ACCEPT
iptables -A INPUT -i lo -j ACCEPT
iptables -A OUTPUT -o lo -j ACCEPT

ipset create allowed-domains hash:net

# GitHub publishes its IP ranges
gh_ranges=$(curl -fsS --connect-timeout 10 --max-time 30 https://api.github.com/meta)
echo "$gh_ranges" | jq -r '(.web + .api + .git)[]' | grep -v ':' | aggregate -q | while read -r cidr; do
  ipset add -exist allowed-domains "$cidr"
done

for domain in "${DOMAINS[@]}"; do
  ips=$(dig +short A "$domain" | grep -E '^[0-9.]+$' || true)
  if [ -z "$ips" ]; then
    echo "WARN: cannot resolve $domain" >&2
    continue
  fi
  while read -r ip; do
    ipset add -exist allowed-domains "$ip"
  done <<< "$ips"
done

# Docker's host-side network (remote connections from an IDE and the like)
HOST_IP=$(ip route | awk '/default/ {print $3; exit}')
HOST_NETWORK=$(echo "$HOST_IP" | sed 's/\.[0-9]*$/.0\/24/')
iptables -A INPUT -s "$HOST_NETWORK" -j ACCEPT
iptables -A OUTPUT -d "$HOST_NETWORK" -j ACCEPT

iptables -P INPUT DROP
iptables -P FORWARD DROP
iptables -P OUTPUT DROP
iptables -A INPUT -m state --state ESTABLISHED,RELATED -j ACCEPT
iptables -A OUTPUT -m state --state ESTABLISHED,RELATED -j ACCEPT
iptables -A OUTPUT -m set --match-set allowed-domains dst -j ACCEPT
# Refuse the rest at once instead of letting it time out
iptables -A OUTPUT -j REJECT --reject-with icmp-admin-prohibited

# Self-check
if curl -fsS --connect-timeout 5 https://example.com >/dev/null 2>&1; then
  echo "ERROR: example.com, which is not allowed, was reachable" >&2; exit 1
fi
curl -fsS --connect-timeout 5 https://api.github.com/zen >/dev/null
echo "firewall: OK ($(ipset list allowed-domains | grep -c '^[0-9]') entries)"
