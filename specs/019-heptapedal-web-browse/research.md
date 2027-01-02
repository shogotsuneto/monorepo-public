# Research: Sign In and Browse on heptapedal's Next Frontend

Decisions made while planning, with the alternatives. All open to change.

## R1. The core's read API: `GET /v1/browse` on the `hepta` process

**Decision**: a new axum router in `crates/server/src/api/`, nested at `/v1` beside `/mcp`, outside
the web cookie gate. One route, `GET /v1/browse`, answering JSON with the user's stories, prompts and
links ([contracts/core-api.md](contracts/core-api.md)). The handler calls the same `hepta-core`
functions as the Leptos `browse_all` server function (`list_stories`, `list_prompts` with the same
limit of 1000, `list_links`).

**Rationale**: the core's data access already lives in `hepta-core`; the `hepta` process already
serves the other non-Leptos surface (`/mcp`) the same way, so a second one follows the existing seam.
A versioned prefix lets a later breaking change live beside the old one while the frontend moves.

**Alternatives considered**:

- Calling the Leptos server functions at `/api` from Next.js: they are Leptos-internal (encoded per
  Leptos version, cookie-authenticated), not a stable API (spec FR-008).
- A separate Rust binary for the API: more to run locally and deploy, for no gain while one process
  serves every surface (heptapedal README, "One service process").
- GraphQL, gRPC or tRPC-style RPC: one read endpoint does not justify a schema toolchain; plain JSON
  over HTTP is what both sides speak without new dependencies.

**The earlier direction on a public API** (heptapedal README before this change: "A public REST API,
if ever wanted, would live separately (e.g. a subdomain) rather than share this prefix"): it does not
apply here, and it is not dropped. `/v1` is for the frontend's server, not the public API that sentence
meant; where such an API would live stays open (the maintainer's answer in the review of #38).
Not hidden, though: the chart's ingress sends every path to the `hepta` process, so wherever that
process is deployed, `/v1` answers from outside too, behind the same bearer check as `/mcp`, and a
valid token reads only its own user's entries, as the Leptos `/browse` does. Whether a deployment keeps
`/v1` to the frontend's server (routing, network policy) is left to the spec that deploys the frontend
(issue 43).

## R2. The API's credential: the Supabase access token as a bearer, verified by the existing `Verifier`

**Decision**: `Authorization: Bearer <Supabase access token>`. The server verifies it with the same
`auth::session::Verifier` that checks the Leptos cookie (JWKS, ES256/RS256 only, issuer, audience
`authenticated`, expiry, no OAuth `client_id`). `Verifier` gains a public method that verifies a raw
token (today `verify` is private and reached through the cookie). A missing or bad token gets `401`
with `WWW-Authenticate: Bearer` and no data.

**Rationale**: the frontend holds a Supabase session, and the core already trusts Supabase tokens;
the user is the token's `sub`, so the API cannot be asked for another user's data (FR-007). No new
secret is shared between the frontend and the core.

**Alternatives considered**:

- A shared secret between the frontend and the core, with the user id in a header: a new secret to
  hand out and rotate, and a frontend bug could read any user's data.
- Personal access tokens (as for MCP): they are issued by a signed-in user for an agent, not for
  their own browser session.
- Exchanging the Supabase token for a core-issued token: a token issuer of our own, which the
  heptapedal README deliberately avoids.

## R3. Sign-in on the frontend: a server action calling GoTrue's password grant, no Supabase library

**Decision**: `/login` is a page with a plain `<form>` whose action is a Next server action. It posts
`{email, password}` to `{SUPABASE_URL}/auth/v1/token?grant_type=password` with the publishable key in
the `apikey` header (as `crates/server/src/auth/password.rs` does), keeps `access_token` in a cookie
and redirects to `next` (only a path starting with one `/`; anything else becomes `/browse`). A
refused grant (`400`) redirects to `/login?error=credentials`; an unreachable Supabase or any other
answer to `/login?error=unavailable`. The password goes nowhere else and is not logged.

**Rationale**: the same exchange the Leptos side already makes, in a few lines of `fetch`; the form
works without JavaScript in the browser (server actions post a normal form); no new npm dependency
(constitution II stays simple).

**Alternatives considered**:

- `@supabase/ssr` and `@supabase/supabase-js`: they bring a browser client, refresh handling and
  their own cookie format, more than a password grant needs; a later spec can adopt them if refresh
  or other providers need them.
- A Next route handler (`app/login/route.ts`) instead of a server action: equivalent, but the action
  keeps the form and its handling in one place and gets Next's built-in CSRF protection for actions
  (origin check).

## R4. The frontend's session cookie

**Decision**: the access token only (no refresh token), in a cookie set by the server:
`HttpOnly`, `SameSite=Lax`, `Path=/`, `Max-Age` = the grant's `expires_in`. Its name follows the
Leptos convention with its own stem: `__Host-hepta_web_session` with `Secure` (the default), or
`hepta_web_session` when `HEPTA_COOKIE_SECURE` is `false` or `0` (local plain http, where browsers
reject `__Host-` without `Secure`). Sign-out is a server action on `/browse` that deletes the cookie
and redirects to `/login`; it does not call Supabase (spec FR-010, as the Leptos sign-out).

**Rationale**: the same lifetime and protections as the Leptos session (spec Assumptions). A name of
its own because cookies are per host, not per port: on `localhost` the Leptos UI and the frontend
would otherwise overwrite each other's session.

**Alternatives considered**: keeping the refresh token too (longer sessions, but a long-lived
credential in a cookie and a refresh flow to test, deferred); sharing the Leptos cookie (same-origin
deployment, still open).

## R5. Where the frontend checks the session

**Decision**: the `/browse` page is a server component. It reads the cookie; with none it redirects
to `/login?next=/browse`. With one it calls the core (R1) from the server, with `cache: "no-store"`.
A `401` from the core redirects to `/login?next=/browse` (the cookie is replaced at the next sign-in;
a server component cannot delete it). Any other failure (core unreachable, `5xx`, an answer that is
not the contract's shape) renders a short error message on the page. No Next middleware.

**Rationale**: the core is the one that decides whether a token is valid (expired, rotated keys),
so the frontend does not verify the token itself; one place to check, one place to fail.

**Alternatives considered**: verifying the JWT in Next middleware as well (a second JWKS client and
key cache to keep equal to the core's); a middleware that only checks the cookie's presence (no gain
over the page's own check while there is one protected page).

## R6. The frontend server's settings

**Decision**: read at request time from the server's environment, never with a `NEXT_PUBLIC_`
prefix, so none reaches the browser bundle:

| Variable | Use | Local value |
|---|---|---|
| `SUPABASE_URL` | GoTrue's base | already in heptapedal's `.envrc` |
| `SUPABASE_PUBLISHABLE_KEY` | `apikey` header | already in heptapedal's `.envrc` |
| `HEPTA_CORE_URL` | the core's base, for `/v1/browse` | new in `.envrc.example`: `http://127.0.0.1:3000` |
| `HEPTA_COOKIE_SECURE` | cookie name and `Secure` (R4) | already in heptapedal's `.envrc` |

A missing required variable makes the page render the error message and logs which one is missing
(its name, never a value).

**Rationale**: the same names the `hepta` server reads, so direnv in `projects/heptapedal/` (whose
`.envrc` also covers `web/`) gives both processes the same Supabase project; one new setting.

## R7. Ports for local development

**Decision**: `bazel run //projects/heptapedal/web:dev` serves on port 3001 (`next dev --port 3001`);
the core stays on 3000 (`bazel run //projects/heptapedal:serve`).

**Rationale**: both default to 3000. The browser tests are unaffected: they pick a free port (spec
017, R7).

## R8. The browser test's stand-ins

**Decision**: `e2e/setup.ts` starts two small Node HTTP servers on free ports before starting the
production build, and sets `SUPABASE_URL`, `SUPABASE_PUBLISHABLE_KEY`, `HEPTA_CORE_URL` and
`HEPTA_COOKIE_SECURE=false` (plain http in the test) for it:

- a fake GoTrue (`e2e/fake-supabase.ts`): `POST /auth/v1/token?grant_type=password` accepts one test
  account and one password, requires the test `apikey`, and answers an opaque test token; anything
  else is `400 invalid_grant`.
- a fake core (`e2e/fake-core.ts`): `GET /v1/browse` answers the fixture
  (`e2e/fixture.ts`: stories and prompts in two scripts, a link with a note, one link whose story is
  missing, one account with no entries) for the token it knows, and `401` for any other.

The tests: unauthenticated redirect, sign-in to the list, the list's content against the fixture,
empty list, wrong password, expired session (a cookie with a token the fake core refuses), sign-out,
and the error message when the fake core answers `500`.

**Rationale**: no network, Supabase project or database in `bazel test` (spec FR-012); the fakes
follow [contracts/core-api.md](contracts/core-api.md) and GoTrue's answer as the Leptos side reads it,
and the Rust tests (R9) check the real core against the same contract.

**Alternatives considered**: running the real `hepta` binary in the browser test (needs Postgres and
Supabase's JWKS, so a database in the test and a fake JWKS with signed tokens: much heavier for the
same coverage of the frontend); Playwright's request interception (it sees only the browser's
requests, and these calls are made by the frontend's server).

## R9. The core API's tests

**Decision**: `hepta_test` (`crates/server`) calls the `/v1` router in-process (`tower::ServiceExt`)
with tokens signed by the test keys already in `auth::agent::tests`: no token, a malformed one, one
signed by an unknown key, an expired one, one with an OAuth `client_id` → `401` without data; a valid
one → `200` with the contract's shape, for the token's user. The data source is a trait the handler
takes (`BrowseSource`), implemented over `PgPool` in the server and by an in-memory fake in the tests
that records which user it was asked for.

**Rationale**: the server's tests have no database today; the SQL that scopes rows to a user is
`hepta-core`'s and unchanged, already used by the Leptos page. The maintainer's host check exercises
the real database (spec SC-002).

**Alternatives considered**: a Postgres in the Bazel test (a new test dependency the project does
not have yet; worth its own spec when core tests need it).

## R10. Placeholder home page

**Decision**: the home page's navigation gets one link, "Browse", to `/browse`, and its end-to-end
check (spec 017) now accepts `/` or `/browse`.

**Rationale**: the page exists now; spec 017 left links to each feature's own spec.

## Found during implementation

- **The stand-ins fail by account, not by a switch** (R8, tasks T003–T004). The plan had the tests
  flip a switch in the fake core or the fake GoTrue to make them answer `500`. The fakes run in
  Playwright's main process and the tests in its workers, so a switch would need a control endpoint
  and would be shared by tests running at the same time. Instead, one fixture account makes the fake
  GoTrue fail and another one's token makes the fake core fail: no state, nothing to reset.
- **The test server tells Next its own address** (`e2e/server.ts`). A server action that ends in a
  redirect has Next render the target through an internal request; a custom server that does not pass
  `hostname` and `port` to `next()` sends it to `localhost:3000`, which failed with `ECONNREFUSED`
  (the page still worked, but only by falling back). The server now listens first, on its free port,
  and then creates the app with that address. `next dev` and `next start` know their address already.
- **Next's route announcer is also an `alert`**. The tests look for the page's own message inside
  `main`.
- **The host block stops the servers' children** (quickstart section 4). Stopping `bazel run` left
  `next-server` running on port 3001 when the block was tried in the container; each server now gets
  a process group of its own (`set -m`), and the block stops the group. It also no longer ends early
  when an answer cannot be read.

## Found after the pull request was ready

In the maintainer's host check on macOS (quickstart section 4):

- **The block says what it waits for.** It waited for the two servers without printing anything and
  showed the log paths only in its results, so it looked stopped after `docker compose up`. It now
  prints the log paths first, the address it waits for, and the end of a log when a server does not
  answer; each request gives up after 10 seconds, so a server that never answers cannot hang it.
- **It waits for Postgres before starting the core.** A Postgres that compose has just started takes
  a few seconds to accept connections, and the core stops if it cannot connect.
- **Compose runs under `direnv exec`.** A pasted block does not load `.envrc`, so a plain
  `docker compose` published Postgres on its default port 5432 while `DATABASE_URL` named the port
  `.envrc` sets (`HEPTA_PG_PORT`); the core's "failed to connect to Postgres" came from that.
- **The block loads no data.** The comparison needs a few of the person's own entries; the maintainer
  chose to load them with a script of their own, outside the repository, not in the block.

In the review:

- **`next` is parsed, not matched against patterns** (`app/login/actions.ts`). The check refused
  `//…` and `/\…` but let `/<tab>/example.com` through, which a browser reads as `//example.com`,
  because it drops tabs and newlines in a URL. The value is now parsed against a placeholder origin
  and kept (path and query) only if the origin stays the same. Rejected: adding the tab and newline
  to the pattern, which leaves the next such form open.
- **`?error=` looks up own keys only** (`app/login/page.tsx`). `?error=constructor` and other names
  of `Object.prototype` found a function in the messages object and made the page fail.
- **Requests to Supabase and the core give up after 10 seconds** (`AbortSignal.timeout`), ending in
  the same result as no connection: `error=unavailable` on sign-in, the error message on `/browse`.
  The plan set no limit either way.
- **`lib/core.ts` and `lib/settings.ts` import `server-only`**, so importing them from client code
  fails the build instead of depending on a comment (`lib/session.ts` is held to the server by
  `next/headers`). It is a new npm package in the catalog (`server-only` 0.0.1, no dependencies).
- **The core's failure cases are all tested.** Besides an error answer, the browser tests now cover
  an answer off the contract's shape (a story's tags as a string) and a dropped connection, each by a
  fixture account. A missing required setting is still untested: the settings are set once for the
  whole test run (`e2e/setup.ts`), and `lib/` has no unit tests.
- **Sign-in has no bot check**, where the Leptos `/login` has Turnstile. Nothing is exposed while the
  frontend runs only locally; before it is reachable from outside, its sign-in needs a bot check or a
  limit of its own (issue #42, `web/README.md`).

