#!/usr/bin/env bash
# Boot the local stack + web server for a browser preview of the web UI.
# One command: Postgres (pgvector) + TEI embeddings via docker compose,
# migrations, then `bazel run //projects/heptapedal:serve` on http://127.0.0.1:3000.
#
# Prereqs (one-time): docker, sqlx-cli, Bazel (mise), and a
# configured .envrc (copy from .envrc.example, then `direnv allow`). See
# docs/dev-preview.md.
set -euo pipefail

cd "$(dirname "$0")/.."

: "${DATABASE_URL:?DATABASE_URL not set — run 'direnv allow' (or 'source .envrc') first}"

echo "› bringing up Postgres + TEI embeddings (docker compose)…"
docker compose up -d

echo "› waiting for Postgres to accept connections…"
for _ in $(seq 1 30); do
  if docker compose exec -T postgres pg_isready -U postgres -d hepta >/dev/null 2>&1; then
    break
  fi
  sleep 1
done

echo "› applying migrations…"
sqlx migrate run

echo "› building and starting the web server on http://127.0.0.1:3000 (Ctrl-C to stop)…"
# No watch mode: after a change, stop it and run this again (specs/012-heptapedal-site-bazel).
exec bazel run //projects/heptapedal:serve
