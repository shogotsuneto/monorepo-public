# Heptapedal

A personal knowledge base of prepared answers to frequently-asked questions —
designed for **job-interview preparation** and **spoken language-test practice**
(speaking sections of exams such as IELTS, TOEFL, OPIc, etc.).

> The name nods to the heptapods of Ted Chiang's *Story of Your Life* — it's a
> store of *your* stories.

The idea is to write your answers once, organize them by topic and language,
and then pull them back up wherever you need them: inside an LLM-powered
coaching session over MCP (the primary surface), or from a browser when you
want to browse, search, and review.

## Data model

Heptapedal splits prepared material into two independent entities, joined many-to-many:

- **Prompts** — questions or speaking-test instructions you might be asked to respond to. A prompt can exist on its own (capture a question you anticipate before any answer is prepared).
- **Stories** — a single *telling* of a prepared answer. The same underlying anecdote told two ways (1-min vs 2-min, formal vs casual) lives as two separate `story` rows; the schema doesn't impose a canonical "anecdote = row" identity. A story can exist on its own (story bank entry not yet mapped to questions).
- **Links** — `prompt_story_links` records which stories can answer which prompts. One story → many prompts ("Australia trip" fits *memorable experience* / *cultural challenge* / *what shaped you*). One prompt → many stories (variants of the same answer).

Both entities carry tags, language, and per-entity pgvector embeddings for semantic similarity search; see `CLAUDE.md` for the dimension-sharding and HNSW conventions.

## Status

Early scaffolding. The CLI (`hepta-cli`) exercises CRUD per entity, linking, and cross-entity similarity search end-to-end against a local Postgres + TEI embedding server. The project is now a Cargo workspace; its core service binary `hepta` runs the three server-side surfaces on one axum process and has a working **web surface entry point** (Leptos full-stack). Web login works (Supabase email/password), and MCP **personal-access-token (PAT) auth** is in (issue at `/tokens`, bearer → `user_id`). The web UI's per-user data — signed-in identity, PAT management, a `/browse` list of all your stories & prompts, and a `/search` similarity-search page over them — runs on Leptos `#[server]` functions mounted at `/api`. The MCP protocol/tools are complete (rmcp); richer browse (tag filter, read/edit) is next.

## Architecture

```
┌──────────────┐        ┌────────────────────────┐
│  MCP client  │──MCP──▶│                        │
│  (LLM host)  │        │   Rust server          │     ┌──────────────┐
└──────────────┘        │   - MCP surface        │────▶│  Postgres    │
                        │   - HTTP API           │     │  + pgvector  │
┌──────────────┐  HTTP  │   - Leptos SSR         │     └──────────────┘
│   Browser    │───────▶│                        │
└──────────────┘        └────────────────────────┘
                                   │
                                   ▼
                            ┌─────────────┐
                            │  Supabase   │  (web login)
                            └─────────────┘
```

**MCP-first.** The MCP interface is the primary surface: an LLM client opens a
session, searches your Q&A by topic or similarity, and uses the retrieved
entries to coach you, drill you, or grade your spoken response. The web UI is
the secondary surface — a viewer over the same data.

### One service process, layered by crate

The three **server-side surfaces** (MCP, HTTP API, Leptos web SSR) run in **one
process** — the `hepta` binary — on top of one shared core. They're split across
workspace crates so that, if a surface later needs to scale or deploy
separately, the split follows a seam already in the code. Deployment-level
concerns stay outside the process: static-asset serving is expected to move to a
dedicated front (an nginx pod, later a CDN) without touching the app.

- **core** (`crates/core`, `hepta-core`) — data access, search, embeddings. Knows
  nothing about MCP or HTTP. Server-only.
- **web** (`crates/app` + `crates/frontend`) — Leptos full-stack UI for
  browsing. `app` is dual-target (SSR + wasm hydration); `frontend` is the wasm
  entry. The split is forced by core's server-only deps: the UI crate pulls
  `hepta-core` in only behind its `ssr` feature, so the browser bundle never
  links it.
- **server functions** (`/api`) — the Leptos web UI's `#[server]` functions
  (per-user data: signed-in identity, PAT management), auto-mounted by
  `leptos_routes_with_context`. Only the Leptos UI calls them; other clients
  use `/v1`.
- **api** (`crates/server`, module) — the JSON API at `/v1`, for clients other
  than the Leptos UI: today the Next.js frontend's server (`web/`), which sends
  the user's Supabase access token as a bearer, checked by the same verifier as
  the web cookie. One route so far, `GET /v1/browse` (what `/browse` shows).
  The chart's public routes leave `/v1` out: it answers only inside the cluster;
  contract in
  [`contracts/core-api.md`](../../specs/019-heptapedal-web-browse/contracts/core-api.md).
  *(implemented)*
- **mcp** (`crates/server`, module) — MCP surface on the official Rust SDK
  (`rmcp` Streamable HTTP) at `/mcp`, PAT-authenticated, exposing the whole
  prompt↔story graph as tools — the **story and prompt write→read loops**
  (`add_*` / `update_*` / `delete_*` / `get_*` for each, plus a cross-kind
  `search`) and the **link** between them (`link_prompt_story` /
  `unlink_prompt_story` / `list_stories_for_prompt` / `list_prompts_for_story`);
  thin adapter over `core`, with tool input schemas derived from the argument
  structs (`schemars`). *(implemented)*
- **auth** (`crates/server`, module) — resolves an inbound request to a
  `user_id` before it reaches `core`. *(web login via Supabase + MCP PAT
  resolution implemented)*

The `hepta` binary (`crates/server`) is the axum process that wires the web
surface and mounts the api/mcp surfaces; `crates/cli` is a separate binary over
the same `core`.

### Components

- **Postgres + pgvector** — primary store. Prompts and stories live in
  independent tables joined many-to-many via `prompt_story_links`; each
  entity has its own per-dimension embedding sibling table
  (`prompt_embeddings_<N>`, `story_embeddings_<N>`). See `CLAUDE.md` for the
  dimension-sharding convention and the symmetric-embedding choice.
- **Leptos SSR (web surface)** — browse-focused UI: list, tag filtering,
  similarity search, read entries. Editing is intentionally minimal; most
  authoring happens either in the web UI's basic editor or via MCP tools
  invoked by an LLM.
- **Embedding pipeline** — for development, a separate
  [HuggingFace TEI](https://github.com/huggingface/text-embeddings-inference)
  container serves `intfloat/multilingual-e5-small` (384 dim) at
  `http://embeddings:80` (`localhost:8080` from the host), with no auth. The
  Rust server talks to it over a thin `Embedder` trait, so swapping in a
  managed provider (OpenAI, Voyage, etc.) or moving to in-process inference
  later requires no schema change — the `embedding_models` table already
  registers each backing model by name and dimension.

### Authentication

User identity and the agent-side identity are **deliberately separate**:

- **Web — Supabase session.** *(implemented — email/password)* Users
  self-register at `/signup` and sign in at `/login` — both self-hosted forms
  that POST to the server. Sign-up is **email-first**: `/signup` takes an email
  only and asks GoTrue to email a confirmation link (no password yet); the link
  lands on `/set-password`, where the address is confirmed and the user chooses a password,
  then is logged in. Sign-in thereafter exchanges the credentials for a Supabase
  session (GoTrue password grant). Forgotten passwords are reset from
  `/forgot-password`, which emails a link (GoTrue's `token_hash` recovery flow)
  back to `/reset-password` where the user sets a new one. Sign-up and reset are
  the **same** server-side email-ownership-proof flow (no client JS): verify a
  single-use `token_hash` → set a password → logged in; both need a Supabase
  email-template setting (see [Run the web server](#run-the-web-server)). On a
  successful sign-in the Supabase access token is stored in an HttpOnly cookie. On every
  request the server
  verifies that JWT against the project's JWKS (ES256 signing keys, fetched and
  cached) and resolves it to a `user_id` (the Supabase user UUID,
  which is also our `users.id`); unauthenticated requests are redirected to
  `/login`. The cookie + verification form a **method-agnostic session layer**:
  adding *Sign in with Google* later means one OAuth callback route that ends by
  setting the same cookie — nothing downstream changes.
- **MCP — user-issued personal access tokens (PATs).** A signed-in user issues
  named PATs at `/tokens` (e.g. "Claude Desktop on laptop"); the plaintext
  (`hep_pat_…`) is shown once. Each PAT is a bearer credential the MCP client
  sends on every request; the server hashes it (SHA-256) and looks it up in
  `personal_access_tokens` to resolve `user_id` (revoked tokens don't resolve;
  `last_used_at` is stamped). The PAT is surface-agnostic — MCP is just the only
  surface that consumes one today. `/mcp` is nested outside the web cookie gate
  and authenticates with the bearer instead. On top of it runs an
  **MCP server** on the official Rust SDK (`rmcp` Streamable HTTP at `/mcp`)
  exposing the whole prompt↔story graph as tools — the **story and
  prompt write→read loops** (`add_*`, `update_*`, `delete_*`, `get_*` for each
  entity, plus a `search` that spans both kinds) and the **link** between them
  (`link_prompt_story`, `unlink_prompt_story`, `list_stories_for_prompt`,
  `list_prompts_for_story`). An agent can manage prompts, stories, and their
  links end-to-end over MCP.

This split reflects the real cardinality: one user owns many MCP-using agents,
and tokens need independent lifecycles (rename, revoke, audit, last-used
tracking) that don't fit a single-user-session model. It also sidesteps the
need to run a JWT issuer of our own — the web side delegates that to Supabase,
and the MCP side doesn't need one.

## In this repository

Heptapedal is one project of a monorepo. Issue numbers in its documents and code are those of the
repository it was imported from (`ORIGIN`).

- **Checks**: Bazel builds, tests and lints the whole project, the browser half included: `bazel test`
  builds the site (the wasm bundle, its script and the stylesheet) and checks it. CI runs the same two
  commands for the whole repository. The Rust toolchain, every crate, wasm-bindgen, Tailwind and
  wasm-opt come with the build.

  ```bash
  bazel test //projects/heptapedal/...
  bazel build --config=lint //projects/heptapedal/...    # clippy + rustfmt (both halves), ESLint (web/)
  ```

- **Next.js frontend**: [`web/`](web/README.md) is the next web UI, built and tested (browser tests
  included) by the same `bazel test`. So far it signs users in and shows `/browse`, getting the data
  from the core's `/v1` through its own server. The Leptos UI stays the served one until the new
  frontend covers it. It has an image of its own, `//projects/heptapedal/web:image`, and an optional
  part of the app's chart, off by default; `make cluster-up WEB=on` in `deploy/` runs it on Kind at
  `http://web.localhost:8088`. To run both locally, start the core (`bazel run //projects/heptapedal:serve`,
  port 3000) and, in another terminal, `bazel run //projects/heptapedal/web:dev` (port 3001), both in
  this directory so that `.envrc` (with `HEPTA_CORE_URL`) is loaded; then open
  `http://localhost:3001/browse`.
- **Image**: `//projects/heptapedal:image` is the application's container image, assembled by Bazel
  from the server, the agent authorization server, the optimized site, the migrations and the `sqlx`
  command, on Linux only; `image_test` checks it against
  [its contract](../../specs/015-heptapedal-image-bazel/contracts/image.md). The local Kubernetes
  setup loads it into a Kind cluster ([`deploy/README.md`](deploy/README.md)).
- **Publishing and releases**: each merge to `main` that changes the application publishes the
  images (the core's and the frontend's) and the chart as a development version; pushing a tag `heptapedal/vX.Y.Z` publishes a
  release ([`deploy/README.md`](deploy/README.md#how-the-app-is-published)). The published build
  uses `--config=release`.
- **Versions**: crate versions and the lockfiles are in the repository's root; after changing one, run
  `tools/repo/repin.sh` (root `README.md`, "Updating a crate").

## Local development

Run the commands below in `projects/heptapedal/`, so that direnv keeps `.envrc` loaded. Cargo finds the
workspace in the repository's root and writes to `target/` there.

### Start Postgres and the embeddings server

```bash
docker compose up -d
```

This runs two containers:

- `postgres` — `pgvector/pgvector:pg17` on `localhost:5432` (host port set by
  `HEPTA_PG_PORT`). On first
  initialization, applies `docker/init.sql` to install required extensions
  (`vector`, `pgcrypto`, `pg_trgm`) and create the application role `app_user`.
- `embeddings` — HuggingFace TEI serving `intfloat/multilingual-e5-small` on
  `localhost:8080` (host port set by `HEPTA_EMBEDDER_PORT`). Built from `docker/embeddings/Dockerfile`, which **bakes the
  model (~470 MB) into the image** so there's no startup download and it works
  offline (the first `docker compose up` builds it; the same image is reused by
  the Kind `embeddings` release). The image is x86_64-only; on Apple Silicon it
  runs under Rosetta (enable in Docker Desktop → Settings → General).

If another project already uses 5432 or 8080, set `HEPTA_PG_PORT` /
`HEPTA_EMBEDDER_PORT` in `.envrc` before `docker compose up`; `.envrc.example`
derives `DATABASE_URL` and `HEPTA_EMBEDDER_URL` from them.

### Environment

```bash
cp .envrc.example .envrc
direnv allow         # or: source .envrc
```

`DATABASE_URL` points at `app_user` (not the `postgres` superuser).

### Migrations

```bash
sqlx migrate run
```

Requires `sqlx-cli`:

```bash
cargo install sqlx-cli --no-default-features --features postgres
```

### Verify the services

```bash
# Postgres
psql "$DATABASE_URL" -c 'select 1;'
psql "$DATABASE_URL" -c '\dt'     # tables
psql "$DATABASE_URL" -c '\dx'     # extensions

# Embeddings server (returns 384 — the vector length)
curl -s http://localhost:8080/embed \
  -H 'Content-Type: application/json' \
  -d '{"inputs": "Tell me about a time you led a team."}' \
  | jq '.[0] | length'
```

### Run the web server

The web surface is a Leptos full-stack app. Bazel builds the server and the site (the wasm bundle,
its script and the stylesheet), then starts the server:

```bash
bazel run //projects/heptapedal:serve          # http://127.0.0.1:3000
```

The server takes its environment from the shell (`.envrc`: `DATABASE_URL`, `SUPABASE_*`, `RUST_LOG`,
…). The site's own settings (`LEPTOS_SITE_ADDR` and the others in
[`contracts/site.md`](../../specs/012-heptapedal-site-bazel/contracts/site.md)) have defaults that a
variable set in the shell overrides. Arguments after `--` go to the server.

- **Build modes**: the default build is unoptimized and the quickest to rebuild; `-c dbg` adds debug
  information; `-c opt` is the release-like build (optimized wasm, minified stylesheet), for example
  `bazel run -c opt //projects/heptapedal:serve`.
- **After a change**: stop the server (Ctrl-C), run the command again, and reload the browser. Bazel
  rebuilds only what changed (about 10 to 20 seconds after a one-line change in a page). There is no
  watch mode; a file watcher such as `watchexec` can wrap the command if you want one.

For a one-command preview (stack + migrations + server) and how to browser-check
the UI against a dedicated dev account, see
[`docs/dev-preview.md`](docs/dev-preview.md) (`scripts/preview.sh`).

Styling is [Tailwind CSS](https://tailwindcss.com) v4 (`style/input.css`); the
build runs Tailwind's standalone command, pinned in the root `MODULE.bazel`, so
there's nothing extra to install (no Node). Repeated utility runs are reused
through Rust — Leptos components and class constants in `crates/app/src/ui.rs` —
rather than `@apply` "semantic classes" in CSS. Dark mode is class-based and
follows your OS preference by default, with a toggle in the header.

The server requires the `SUPABASE_*` env vars (see `.envrc.example`) and a DB,
since visiting `/` redirects to `/login` and authenticates against Supabase. To
try the login flow you need a [Supabase](https://supabase.com) project and a
test user:

1. Create a project; copy `SUPABASE_URL` and the **publishable** key
   (`SUPABASE_PUBLISHABLE_KEY`, Project Settings → API) into your `.envrc`.
   Access tokens are verified against the project's JWKS (ES256), so no JWT
   secret is needed.
2. Get a user: either self-register at `/signup` — which emails you a confirmation
   link that lands on `/set-password` to confirm your address and choose a password
   (email-first sign up; needs the **Confirm signup** template configured, see
   [below](#enabling-email-first-sign-up--password-reset)) — or create one under
   Authentication → Users → *Add user*, which lets you set a password and mark the
   email confirmed immediately (handy for a first login without email setup).
3. Start the server as above, open `/`, and sign in. On success you land on the home
   page; a `users` row is provisioned with `id` equal to the Supabase user's
   UUID. From there, `/browse` lists all your stories & prompts, `/search` runs
   a similarity search over them (needs the TEI server up, since it embeds the
   query), and `/tokens` manages PATs.

#### Enabling email-first sign up + password reset

Both flows are server-side (no client JS), which relies on the emailed link
carrying a server-readable `token_hash` query parameter rather than Supabase's
default URL fragment. That shape is controlled by the **email templates**, so
they need a one-time Supabase config:

1. Paste the **Confirm signup** and **Reset Password** subjects and bodies from
   [`docs/supabase-email-templates.md`](docs/supabase-email-templates.md) into
   **Authentication → Emails → Templates → Confirm signup** / **Reset Password**
   in the dashboard. (Email-first sign up via GoTrue `/otp` `create_user` sends
   the Confirm signup email, verified as `type=signup`.)
2. Under **Authentication → URL Configuration**, set **Site URL** to your app's
   origin (e.g. `http://127.0.0.1:3000` for local dev) — the templates'
   `{{ .SiteURL }}` expands to it — and make sure `/set-password` and
   `/reset-password` are allowed by the **Redirect URLs** list.

Without this, the default template emails a fragment-based link the server can't
read, and the reset page shows "this link is invalid." The request step
(`/forgot-password`) and the link email itself work regardless; only the
server-readable `token_hash` shape depends on the template.

The home page's counter button only responds once the wasm bundle has hydrated,
which confirms the SSR → hydrate pipeline end to end. `/api` hosts the Leptos
`#[server]` functions; the `/mcp` surface is live (see below); a standalone
public REST API is not built yet.

> A plain `cargo build --workspace` builds only the server half: `hepta-app` is
> dual-target, `hepta-frontend` is empty outside wasm, and neither the browser
> bundle nor the styles are made. Use `bazel run //projects/heptapedal:serve` to run the web UI.

The server logs via [`tracing`] (to the terminal of `bazel run`): a
startup line, per-request access logs across every surface (method, path,
status, latency) from one top-level `TraceLayer`, MCP auth outcomes, and rmcp's
own protocol events. Tune verbosity with `RUST_LOG` (e.g.
`RUST_LOG=hepta=debug,tower_http=debug`); with it unset a dev-friendly default
applies.

[`tracing`]: https://docs.rs/tracing

### Connect an MCP client (Claude Code)

The `/mcp` surface speaks MCP (rmcp Streamable HTTP) and exposes the prompt↔story
graph as tools: the story and prompt write→read loops (`add_*`, `update_*`,
`delete_*`, `get_*` for each entity, plus a cross-kind `search`) and the link
between them (`link_prompt_story`, `unlink_prompt_story`,
`list_stories_for_prompt`, `list_prompts_for_story`). Any MCP client that
supports HTTP transport can use it; the steps below are for
[Claude Code](https://claude.com/claude-code).

Prerequisites: the web server is running (see above) and the
embeddings server is up (`docker compose up -d`) — writes and `search` both
embed.

1. **Issue a personal access token.** Sign in to the web UI, open
   [`/tokens`](http://127.0.0.1:3000/tokens), and create one (name it e.g.
   "Claude Code"). The plaintext (`hep_pat_…`) is shown **once** — copy it.
2. **Put it in your environment.** Add it to your `.envrc` (gitignored) and
   reload:

   ```bash
   echo 'export HEPTA_PAT=hep_pat_…' >> .envrc
   direnv allow
   ```

3. **Set up `.mcp.json`.** Copy the template and edit if needed — the real file
   is gitignored, so no secret ever lands in version control:

   ```bash
   cp .mcp.json.example .mcp.json
   ```

   [`.mcp.json.example`](.mcp.json.example) points Claude Code at the local
   server and reads the token from `${HEPTA_PAT}` (plus a `heptapedal-kind`
   entry for the Kind stack on `:8088`, via `${HEPTA_PAT_KIND}` — delete it if
   you're not running that):

   ```json
   {
     "mcpServers": {
       "heptapedal": {
         "type": "http",
         "url": "http://127.0.0.1:3000/mcp",
         "headers": { "Authorization": "Bearer ${HEPTA_PAT}" }
       }
     }
   }
   ```

   Launch `claude` from `projects/heptapedal/` (so `direnv` has loaded `HEPTA_PAT`),
   approve the `heptapedal` server when prompted, and confirm it's connected with
   the `/mcp` command. Then try: *"add a story about a time I handled a missed
   deadline"*, followed later by *"search my stories about deadlines"*.

Equivalent one-liner instead of the file:

```bash
claude mcp add --transport http heptapedal http://127.0.0.1:3000/mcp \
  --header "Authorization: Bearer $HEPTA_PAT"
```

Tokens are listed and revoked from the same `/tokens` page; a revoked token stops
resolving immediately.

### Smoke tests

`crates/smoke` holds black-box tests that run against a *running* deployment —
the local server, the Kind stack, or production — chosen by `HEPTA_TEST_URL`.
Run them after a release or a config change to see whether the deployment
works from the outside.

```bash
# Everything, against the Kind stack
HEPTA_TEST_URL=http://localhost:8088 \
HEPTA_TEST_PAT="$HEPTA_PAT_KIND" \
HEPTA_TEST_EMAIL="$HEPTA_DEV_EMAIL" HEPTA_TEST_PASSWORD="$HEPTA_DEV_PASSWORD" \
  cargo test -p hepta-smoke -- --ignored

# Only the checks that need no credentials (safe anywhere)
HEPTA_TEST_URL=https://heptapedal.com cargo test -p hepta-smoke -- --ignored public_
```

The tests are `#[ignore]`d, so neither `bazel test` nor a plain `cargo test` runs them. Groups by
name: `public_` (no credentials), `mcp_` (needs a PAT; `mcp_story_round_trip`
adds one story and deletes it), `login_` (needs an account, and bot protection
off on the target).

Smoke tests use an HTTP client and check what the server promises: status
codes, headers, redirects, cookies, `/mcp`, the OAuth documents. Tests that
need a real browser — forms, the bot check, issuing a token, the consent page
— are a separate suite, **e2e**, which will live with the web frontend and read
the same `HEPTA_TEST_*` variables. The rule is at the top of
`crates/smoke/tests/smoke.rs`.

### Try it out (CLI)

```bash
export HEPTA_USER_ID=$(uuidgen | tr A-Z a-z)   # add to .envrc to persist
cargo build -p hepta-cli
../../target/debug/hepta-cli init

# Capture a question you might be asked (no answer yet)
../../target/debug/hepta-cli prompt add "Tell me about a time you failed" \
    --tag interview --tag behavioral

# Bank a story
SID=$(../../target/debug/hepta-cli story add \
    "When I led a 5-engineer payment-service team, we missed a deadline because..." \
    --tag leadership --tag failure | awk '{print $3}')

# Link them
PID=$(../../target/debug/hepta-cli prompt list --limit 1 | awk '{print $1}')
../../target/debug/hepta-cli link "$PID" "$SID" --notes "Use the deadline-miss angle"

# Search across both kinds — returns prompts AND stories
../../target/debug/hepta-cli search "failure and recovery"

# JSON shape (the same envelope the future MCP `search` tool will return)
../../target/debug/hepta-cli search "failure and recovery" --json

# Drill down from a search hit to the linked counterparts.
# Given a prompt id returned from search, list the stories prepared for it:
../../target/debug/hepta-cli prompt links "$PID"
# story 614b046a-d188-4a5e-b7b7-a6e448dc3686  // Use the deadline-miss angle

# And read the full story text:
../../target/debug/hepta-cli story get "$SID"

# Same path in reverse — given a story, see which prompts it answers:
../../target/debug/hepta-cli story links "$SID"
```

The drill-down chain (`search` → `prompt links <id>` → `story get <id>`, or symmetrically
through `story links`) is the same path an MCP agent will take: search returns a list of
hits, then per-id follow-up tools fetch the linked counterparts on demand. The CLI surface
mirrors that flow so behaviour verified here translates directly to the agent.
