# Agent OAuth (ChatGPT → `/mcp`)

A quick-recall map of how MCP clients that only speak OAuth (ChatGPT web) get
access to hepta's `/mcp`. Design discussion and decisions: issue #84. Work
landed in small PRs on `feat/agent-oauth`; [status](#status) at the bottom.

**One-line summary:** a separate OAuth 2.1 authorization server, **agent-auth**,
issues JWT access tokens for `/mcp`. It never authenticates users itself.
hepta's consent page forwards the signed-in user's Supabase JWT to it, and
Supabase is the trust anchor.

## Components

```mermaid
flowchart LR
    subgraph client["MCP client (ChatGPT)"]
        C[ChatGPT backend]
        B[User's browser]
    end

    subgraph hepta["hepta — heptapedal.com"]
        MCP["/mcp<br/>(PAT or agent JWT)"]
        PRM["/.well-known/oauth-protected-resource/mcp"]
        CONSENT["/oauth/consent page"]
        CONN["/connections page"]
    end

    subgraph aa["agent-auth — agent-auth.heptapedal.com"]
        META["/.well-known/oauth-authorization-server<br/>/.well-known/jwks.json"]
        AUTHZ["/authorize"]
        API["/authorizations/{id}<br/>approve / deny"]
        GRANTS["/grants<br/>list / revoke"]
        TOKEN["/token"]
    end

    SB[(Supabase Auth)]
    subgraph pg["Postgres instance"]
        DBH[(db: hepta<br/>role app_user)]
        DBA[(db: agent_auth<br/>role agent_auth_user)]
    end

    C -->|discover| PRM
    C -->|discover| META
    B -->|redirect| AUTHZ
    AUTHZ -->|303| CONSENT
    CONSENT -->|in-cluster<br/>Bearer = Supabase JWT| API
    CONN -->|in-cluster<br/>Bearer = Supabase JWT| GRANTS
    C -->|code + PKCE verifier| TOKEN
    C -->|Bearer = access JWT| MCP
    API -->|verify via JWKS| SB
    MCP -.->|verify via JWKS| META
    hepta --- DBH
    aa --- DBA
```

The two services share **no database and no secret**. They share one Postgres
instance, but each has its own database and role, and `CONNECT` is revoked
from `PUBLIC`. The only shared code is `hepta-jwks`, a domain-free JWKS cache.
Only the metadata, `/authorize`, and `/token` are public. The consent and
grants APIs are reached by hepta alone, over the in-cluster Service (see
[Deploying](#deploying)).

## Who trusts what

| Verifier | Verifies | Against | Checks |
|---|---|---|---|
| agent-auth consent and grants APIs | the user's Supabase JWT | Supabase JWKS | ES256/RS256, `iss = {project}/auth/v1`, `aud = authenticated`, no `client_id` claim |
| hepta `/mcp` | agent-auth access JWT | agent-auth JWKS | `typ = at+jwt`, `iss` ∈ `HEPTA_AGENT_AUTH_ISSUERS`, `aud = HEPTA_MCP_RESOURCE`, `exp` |
| hepta `/mcp` | PAT `hep_pat_…` | `personal_access_tokens` (SHA-256) | unchanged |

`/mcp` tells the two apart by the `hep_pat_` prefix. An agent token is taken
only with OAuth on. A refused token gets `401` with `error="invalid_token"`
added to the challenge, a missing one gets the plain challenge. hepta fetches
each issuer's keys from `{issuer}/.well-known/jwks.json` (agent-auth's fixed
path), not from the AS metadata. There is no `ensure_user` on this path: a
token implies an approval on hepta, which needed a session, and every
session path already provisions the user.
| ChatGPT | the authorization response | AS metadata | `iss` = metadata `issuer` (RFC 9207) |
| agent-auth `/authorize` | the client | its CIMD document (`client_id` URL) | host allowlist, SSRF-hardened fetch, `redirect_uri` exact match |

There are two different "issuers", so don't mix them up:

- **Supabase's issuer** (`…supabase.co/auth/v1`) is what agent-auth *checks* on
  user tokens.
- **agent-auth's issuer** (`AGENT_AUTH_ISSUER`) is what agent-auth *claims*.
  It appears in the metadata, as `iss=` on redirects, and as `iss` in access
  tokens.

## The flow

```mermaid
sequenceDiagram
    autonumber
    participant C as ChatGPT
    participant B as Browser
    participant H as hepta
    participant A as agent-auth
    participant S as Supabase

    rect rgba(128,128,128,0.08)
    Note over C,A: Discovery
    C->>H: POST /mcp (no token)
    H-->>C: 401 WWW-Authenticate: Bearer resource_metadata=".../oauth-protected-resource/mcp"
    C->>H: GET PRM
    H-->>C: resource, authorization_servers=[agent-auth], scopes read/write
    C->>A: GET /.well-known/oauth-authorization-server
    A-->>C: endpoints, S256, client_id_metadata_document_supported
    end

    rect rgba(128,128,128,0.08)
    Note over C,S: Authorization (browser)
    C->>B: open /authorize?client_id=<CIMD URL>&redirect_uri&code_challenge&scope&resource&state
    B->>A: GET /authorize
    A->>C: GET client_id URL (CIMD, pinned DNS, no redirects)
    A->>A: validate, INSERT pending_authorizations (10 min)
    A-->>B: 303 → hepta /oauth/consent?authorization_id=…
    B->>H: GET /oauth/consent (session cookie, or → /login?next=… if signed out)
    H->>A: GET /authorizations/{id} (Bearer Supabase JWT)
    A->>S: JWKS (cached)
    A-->>H: client_id, client_name, redirect_uri, scopes
    H-->>B: consent screen
    B->>H: POST /oauth/consent/decision (approve)
    H->>A: POST /authorizations/{id}/approve (Bearer Supabase JWT)
    A->>A: tx: DELETE pending + INSERT authorization_codes (60 s, hashed)
    A-->>H: {"redirect_to": redirect_uri?code&state&iss}
    H-->>B: 303 redirect_to
    B->>C: redirect_uri?code&state&iss
    end

    rect rgba(128,128,128,0.08)
    Note over C,A: Token, and use
    C->>A: POST /token (code, code_verifier, client_id, resource)
    A->>A: DELETE code, check client + PKCE, INSERT grant if offline_access
    A-->>C: access JWT (at+jwt, aud=/mcp, 10 min) [+ refresh token]
    C->>H: POST /mcp (Bearer access JWT)
    H->>A: JWKS (cached)
    H-->>C: tool results (only tools its scopes allow)
    C->>A: POST /token (refresh_token, client_id)
    A->>A: mark used, INSERT successor (reuse of a used one revokes the grant, bar a prompt retry)
    A-->>C: new access JWT + new refresh token
    end
```

Deny follows the same path: `POST …/deny` returns `redirect_to` with
`error=access_denied`.

Errors before the client and its `redirect_uri` are verified are a plain `400`
page on agent-auth, never a redirect, so it can't be used as an open redirector.

## agent-auth's data

All of it lives in the `agent_auth` database
(`crates/agent-auth/migrations`, migrated with
`sqlx migrate run --source crates/agent-auth/migrations`).

| Table | Created by | Consumed by | Lifetime | Notes |
|---|---|---|---|---|
| `pending_authorizations` | `/authorize` | approve / deny (deleted) | 10 min | The id is a **bearer secret** (256-bit, single use). No user binding, by decision. |
| `authorization_codes` | approve | `/token` (deleted on any attempt) | 60 s | SHA-256 only; carries `user_id` (Supabase `sub`) |
| `grants` | `/token`, only with `offline_access` | `/connections` disconnect | while a refresh token lives | One connected app. "Connected apps" live here, not in hepta. |
| `refresh_tokens` | `/token` (code or refresh) | the next refresh | 30 days, renewed on each rotation | SHA-256 only. Used ones are kept until expiry so reuse is detected, which revokes the whole grant. A used token presented again within 60 s of its first use, while its successor is still unused, is a retry (lost response): it gets a new successor and the unreceived one is marked used. |

hepta's `/connections` page lists and disconnects grants through
agent-auth's `GET /grants` and `DELETE /grants/{id}`. These are
authenticated with the user's Supabase JWT, like the consent API, and scoped
to that user. Only grants with a live refresh token are listed. `/tokens`
(PATs) and `/connections` link to each other, and are independent: revoking
on one doesn't touch the other.

Access JWTs last 10 minutes and can't be revoked. Revoking a grant takes
effect at the client's next refresh, so within 10 minutes.

A code without `offline_access` yields a lone access token and no grant.
A client that registers the `refresh_token` grant always gets
`offline_access` on its consent page, whatever it requested.
Each code exchange makes a new grant, so connecting twice lists two.

## Config that must line up

| agent-auth | hepta | Must be |
|---|---|---|
| `AGENT_AUTH_ISSUER` | `HEPTA_AGENT_AUTH_ISSUERS` (first is advertised) | contained in |
| `AGENT_AUTH_RESOURCE` | `HEPTA_MCP_RESOURCE` | **identical strings** (token `aud`) |
| `AGENT_AUTH_CONSENT_URL` | hepta's `/oauth/consent` URL | the page that exists |
| `AGENT_AUTH_SUPABASE_URL` | `SUPABASE_URL` | same project |

Other agent-auth config: `AGENT_AUTH_SIGNING_KEY` (P-256 PKCS#8 PEM; its
RFC 7638 thumbprint is the `kid`), `AGENT_AUTH_DATABASE_URL`,
`AGENT_AUTH_ALLOWED_CLIENT_HOSTS` (an empty allowlist refuses everyone, and the
refused `client_id` is logged), `AGENT_AUTH_CIMD_ALLOW_PRIVATE` (dev only),
and the `/authorize` rate limit: `AGENT_AUTH_AUTHORIZE_PER_MINUTE` (per client
address, default 30, 0 = off) with `AGENT_AUTH_TRUSTED_PROXY_HOPS` (how many
proxies append to `X-Forwarded-For`; default 0, the chart sets 1). The debug
line `rate limit key` shows which address a request was counted against, which
is how to check the hop count on a new deployment.
Local values are in `.envrc.example`. On hepta's side,
`HEPTA_AGENT_AUTH_INTERNAL_URL` (optional) is where hepta itself calls the
current issuer, for the consent and grants APIs and the JWKS; what clients see
and tokens carry stays the issuer.

Unset `HEPTA_MCP_RESOURCE` / `HEPTA_AGENT_AUTH_ISSUERS` turns OAuth off. `/mcp`
then behaves as PAT-only, with a bare `Bearer` challenge and no PRM.

## Previewing the consent page locally

`/authorize` needs an https CIMD `client_id` on a public host, so the flow
can't start from localhost. `scripts/dev-consent.sh` skips that step: it
inserts the row `/authorize` would have stored and prints the consent URL.
Everything after that is real, including the page, the consent API, and
approve / deny.

```bash
docker compose up -d
cargo run -p hepta-agent-auth      # terminal 1, :3100
scripts/preview.sh                 # terminal 2, :3000
scripts/dev-consent.sh             # prints http://localhost:3000/oauth/consent?authorization_id=…
scripts/dev-consent.sh "read write offline_access"   # other scopes
```

- Open the URL. If you're signed out, you go to login and come back.
- The URL's host comes from `AGENT_AUTH_CONSENT_URL` (`localhost`). The
  session cookie is per host, so sign in on `localhost`, not `127.0.0.1`.
- Each URL works once and expires after 10 minutes. Run the script again for a
  new one.
- **Allow** sends you to hepta's `/dev-oauth-callback?code=…&state=…&iss=…`.
  That page is a 404, but the address bar shows the response. **Deny** adds
  `error=access_denied` instead.
- The stored PKCE challenge is RFC 7636's example. Redeem the code within 60
  seconds with its verifier:

  ```bash
  curl -s localhost:3100/token -d grant_type=authorization_code \
    --data-urlencode code=… --data-urlencode client_id=https://chatgpt.com/oauth/client.json \
    -d code_verifier=dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk
  ```
- To see other clients, set `DEV_CONSENT_CLIENT_ID`, `DEV_CONSENT_CLIENT_NAME`
  (empty means no name, so the host becomes the title), or
  `DEV_CONSENT_REDIRECT_URI`.

## Deploying

The `heptapedal-app` chart runs agent-auth too, from the same image (it ships
`/app/hepta-agent-auth` and `/app/agent-auth/migrations`), when
`oauth.enabled`. One `oauth` block feeds both sides, so the variables in
[Config that must line up](#config-that-must-line-up) can't drift:

```yaml
oauth:
  enabled: true
  resource: https://heptapedal.com/mcp        # HEPTA_MCP_RESOURCE = AGENT_AUTH_RESOURCE
  issuer: https://agent-auth.heptapedal.com   # AGENT_AUTH_ISSUER, first of HEPTA_AGENT_AUTH_ISSUERS
mcpAllowedHosts: heptapedal.com
agentAuth:
  httpRoute:
    parentRefs: [{name: heptapedal, namespace: gateway, sectionName: https-wildcard}]
```

The chart derives the rest: the consent URL (`{resource origin}/oauth/consent`),
`AGENT_AUTH_SUPABASE_URL` (the app Secret's `SUPABASE_URL`), and
`HEPTA_AGENT_AUTH_INTERNAL_URL` (`http://agent-auth:80`). The `agent-auth`
route serves the issuer's host and **only** the four public paths
(`/.well-known/oauth-authorization-server`, `/.well-known/jwks.json`,
`/authorize`, `/token`).

Before the first sync:

1. **Database and role**, on the Postgres instance, as a superuser (the local
   postgres chart's `init.sql` does the same):

   ```sql
   CREATE USER agent_auth_user WITH PASSWORD '…';
   CREATE DATABASE agent_auth OWNER agent_auth_user;
   REVOKE CONNECT ON DATABASE agent_auth FROM PUBLIC;
   REVOKE CONNECT ON DATABASE hepta FROM PUBLIC;  -- app_user keeps its own grant
   ```

   The chart's `agent-auth-migrate` hook Job applies the migrations.
2. **Secret** `agent-auth-secrets` (`agentAuth.secretName`), provided like
   `app-secrets` (Sealed Secrets etc.), with `AGENT_AUTH_DATABASE_URL` and
   `AGENT_AUTH_SIGNING_KEY`:

   ```bash
   openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256 -out signing.pem
   ```
3. **DNS and TLS** for the issuer's host on the Gateway (the wildcard listener
   covers `agent-auth.heptapedal.com`).
4. **Gateway access logs** must drop query strings, or not log hepta's
   requests: the consent page URL carries the `authorization_id`, a bearer
   secret. hepta and agent-auth themselves never log queries.

Operations:

- **Issuer change:** set the new `oauth.issuer` and move the old one to
  `oauth.previousIssuers`, so `/mcp` keeps accepting its tokens. Connected apps
  must reconnect, since their refresh tokens belong to the old issuer.
- **Signing key rotation:** replace the key in the Secret and restart
  agent-auth. hepta refetches the JWKS on an unknown `kid`; access tokens from
  the old key fail until the client's next refresh (≤ 10 minutes). Grants and
  refresh tokens are unaffected.
- **Allowlist:** `agentAuth.allowedClientHosts` (default `chatgpt.com,claude.ai`). A
  refused client's `client_id` is in agent-auth's log.

Locally, `make baseline OAUTH=on` in `deploy/` runs the same shape on Kind; see
`deploy/README.md`.

## Security decisions (cheat sheet)

- **PKCE S256 only**; public clients only (`token_endpoint_auth_methods: none`).
  A client document that prefers another method but also lists `none` in
  `token_endpoint_auth_methods_supported` is served as public. ChatGPT's is
  this case (`private_key_jwt`, #103); any `client_assertion` it sends is
  ignored, not verified.
- **CIMD only**; there is no DCR until it's needed. Clients are allowlisted by
  host. Metadata fetches resolve DNS once and pin the result (no rebinding),
  allow public IPs only, follow no redirects, time out after 5 s, and are
  capped at 16 KiB.
- **Scopes:** `read` and `write`, where `write` includes deletes.
  `offline_access` (AS metadata only, not the PRM) is what gets a refresh
  token. ChatGPT doesn't ask for it (it requests `read write`, #104), so
  `/authorize` adds it for any client whose document lists `refresh_token` in
  `grant_types`. The consent page shows it like any other scope.
  - On `/mcp`, each tool's MCP `readOnlyHint` annotation is also its scope:
    read-only tools need `read`, all others need `write`. A tool without the
    annotation needs `write`, so a forgotten one fails closed.
  - `tools/list` shows only what the token may call, and calling anything else
    returns a tool error. A PAT carries both scopes.
  - Step-up (`403 insufficient_scope`) isn't implemented; the user reconnects
    and grants more instead.
- **Token endpoint:** form bodies only, and RFC 6749 JSON errors. A code is
  burned by any attempt, including a wrong verifier or client. Refresh tokens
  are bound to the grant's `client_id` and may narrow the scope, never widen
  it. Logs carry the `client_id`, never a code or token.
- **Consent page on hepta** (`/oauth/consent`; the buttons POST to
  `/oauth/consent/decision`):
  - Shows the `client_id` host (the verified identity, next to the
    self-asserted name), the redirect host, the signed-in account, and the
    scopes.
  - Redirects only to the `redirect_to` returned by agent-auth.
  - A signed-out visitor goes to `/login?next=…` and comes back after login.
    Only a local path is honored. Signing up on the way is not carried
    through; the user restarts from the app.
  - hepta sends `Referrer-Policy: same-origin` site-wide, so no URL leaks to
    another site. Its request log records the path only, never the query.
  - The decision POST relies on the `SameSite=Lax` session cookie against
    cross-site forgery.
- **Session cookie:** `__Host-hepta_session` is not shared with subdomains, so
  agent-auth never sees it.
- **Framing:** `frame-ancestors 'none'` and `X-Frame-Options: DENY` on hepta.
- **Network:** the consent and grants APIs aren't routed publicly; hepta
  calls them over the in-cluster Service.
- **Deferred:** hepta→agent-auth client authentication (`private_key_jwt`).
  Less pressing now that those APIs are internal only.
- **Deferred:** verifying `private_key_jwt` from MCP clients at `/token`
  (RFC 7523, against the CIMD `jwks_uri`). It would bind ChatGPT's refresh
  tokens to its key, so a leaked one couldn't be redeemed elsewhere.

## Status

| PR | Scope | State |
|---|---|---|
| #85 | `__Host-` cookie, frame-blocking headers | merged (main) |
| #86 | agent-auth skeleton: metadata + JWKS | merged |
| #87 | `/mcp` RFC 9728 metadata + 401 challenge | merged |
| #88 | CIMD resolver | merged |
| #89 | `/authorize` + agent-auth database | merged |
| #91 | `hepta-jwks` crate | merged |
| #90 | consent API + authorization codes | merged |
| #93 | hepta `/oauth/consent` page, login `next`, `dev-consent.sh` | merged |
| #95 | `/token`, refresh rotation, grants | merged |
| #96 | `/mcp` accepts agent JWTs (`token_gate`) | merged |
| #97 | scope enforcement on tools | merged |
| #98 | `/connections` page + grant revoke API | merged |
| #99 | deployment (chart, routes, secrets) + CLAUDE.md | merged |
