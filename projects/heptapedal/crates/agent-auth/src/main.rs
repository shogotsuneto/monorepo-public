//! Heptapedal agent authorization server (issue #84).
//!
//! An OAuth 2.1 authorization server for **agent delegation**: it lets an MCP
//! client that can only authenticate with OAuth (ChatGPT) obtain an access
//! token for hepta's `/mcp`, on behalf of a hepta user. It is deliberately a
//! separate service on its own host (`agent-auth.<domain>`):
//!
//! - **User authentication stays with Supabase.** This server has no login UI
//!   and no cookies; it learns who the user is by verifying their Supabase JWT,
//!   which hepta's consent page forwards server-to-server.
//! - **hepta trusts it only through its JWKS.** Access tokens are JWTs signed
//!   here (RFC 9068); `/mcp` verifies them against [`metadata`]'s
//!   `jwks_uri`, so the two share no secret and no database.
//!
//! Served so far: the discovery documents (RFC 8414 metadata + JWKS); the
//! authorization endpoint ([`authorize`]), which validates a request, resolves
//! the client by its metadata document ([`cimd`]), and hands the user to
//! hepta's consent page; the consent API ([`consent`]) that page calls to
//! approve (issuing an authorization code) or deny; the token endpoint
//! ([`token`]), which redeems codes for access tokens and rotates refresh
//! tokens ([`grants`]); and the connected-apps API ([`connections`]) behind
//! hepta's `/connections` page.

mod authorize;
mod cimd;
mod codes;
mod config;
mod connections;
mod consent;
mod grants;
mod keys;
mod metadata;
mod pending;
mod ratelimit;
mod supabase;
mod token;

use std::io::IsTerminal;
use std::net::SocketAddr;
use std::sync::Arc;

use axum::http::{HeaderValue, header};
use tower_http::set_header::SetResponseHeaderLayer;
use tracing_subscriber::{EnvFilter, fmt, prelude::*};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    init_tracing();

    let config = config::Config::from_env()?;
    let key = keys::SigningKey::from_pem(&config.signing_key_pem)?;
    tracing::info!(issuer = %config.issuer, kid = %key.kid(), "signing key loaded");

    // This server's own database (see docker/init.sql), migrated separately
    // from hepta's: `sqlx migrate run --source crates/agent-auth/migrations`.
    let pool = sqlx::PgPool::connect(&config.database_url).await?;

    if config.allowed_client_hosts.is_empty() {
        tracing::warn!("AGENT_AUTH_ALLOWED_CLIENT_HOSTS is empty: every client will be refused");
    }
    if config.cimd_allow_private_networks {
        tracing::warn!(
            "AGENT_AUTH_CIMD_ALLOW_PRIVATE is on: client metadata may be fetched from private addresses (dev only)"
        );
    }
    let resolver = cimd::Resolver::new(cimd::ClientPolicy::new(
        config.allowed_client_hosts.clone(),
        config.cimd_allow_private_networks,
    ));

    let verifier = Arc::new(supabase::UserVerifier::new(
        reqwest::Client::new(),
        &config.supabase_url,
    ));
    verifier.warm().await;

    // `/authorize` is the one endpoint that does real work (a metadata fetch
    // and a database write) for a caller with no credentials, so it is the one
    // that is rate limited per client address.
    let mut authorize = authorize::router(Arc::new(authorize::AuthorizeState {
        pool: pool.clone(),
        resolver,
        issuer: config.issuer.clone(),
        resource: config.resource.clone(),
        consent_url: config.consent_url.clone(),
    }));
    if config.authorize_per_minute == 0 {
        tracing::warn!("AGENT_AUTH_AUTHORIZE_PER_MINUTE is 0: /authorize is not rate limited");
    } else {
        tracing::info!(
            per_minute = config.authorize_per_minute,
            trusted_proxy_hops = config.trusted_proxy_hops,
            "/authorize rate limit"
        );
        authorize = authorize.layer(axum::middleware::from_fn_with_state(
            Arc::new(ratelimit::RateLimiter::new(
                config.authorize_per_minute,
                config.trusted_proxy_hops,
            )),
            ratelimit::limit,
        ));
    }

    let app = metadata::router(Arc::new(metadata::Discovery::new(&config.issuer, &key)))
        .merge(authorize)
        .merge(consent::router(Arc::new(consent::ConsentState {
            pool: pool.clone(),
            verifier: verifier.clone(),
            issuer: config.issuer.clone(),
        })))
        .merge(connections::router(Arc::new(
            connections::ConnectionsState {
                pool: pool.clone(),
                verifier,
            },
        )))
        .merge(token::router(Arc::new(token::TokenState {
            pool,
            key,
            issuer: config.issuer.clone(),
            resource: config.resource.clone(),
        })));

    // Same transport hardening as hepta's server: no MIME sniffing, and HSTS
    // wherever the issuer is https (everywhere but local dev).
    let hsts = config
        .issuer
        .starts_with("https://")
        .then(|| HeaderValue::from_static("max-age=31536000"));
    let app = app
        .layer(SetResponseHeaderLayer::if_not_present(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::STRICT_TRANSPORT_SECURITY,
            hsts,
        ));

    tracing::info!(addr = %config.addr, issuer = %config.issuer, "agent-auth listening");
    let listener = tokio::net::TcpListener::bind(config.addr).await?;
    // Attach each connection's remote address to its requests (as
    // `ConnectInfo<SocketAddr>`). The /authorize rate limit counts requests
    // against it when no proxy is trusted, or when X-Forwarded-For is unusable;
    // without it, that limit cannot tell clients apart and lets requests through.
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;
    Ok(())
}

/// Install the `tracing` subscriber — same shape as the `hepta` server's: honors
/// `RUST_LOG`, JSON off a TTY (the container) and pretty text on one, overridable
/// with `LOG_FORMAT=json|pretty`. Duplicated rather than shared because this
/// service deliberately doesn't depend on hepta's server or core crates.
fn init_tracing() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        EnvFilter::new("info,hepta_agent_auth=debug,tower_http=debug,hyper_util=warn,h2=warn")
    });
    let registry = tracing_subscriber::registry().with(filter);
    let json = match std::env::var("LOG_FORMAT") {
        Ok(v) if v.eq_ignore_ascii_case("json") => true,
        Ok(v) if v.eq_ignore_ascii_case("pretty") || v.eq_ignore_ascii_case("text") => false,
        _ => !std::io::stdout().is_terminal(),
    };
    if json {
        registry.with(fmt::layer().json()).init();
    } else {
        registry.with(fmt::layer()).init();
    }
}
