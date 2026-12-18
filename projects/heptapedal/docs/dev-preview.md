# Local browser preview

How to run the web UI locally and visually verify it in a browser — the loop for
reviewing UI changes (nav, dashboard, pages) before they ship. Also what Claude
Code uses to check its own UI work.

Commands run in `projects/heptapedal/`.

## One-time setup

- Docker (Desktop), with Rosetta amd64 emulation on for the TEI image (Apple
  Silicon — see `docker-compose.yaml`).
- `cargo install sqlx-cli --no-default-features --features postgres`
- Bazel (through `mise`, as for the rest of the repository); it brings the Rust toolchain,
  wasm-bindgen, Tailwind and wasm-opt itself
- `cp .envrc.example .envrc`, fill it in, then `direnv allow` (or `source .envrc`).
- The dev/test account (below) filled into `.envrc`.

## Run it

```bash
scripts/preview.sh
```

Brings up Postgres + TEI embeddings (docker compose), applies migrations, and
starts `bazel run //projects/heptapedal:serve`. Open **http://127.0.0.1:3000**. Stop with Ctrl-C;
tear the stack down with `docker compose down` (add `-v` to also wipe the DB).

## The dev/test account

Browser preview needs a signed-in session, so we use a **dedicated test
account** — separate from any personal account — that already has some material
to look at:

- Email and password: **only** in your gitignored `.envrc`, as
  `HEPTA_DEV_EMAIL` / `HEPTA_DEV_PASSWORD`. See `.envrc.example`.

Credential rules:

- **Never commit it** (`.envrc` is gitignored) and **never paste it in chat, a
  PR, or an issue.** Put it in `.envrc` directly.
- It's consumed **only** by the preview login step below — the `hepta` server
  itself never reads `HEPTA_DEV_*`.
- It's a throwaway test identity: if it ever leaks, rotate the password in
  Supabase (Authentication → Users) and update `.envrc`.

## Verifying in the browser (Claude Code)

With the server running (`scripts/preview.sh`), Claude drives Chrome via the
`claude-in-chrome` tooling:

1. Open `http://127.0.0.1:3000`. Not signed in → it redirects to `/login`.
2. Sign in with `$HEPTA_DEV_EMAIL` / `$HEPTA_DEV_PASSWORD` **read from the
   environment** (not from this doc) — the values are not echoed into the
   transcript.
3. Land on the dashboard; navigate Browse / Practice / Search / Tokens and
   screenshot what's being reviewed.

To confirm the app is up before driving the browser:

```bash
curl -sI http://127.0.0.1:3000/login | head -1   # expect: HTTP/1.1 200 OK
```

Note: `/search`, `/browse` writes, and `/mcp` embed through TEI, so those need
the embeddings container healthy (`curl -s localhost:8080/health`). The nav and
dashboard don't embed and work without it.
