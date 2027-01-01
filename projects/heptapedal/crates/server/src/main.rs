//! Heptapedal core service binary.
//!
//! One axum process fronts every server-side surface. The Leptos web surface
//! (Supabase login + PAT management) is served with hydration, its `#[server]`
//! functions are auto-mounted at `/api`, and a PAT-authenticated `/mcp` surface
//! speaks MCP (rmcp Streamable HTTP) and exposes the prompt↔story graph (story +
//! prompt write→read loops and the link between them) as tools. The layering is
//! deliberate so each surface can grow — or, later, be split off — along a seam
//! that already exists:
//!
//! - [`mod@app`] — the Leptos `web` surface (SSR + hydration) and its server fns.
//! - [`auth`] — web login (Supabase cookie) + PAT resolution ([`auth::mcp`]) + gating.
//! - [`mcp`] — the MCP protocol surface (rmcp Streamable HTTP) + story/prompt/link tools.
//! - [`api`] — the JSON API at `/v1` for other clients (the Next.js frontend's server).
//! - [`hepta_core`] — the shared data layer all of the above sit on.

mod api;
mod auth;
mod mcp;

use app::{App, shell};
use axum::Router;
use axum::extract::MatchedPath;
use axum::http::{HeaderValue, header};
use leptos::prelude::*;
use leptos_axum::{LeptosRoutes, generate_route_list};
use std::io::IsTerminal;
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::trace::TraceLayer;
use tracing_subscriber::{EnvFilter, fmt, prelude::*};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    init_tracing();

    let conf = get_configuration(None).unwrap();
    let addr = conf.leptos_options.site_addr;
    let leptos_options = conf.leptos_options;
    let routes = generate_route_list(App);

    // OAuth for `/mcp` (issue #84): off unless HEPTA_MCP_RESOURCE +
    // HEPTA_AGENT_AUTH_ISSUERS are set; PAT clients work either way. When on,
    // the consent page talks to the agent authorization server's consent API.
    let mcp_oauth = mcp::oauth::OAuthConfig::from_env()?;

    // Auth: Supabase config, a JWKS verifier, and a DB pool (token storage +
    // provisioning `users` rows on login).
    let auth_config = auth::AuthConfig::from_env()?;
    let http = reqwest::Client::new();
    let pool = hepta_core::db::connect().await?;

    // The MCP surface embeds on write and on search, so it needs a live embedder
    // (the TEI server), configured exactly as the CLI does.
    let embedder_url =
        std::env::var("HEPTA_EMBEDDER_URL").unwrap_or_else(|_| "http://localhost:8080".to_string());
    let embedder = std::sync::Arc::new(hepta_core::embedder::TeiEmbedder::new(
        embedder_url,
        hepta_core::embedder::ModelConfig::multilingual_e5_small(),
    ));

    let verifier = std::sync::Arc::new(auth::Verifier::new(
        http.clone(),
        &auth_config.supabase_url,
        auth_config.publishable_key.clone(),
        auth_config.cookie_secure,
    ));
    verifier.warm().await;
    // With OAuth on, `/mcp` also accepts the agent authorization server's
    // access tokens, verified against its JWKS.
    let mcp_oauth_gate = match &mcp_oauth {
        Some(o) => {
            let agent_token_verifier = std::sync::Arc::new(auth::agent::AgentTokenVerifier::new(
                http.clone(),
                &o.jwks_sources(),
                o.resource(),
            ));
            agent_token_verifier.warm().await;
            Some((o.challenge(), agent_token_verifier))
        }
        None => None,
    };
    let agent_auth_client = mcp_oauth
        .as_ref()
        .map(|o| hepta_core::agent_auth::AgentAuthClient::new(http.clone(), o.api_url()))
        .transpose()?
        .map(std::sync::Arc::new);
    let captcha_site_key = auth_config
        .captcha
        .as_ref()
        .map(|c| app::TurnstileSiteKey(c.site_key.clone()));
    // HSTS only where the deployment is https (the same switch as `Secure`
    // cookies): sent over local plain http it would be ignored anyway.
    let hsts = auth_config
        .cookie_secure
        .then(|| HeaderValue::from_static("max-age=31536000"));
    let auth_state = auth::AuthState {
        config: auth_config,
        http,
        pool: pool.clone(),
    };

    // The web surface: Leptos page routes + auto-registered server functions
    // (`/api/*`) + the static fallback, gated by the auth middleware. The DB pool
    // is provided into the Leptos context so server functions can query it; the
    // gate stashes the resolved user, which server fns read via request
    // extensions. `/api/*` is exempt from the gate's redirect (server fns return
    // data, not pages) but still gets the stashed user when a session exists.
    // The consent page's decision POST (a redirect to the MCP client, so a
    // plain route rather than a server fn) — gated like the page. Only with
    // OAuth on.
    let consent_decision = agent_auth_client
        .clone()
        .map(auth::consent::router)
        .unwrap_or_default();

    let web = Router::new()
        .merge(consent_decision)
        .leptos_routes_with_context(
            &leptos_options,
            routes,
            {
                let pool = pool.clone();
                let embedder = embedder.clone();
                let agent_auth_client = agent_auth_client.clone();
                let captcha_site_key = captcha_site_key.clone();
                // Server functions read both from Leptos context: the pool for
                // queries, the embedder for the `/search` page's similarity
                // search (it embeds the query exactly as the MCP `search` tool
                // does).
                // The consent and connected-apps pages' server fns read the
                // agent-auth client (absent when OAuth is off).
                move || {
                    provide_context(pool.clone());
                    provide_context(embedder.clone());
                    if let Some(client) = &agent_auth_client {
                        provide_context(client.clone());
                    }
                    // The sign-up / reset forms' Turnstile widget (bot
                    // protection on); absent when it's off.
                    if let Some(key) = &captcha_site_key {
                        provide_context(key.clone());
                    }
                }
            },
            {
                let leptos_options = leptos_options.clone();
                move || shell(leptos_options.clone())
            },
        )
        .fallback(leptos_axum::file_and_error_handler(shell))
        .layer(axum::middleware::from_fn_with_state(
            verifier.clone(),
            auth::gate,
        ))
        .with_state(leptos_options);

    let app = web
        .nest("/auth", auth::router(auth_state))
        // The MCP surface authenticates with a bearer token (a PAT, or an agent
        // access token with OAuth on), not the web cookie, so it is nested
        // outside the gate and resolves the token itself. It also enforces
        // rmcp's inbound `Host` check: the deployment's own hostname(s) go in
        // HEPTA_MCP_ALLOWED_HOSTS (comma-separated), added to the loopback
        // defaults so a public host isn't rejected (issue #76); unset locally.
        // The core's JSON API for the Next.js frontend's server: outside the
        // gate like `/mcp`, authenticated by the user's Supabase access token as
        // a bearer, checked by the same verifier as the cookie
        // (specs/019-heptapedal-web-browse/research.md, R1 and R2).
        .nest("/v1", api::router(verifier, api::PgBrowse(pool.clone())))
        .nest(
            "/mcp",
            mcp::router(pool, embedder, mcp_allowed_hosts(), mcp_oauth_gate),
        )
        // RFC 9728 metadata for `/mcp`, outside the cookie gate like `/mcp`
        // itself; an empty router when OAuth is off.
        .merge(
            mcp_oauth
                .as_ref()
                .map(mcp::oauth::router)
                .unwrap_or_default(),
        )
        // No page of ours may be framed (clickjacking — most importantly any
        // page that turns one click into a grant, like a consent screen).
        // `frame-ancestors` is the CSP standard; `X-Frame-Options` covers
        // browsers that predate it. `if_not_present`, so a handler can still
        // set its own CSP (it must then carry `frame-ancestors` itself).
        .layer(SetResponseHeaderLayer::if_not_present(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static("frame-ancestors 'none'"),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::X_FRAME_OPTIONS,
            HeaderValue::from_static("DENY"),
        ))
        // Responses are what their `Content-Type` says: no MIME sniffing a
        // response (user text in JSON, say) into something executable.
        .layer(SetResponseHeaderLayer::if_not_present(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        // Once seen over https, always https: a later plain-http request (a
        // typed address, an old link) never leaves the browser, so it can't be
        // intercepted before the proxy's redirect. This host only — other
        // subdomains aren't ours to promise for.
        .layer(SetResponseHeaderLayer::if_not_present(
            header::STRICT_TRANSPORT_SECURITY,
            hsts,
        ))
        // No URL of ours leaks to another site through `Referer` — in
        // particular the consent page's, whose query holds an authorization id
        // (a bearer secret), on the way to the MCP client. Same-origin
        // referrers stay: a no-JS server-fn form submit redirects back by it.
        .layer(SetResponseHeaderLayer::if_not_present(
            header::REFERRER_POLICY,
            HeaderValue::from_static("same-origin"),
        ))
        // One access-log layer over every surface (web / api / auth / mcp).
        // Outermost, so it sees the real request path (before nest strips the
        // prefix) and logs even gate redirects / 401s.
        //
        // The per-request span carries the fields one actually queries by:
        // `trace_id` (a per-request id — named `trace_id` so real OTLP tracing
        // later slots in without a field migration, see issue #62), the matched
        // route (low-cardinality, unlike the raw path), method, and — recorded on
        // response — status and latency. The completion event is emitted at
        // `info` under our own target, so request logs survive even when
        // `tower_http` is turned down to `info` in production.
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(|request: &axum::extract::Request| {
                    let route = request
                        .extensions()
                        .get::<MatchedPath>()
                        .map(MatchedPath::as_str)
                        .unwrap_or_default();
                    tracing::info_span!(
                        target: "hepta::http",
                        "http_request",
                        trace_id = %uuid::Uuid::new_v4(),
                        method = %request.method(),
                        route,
                        // The path only: queries can carry secrets (the
                        // consent page's authorization id, login's `next`).
                        path = %request.uri().path(),
                        status = tracing::field::Empty,
                        latency_ms = tracing::field::Empty,
                    )
                })
                .on_response(
                    |response: &axum::http::Response<_>,
                     latency: std::time::Duration,
                     span: &tracing::Span| {
                        span.record("status", response.status().as_u16());
                        // as u64 (not the u128 `as_millis` returns) so it lands
                        // as a numeric JSON field, not a string — queryable as a
                        // range in Loki. Millis fits u64 for any real latency.
                        span.record("latency_ms", latency.as_millis() as u64);
                        tracing::info!(target: "hepta::http", "request completed");
                    },
                ),
        );

    tracing::info!(%addr, "Heptapedal listening (web=/  server-fns=/api  auth=/auth  mcp=/mcp)");
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, app.into_make_service()).await?;
    Ok(())
}

/// Install the `tracing` subscriber: a `fmt` layer over an `EnvFilter`. Honors
/// `RUST_LOG`; otherwise applies a dev-friendly default — `info` overall, our
/// own crate at `debug`, and the chattier transport/query layers quieted so the
/// signal (requests, MCP calls) isn't drowned out.
///
/// The formatter is chosen for where the logs are going: **JSON** off a TTY (in
/// the container, where Alloy ships stdout to Loki and each line becomes a
/// queryable object via `| json`), **pretty text** on a TTY (a `docker compose`
/// or `bazel run` terminal, where JSON is a step backwards). Override
/// with `LOG_FORMAT=json|pretty`. The JSON formatter includes the current span
/// and span list, so the per-request `http_request` span's fields (`trace_id`,
/// `route`, `status`, …) ride along on every event. (issue #62 step 1)
fn init_tracing() {
    // The binary target is named `hepta` (see `[[bin]]`), so our own events log
    // under the `hepta` target — not `hepta_server`, the package name.
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        EnvFilter::new("info,hepta=debug,tower_http=debug,sqlx=warn,hyper_util=warn,h2=warn")
    });
    let registry = tracing_subscriber::registry().with(filter);
    if use_json_logs() {
        registry.with(fmt::layer().json()).init();
    } else {
        registry.with(fmt::layer()).init();
    }
}

/// Whether to emit JSON logs: `LOG_FORMAT` wins if set (`json` / `pretty` |
/// `text`); otherwise auto-detect — JSON when stdout is not a terminal (the
/// container), pretty text when it is (interactive dev).
fn use_json_logs() -> bool {
    match std::env::var("LOG_FORMAT") {
        Ok(v) if v.eq_ignore_ascii_case("json") => true,
        Ok(v) if v.eq_ignore_ascii_case("pretty") || v.eq_ignore_ascii_case("text") => false,
        _ => !std::io::stdout().is_terminal(),
    }
}

/// The deployment's own hostname(s) for the `/mcp` transport's inbound `Host`
/// check (issue #76), from `HEPTA_MCP_ALLOWED_HOSTS` (comma-separated, e.g.
/// `heptapedal.com` or `heptapedal.com,www.heptapedal.com`). Empty/unset →
/// none, leaving only rmcp's loopback defaults (fine for local dev). These are
/// *added* to those defaults in [`mcp::router`], not a replacement.
fn mcp_allowed_hosts() -> Vec<String> {
    std::env::var("HEPTA_MCP_ALLOWED_HOSTS")
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect()
}
