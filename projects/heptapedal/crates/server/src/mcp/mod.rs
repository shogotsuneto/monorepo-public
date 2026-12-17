//! MCP protocol surface (`/mcp`).
//!
//! An MCP server built on the official Rust SDK ([`rmcp`]): the
//! [`StreamableHttpService`] transport mounted on the axum router, with the
//! tools defined in [`tools`]. Every request is authenticated by
//! [`token_gate`], which resolves the bearer — a personal access token (PAT)
//! or, with OAuth on, an agent access token (via [`crate::auth::mcp`], which
//! owns credential handling) — to an [`McpUser`] and stashes it in the request
//! extensions; rmcp surfaces those to each tool, so the resolved user scopes
//! all tool calls. The exposed tools cover the whole
//! prompt↔story graph — the story and prompt write→read loops (plus a
//! cross-kind `search`) and the link between them — see [`tools`].
//!
//! The gate is layered *outside* rmcp so an unauthenticated request is
//! rejected with `401` before reaching the protocol, exactly as the web cookie
//! gate does for the Leptos surface (but with a different credential). The
//! `401` carries a `WWW-Authenticate` challenge; when OAuth is configured
//! ([`oauth`]) it points OAuth-only clients at the protected resource metadata,
//! and a token that was presented but refused adds `error="invalid_token"`
//! (RFC 6750 §3.1), the client's cue to refresh or reconnect.

mod diagnostics;
pub mod oauth;
mod tools;

use std::sync::Arc;

use axum::{
    Router,
    extract::{Request, State},
    http::{HeaderValue, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use rmcp::transport::streamable_http_server::{
    StreamableHttpServerConfig, StreamableHttpService, session::local::LocalSessionManager,
};
use sqlx::PgPool;
use uuid::Uuid;

use hepta_core::embedder::TeiEmbedder;

use crate::auth::agent::AgentTokenVerifier;
use crate::auth::mcp::{Credential, Resolution};
use tools::McpServer;

/// The authenticated user for an MCP request, stashed in the request
/// extensions by [`token_gate`] and read back inside the tools (rmcp surfaces
/// the HTTP request parts — and thus these extensions — to each tool handler).
#[derive(Clone, Copy)]
pub struct McpUser {
    pub id: Uuid,
    /// What the credential allows: everything for a PAT, the granted scope for
    /// an agent token. Enforced per tool (see `tools::required_scope`).
    pub scopes: Scopes,
}

/// The `/mcp` scopes a credential carries (see [`oauth::SCOPES_SUPPORTED`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scopes {
    /// The lookup / search tools.
    pub read: bool,
    /// Everything that changes data, including delete.
    pub write: bool,
}

impl Scopes {
    pub const ALL: Scopes = Scopes {
        read: true,
        write: true,
    };

    /// From an OAuth `scope` string. Other scopes (`offline_access`) don't
    /// concern `/mcp` and are ignored.
    pub fn parse(scope: &str) -> Self {
        let has = |s| scope.split(' ').any(|x| x == s);
        Scopes {
            read: has("read"),
            write: has("write"),
        }
    }
}

impl std::fmt::Display for Scopes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match (self.read, self.write) {
            (true, true) => f.write_str("read write"),
            (true, false) => f.write_str("read"),
            (false, true) => f.write_str("write"),
            (false, false) => f.write_str("none"),
        }
    }
}

/// Build the `/mcp` surface: the rmcp Streamable HTTP transport, gated by
/// [`token_gate`]. A fresh [`McpServer`] is built per session by the service
/// factory (cheap — it just clones the pool/embedder handles and rebuilds the
/// tool router).
///
/// `extra_allowed_hosts` are the deployment's own public hostnames, **added** to
/// rmcp's loopback defaults (`localhost` / `127.0.0.1` / `::1`) for the transport's
/// inbound `Host` check. rmcp only accepts loopback by default (DNS-rebinding
/// protection for locally-run servers), so a public deployment must name where it
/// lives or every request 403s with "Host header is not allowed" (issue #76). An
/// entry without a port matches any port, so `heptapedal.com` covers `:443`; the
/// loopback defaults are kept so the local Kind stack (`localhost:8088`) and
/// in-cluster / port-forwarded access keep working with no config.
///
/// `oauth` is `None` with OAuth off: PATs only, and a bare `Bearer`
/// challenge. Otherwise it carries the metadata challenge
/// ([`oauth::OAuthConfig::challenge`]) and the agent token verifier.
pub fn router(
    pool: PgPool,
    embedder: Arc<TeiEmbedder>,
    extra_allowed_hosts: Vec<String>,
    oauth: Option<(String, Arc<AgentTokenVerifier>)>,
) -> Router {
    let mut config = StreamableHttpServerConfig::default();
    config.allowed_hosts.extend(extra_allowed_hosts);
    let service = StreamableHttpService::new(
        {
            let pool = pool.clone();
            move || Ok(McpServer::new(pool.clone(), embedder.clone()))
        },
        LocalSessionManager::default().into(),
        config,
    );

    // The router is itself nested under `/mcp` by the caller, so the rmcp
    // service handles every path beneath it via `fallback_service` (axum 0.8
    // disallows nesting another service at the bare root `/`). Request access
    // logging is a single `TraceLayer` on the top-level app (see `main`); here
    // there is the gate and, inside it, a log of what rmcp refuses.
    let (challenge, agent_token_verifier) = match oauth {
        Some((challenge, verifier)) => (challenge, Some(verifier)),
        None => ("Bearer".to_string(), None),
    };
    let gate = GateState::new(pool, agent_token_verifier, &challenge);
    Router::new()
        .fallback_service(service)
        .layer(axum::middleware::from_fn(diagnostics::log_rejections))
        .layer(axum::middleware::from_fn_with_state(gate, token_gate))
}

#[derive(Clone)]
struct GateState {
    pool: PgPool,
    agent_token_verifier: Option<Arc<AgentTokenVerifier>>,
    /// `WWW-Authenticate` on a `401` (RFC 6750 §3 requires one): without and
    /// with `error="invalid_token"`.
    missing: HeaderValue,
    invalid: HeaderValue,
}

impl GateState {
    fn new(
        pool: PgPool,
        agent_token_verifier: Option<Arc<AgentTokenVerifier>>,
        challenge: &str,
    ) -> Self {
        // `Bearer` alone takes the param directly; otherwise it's one more.
        let invalid = if challenge == "Bearer" {
            r#"Bearer error="invalid_token""#.to_string()
        } else {
            format!(r#"{challenge}, error="invalid_token""#)
        };
        Self {
            pool,
            agent_token_verifier,
            missing: HeaderValue::from_str(challenge).expect("a valid header value"),
            invalid: HeaderValue::from_str(&invalid).expect("a valid header value"),
        }
    }
}

/// Resolve the request's bearer token to an [`McpUser`] and stash it for the
/// tools, or reject with `401`. This is the only authentication point for the
/// MCP surface — the tools assume a resolved user.
async fn token_gate(State(gate): State<GateState>, mut req: Request, next: Next) -> Response {
    let resolution = crate::auth::mcp::resolve(
        &gate.pool,
        gate.agent_token_verifier.as_deref(),
        req.headers(),
    )
    .await;
    let user = match resolution {
        Resolution::Authenticated(Credential::Pat { user_id }) => {
            tracing::debug!(%user_id, "MCP request authenticated (PAT)");
            McpUser {
                id: user_id,
                scopes: Scopes::ALL,
            }
        }
        Resolution::Authenticated(Credential::Agent(t)) => {
            let scopes = Scopes::parse(&t.scope);
            tracing::debug!(user_id = %t.user_id, client_id = t.client_id, %scopes,
                "MCP request authenticated (agent token)");
            McpUser {
                id: t.user_id,
                scopes,
            }
        }
        Resolution::Missing => {
            tracing::info!("MCP request rejected: no bearer token");
            return unauthorized(gate.missing);
        }
        Resolution::Invalid => {
            tracing::warn!("MCP request rejected: invalid bearer token");
            return unauthorized(gate.invalid);
        }
    };
    req.extensions_mut().insert(user);
    next.run(req).await
}

fn unauthorized(challenge: HeaderValue) -> Response {
    (
        StatusCode::UNAUTHORIZED,
        [(header::WWW_AUTHENTICATE, challenge)],
        "invalid or missing bearer token",
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::agent::tests as agent_token;
    use axum::body::Body;
    use axum::routing::get;
    use tower::ServiceExt;

    const METADATA: &str = r#"Bearer resource_metadata="https://heptapedal.com/.well-known/oauth-protected-resource/mcp""#;

    /// `token_gate` in front of a stub that echoes the resolved user. The pool
    /// is lazy and never connects: none of these requests reach a PAT lookup.
    async fn call(oauth: bool, authorization: Option<&str>) -> (StatusCode, HeaderMap, String) {
        let gate = GateState::new(
            PgPool::connect_lazy("postgres://unused@localhost/unused").unwrap(),
            oauth.then(|| Arc::new(agent_token::verifier())),
            if oauth { METADATA } else { "Bearer" },
        );
        let mut req = Request::get("/");
        if let Some(a) = authorization {
            req = req.header(header::AUTHORIZATION, a);
        }
        let resp = Router::new()
            .route(
                "/",
                get(|axum::Extension(u): axum::Extension<McpUser>| async move {
                    format!("{} {}", u.id, u.scopes)
                }),
            )
            .layer(axum::middleware::from_fn_with_state(gate, token_gate))
            .oneshot(req.body(Body::empty()).unwrap())
            .await
            .unwrap();
        let (status, headers) = (resp.status(), resp.headers().clone());
        let body = axum::body::to_bytes(resp.into_body(), 1 << 16)
            .await
            .unwrap();
        (status, headers, String::from_utf8(body.to_vec()).unwrap())
    }

    use axum::http::HeaderMap;
    use serde_json::Value;

    #[tokio::test]
    async fn missing_token_gets_the_configured_challenge() {
        let (status, h, _) = call(true, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(h[header::WWW_AUTHENTICATE], METADATA);

        let (status, h, _) = call(false, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(h[header::WWW_AUTHENTICATE], "Bearer");
    }

    #[tokio::test]
    async fn invalid_token_adds_invalid_token_error() {
        let (status, h, _) = call(true, Some("Bearer not-a-jwt")).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(
            h[header::WWW_AUTHENTICATE],
            format!(r#"{METADATA}, error="invalid_token""#).as_str()
        );
        let (_, h, _) = call(false, Some("Bearer not-a-jwt")).await;
        assert_eq!(
            h[header::WWW_AUTHENTICATE],
            r#"Bearer error="invalid_token""#
        );
    }

    #[tokio::test]
    async fn agent_token_resolves_to_its_user_and_scopes() {
        let mut claims = agent_token::claims();
        claims["scope"] = serde_json::json!("read offline_access");
        let auth = format!("Bearer {}", agent_token::sign(&claims));
        let (status, _, body) = call(true, Some(&auth)).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, format!("{} read", agent_token::USER));
    }

    /// The real `/mcp` stack behind the gate, with an agent token.
    struct Stack {
        app: Router,
        auth: String,
    }

    impl Stack {
        fn new(scope: &str) -> Self {
            let app = router(
                PgPool::connect_lazy("postgres://unused@localhost/unused").unwrap(),
                Arc::new(TeiEmbedder::new(
                    "http://unused",
                    hepta_core::embedder::ModelConfig::multilingual_e5_small(),
                )),
                vec![],
                Some((METADATA.into(), Arc::new(agent_token::verifier()))),
            );
            let mut claims = agent_token::claims();
            claims["scope"] = serde_json::json!(scope);
            let auth = format!("Bearer {}", agent_token::sign(&claims));
            Self { app, auth }
        }

        /// POST one JSON-RPC message with `MCP-Protocol-Version` (and
        /// `Mcp-Method` when given); the status and the JSON-RPC reply, read
        /// from the SSE stream or a JSON body.
        async fn post(
            &self,
            version: &str,
            method: Option<&str>,
            body: Value,
        ) -> (StatusCode, Value) {
            let mut req = Request::post("/")
                .header(header::HOST, "localhost")
                .header(header::AUTHORIZATION, &self.auth)
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::ACCEPT, "application/json, text/event-stream")
                .header("mcp-protocol-version", version);
            if let Some(m) = method {
                req = req.header("mcp-method", m);
            }
            let req = req.body(Body::from(body.to_string())).unwrap();
            let resp = self.app.clone().oneshot(req).await.unwrap();
            let status = resp.status();
            let body = axum::body::to_bytes(resp.into_body(), 1 << 20)
                .await
                .unwrap();
            let text = String::from_utf8(body.to_vec()).unwrap();
            let reply = text
                .lines()
                .filter_map(|l| l.strip_prefix("data:"))
                .filter_map(|d| serde_json::from_str::<Value>(d.trim()).ok())
                .next_back()
                .or_else(|| serde_json::from_str(&text).ok())
                .unwrap_or(Value::String(text));
            (status, reply)
        }
    }

    /// Per-request `_meta` as a 2026-07-28 client sends it (ChatGPT's shape,
    /// issue #110), in place of an `initialize` handshake.
    fn meta_2026() -> Value {
        serde_json::json!({
            "io.modelcontextprotocol/protocolVersion": "2026-07-28",
            "io.modelcontextprotocol/clientInfo": {"name": "openai-mcp", "version": "1.0.0"},
            "io.modelcontextprotocol/clientCapabilities": {
                "experimental": {"openai/visibility": {"enabled": true}}
            }
        })
    }

    /// ChatGPT's opening move (issue #110): `server/discover` with no session
    /// and no `initialize`, which rmcp 1.7 refused with 422.
    #[tokio::test]
    async fn a_2026_client_discovers_without_a_session() {
        let mcp = Stack::new("read write");
        let (status, reply) = mcp
            .post(
                "2026-07-28",
                Some("server/discover"),
                serde_json::json!({"jsonrpc": "2.0", "id": "d1", "method": "server/discover",
                "params": {"_meta": meta_2026()}}),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{reply}");
        let versions = reply["result"]["supportedVersions"].to_string();
        assert!(versions.contains("2026-07-28"), "{reply}");
    }

    /// Session-less requests still carry the token's identity to the tools: a
    /// `read` token lists the read-only tools only.
    #[tokio::test]
    async fn a_2026_tools_list_sees_the_token_scopes() {
        let mcp = Stack::new("read");
        let (status, reply) = mcp
            .post(
                "2026-07-28",
                Some("tools/list"),
                serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list",
                "params": {"_meta": meta_2026()}}),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{reply}");
        let names: Vec<&str> = reply["result"]["tools"]
            .as_array()
            .unwrap_or_else(|| panic!("no tools in {reply}"))
            .iter()
            .filter_map(|t| t["name"].as_str())
            .collect();
        assert!(names.contains(&"search"), "{names:?}");
        assert!(!names.contains(&"add_story"), "{names:?}");
    }

    /// Older clients (Claude Code, `2025-11-25`) keep the `initialize`
    /// handshake and a session; one that skips it is refused, and the refusal
    /// passes through the diagnostics layer intact.
    #[tokio::test]
    async fn legacy_clients_keep_the_initialize_handshake() {
        let mcp = Stack::new("read write");
        let (status, reply) = mcp
            .post(
                "2025-11-25",
                None,
                serde_json::json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {
                "protocolVersion": "2025-11-25", "capabilities": {},
                "clientInfo": {"name": "t", "version": "0"}}}),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{reply}");
        assert_eq!(reply["result"]["protocolVersion"], "2025-11-25");
        assert_eq!(reply["result"]["serverInfo"]["name"], "heptapedal");

        let (status, reply) = mcp
            .post(
                "2025-11-25",
                None,
                serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}),
            )
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_ne!(reply, Value::String(String::new()), "error body kept");
    }

    /// With OAuth off, even a validly signed agent token is refused.
    #[tokio::test]
    async fn agent_token_is_refused_when_oauth_is_off() {
        let auth = format!("Bearer {}", agent_token::sign(&agent_token::claims()));
        let (status, h, _) = call(false, Some(&auth)).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(
            h[header::WWW_AUTHENTICATE],
            r#"Bearer error="invalid_token""#
        );
    }

    #[test]
    fn scopes_parse_ignores_others() {
        assert_eq!(Scopes::parse("read write offline_access"), Scopes::ALL);
        assert_eq!(Scopes::parse("write").to_string(), "write");
        assert_eq!(Scopes::parse("offline_access").to_string(), "none");
    }
}
