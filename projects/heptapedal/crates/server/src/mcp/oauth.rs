//! OAuth discovery for `/mcp` as a protected resource (RFC 9728).
//!
//! MCP clients that authenticate with OAuth (ChatGPT) find their authorization
//! server from here: an unauthenticated `/mcp` call gets a `401` whose
//! `WWW-Authenticate` names [`OAuthConfig::metadata_url`], and that document
//! lists the authorization server (the separate agent-auth service, issue #84).
//! PAT clients never look at any of this.
//!
//! Off unless configured: with neither env var set, no metadata is served and
//! the `401` carries a bare `Bearer` challenge — the PAT-only behaviour.

use anyhow::{Context, bail};
use axum::http::{HeaderValue, header};
use axum::{Json, Router, routing::get};
use reqwest::Url;
use serde::Serialize;
use tower_http::set_header::SetResponseHeaderLayer;

/// The scopes `/mcp` understands: `read` for the lookup / search tools, `write`
/// for everything that changes data (including delete).
pub const SCOPES_SUPPORTED: &[&str] = &["read", "write"];

pub struct OAuthConfig {
    /// This resource's identifier: the public `/mcp` URL (e.g.
    /// `https://heptapedal.com/mcp`). What a client sends as RFC 8707
    /// `resource`, and what the access token's `aud` must equal.
    resource: Url,
    /// Accepted agent-auth issuers. The **first** is the one advertised; any
    /// others are accepted for verification only, so an issuer change can
    /// overlap while clients reconnect (see #84 "Issuer").
    issuers: Vec<String>,
    /// Where hepta itself reaches the current issuer, when that isn't its
    /// public URL (`HEPTA_AGENT_AUTH_INTERNAL_URL`, e.g. the in-cluster
    /// Service). Used for the consent / grants API and the JWKS; what's
    /// advertised and checked stays the issuer.
    internal_url: Option<String>,
}

impl OAuthConfig {
    /// Read `HEPTA_MCP_RESOURCE` + `HEPTA_AGENT_AUTH_ISSUERS` (comma-separated),
    /// and optionally `HEPTA_AGENT_AUTH_INTERNAL_URL`. Both of the first unset
    /// → `None` (OAuth off). Only one set is a misconfiguration.
    pub fn from_env() -> anyhow::Result<Option<Self>> {
        let resource = std::env::var("HEPTA_MCP_RESOURCE")
            .ok()
            .filter(|v| !v.is_empty());
        let issuers = std::env::var("HEPTA_AGENT_AUTH_ISSUERS")
            .ok()
            .filter(|v| !v.is_empty());
        match (resource, issuers) {
            (None, None) => Ok(None),
            (Some(r), Some(i)) => {
                let internal = std::env::var("HEPTA_AGENT_AUTH_INTERNAL_URL")
                    .ok()
                    .filter(|v| !v.is_empty());
                Self::parse(&r, &i, internal.as_deref()).map(Some)
            }
            _ => bail!("set both HEPTA_MCP_RESOURCE and HEPTA_AGENT_AUTH_ISSUERS, or neither"),
        }
    }

    fn parse(resource: &str, issuers: &str, internal_url: Option<&str>) -> anyhow::Result<Self> {
        let resource = Url::parse(resource)
            .with_context(|| format!("HEPTA_MCP_RESOURCE {resource:?} is not a URL"))?;
        require_secure(&resource, "HEPTA_MCP_RESOURCE")?;
        // RFC 9728 §1.2: a resource identifier has no fragment; we also refuse a
        // query, so the identifier is exactly the URL clients configure.
        if resource.query().is_some() || resource.fragment().is_some() {
            bail!("HEPTA_MCP_RESOURCE must not carry a query or fragment");
        }
        let issuers = issuers
            .split(',')
            .map(|i| i.trim().trim_end_matches('/'))
            .filter(|i| !i.is_empty())
            .map(|i| {
                let url = Url::parse(i)
                    .with_context(|| format!("HEPTA_AGENT_AUTH_ISSUERS: {i:?} is not a URL"))?;
                require_secure(&url, "HEPTA_AGENT_AUTH_ISSUERS")?;
                Ok(i.to_string())
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
        if issuers.is_empty() {
            bail!("HEPTA_AGENT_AUTH_ISSUERS is empty");
        }
        // Plain http is fine here: it's a hop inside the deployment.
        let internal_url = internal_url
            .map(|u| {
                let url = Url::parse(u)
                    .with_context(|| format!("HEPTA_AGENT_AUTH_INTERNAL_URL {u:?} is not a URL"))?;
                if !matches!(url.scheme(), "http" | "https") {
                    bail!("HEPTA_AGENT_AUTH_INTERNAL_URL must be http(s)");
                }
                Ok(u.trim_end_matches('/').to_string())
            })
            .transpose()?;
        Ok(Self {
            resource,
            issuers,
            internal_url,
        })
    }

    /// Path of the metadata document, RFC 9728 §3.1: the well-known prefix
    /// inserted *before* the resource's path — `/mcp` →
    /// `/.well-known/oauth-protected-resource/mcp`.
    fn metadata_path(&self) -> String {
        format!("{WELL_KNOWN}{}", self.resource.path().trim_end_matches('/'))
    }

    /// Where hepta calls the current issuer's consent / grants API: the
    /// internal URL if set, else the issuer itself.
    pub fn api_url(&self) -> &str {
        self.internal_url.as_deref().unwrap_or(&self.issuers[0])
    }

    /// Every accepted issuer, current first, each with the JWKS URL to fetch
    /// its keys from (agent-auth's fixed path, under [`Self::api_url`] for the
    /// current one).
    pub fn jwks_sources(&self) -> Vec<(String, String)> {
        self.issuers
            .iter()
            .enumerate()
            .map(|(n, iss)| {
                let base = if n == 0 { self.api_url() } else { iss };
                (iss.clone(), format!("{base}/.well-known/jwks.json"))
            })
            .collect()
    }

    /// Absolute URL of the metadata document, named in the `401` challenge.
    pub fn metadata_url(&self) -> String {
        format!(
            "{}{}",
            self.resource.origin().ascii_serialization(),
            self.metadata_path()
        )
    }

    /// The `WWW-Authenticate` value for an unauthenticated `/mcp` request.
    pub fn challenge(&self) -> String {
        format!(r#"Bearer resource_metadata="{}""#, self.metadata_url())
    }

    /// The resource identifier, as advertised: the `aud` agent tokens carry.
    pub fn resource(&self) -> &str {
        self.resource.as_str()
    }
}

/// `https`, or `http` for a loopback host (local dev).
fn require_secure(url: &Url, var: &str) -> anyhow::Result<()> {
    let loopback = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    match url.scheme() {
        "https" => Ok(()),
        "http" if loopback => Ok(()),
        s => bail!("{var} must be https (http only for localhost), got {s}"),
    }
}

const WELL_KNOWN: &str = "/.well-known/oauth-protected-resource";

/// RFC 9728 protected resource metadata.
#[derive(Serialize)]
struct ProtectedResourceMetadata {
    resource: String,
    authorization_servers: Vec<String>,
    scopes_supported: &'static [&'static str],
    /// Tokens go in the `Authorization` header only — never a query parameter.
    bearer_methods_supported: &'static [&'static str],
    resource_name: &'static str,
}

/// The metadata routes. Served at the RFC 9728 path-inserted location, and
/// also at the bare well-known path: MCP clients that don't read
/// `resource_metadata` from the challenge fall back to it.
pub fn router(config: &OAuthConfig) -> Router {
    let doc = ProtectedResourceMetadata {
        resource: config.resource().to_string(),
        // Only the current issuer: advertising an old one would send new
        // clients to it.
        authorization_servers: vec![config.issuers[0].clone()],
        scopes_supported: SCOPES_SUPPORTED,
        bearer_methods_supported: &["header"],
        resource_name: "Heptapedal",
    };
    let body = serde_json::to_value(&doc).expect("metadata serializes");
    let handler = get(move || {
        let body = body.clone();
        async move { Json(body) }
    });
    let mut router = Router::new().route(&config.metadata_path(), handler.clone());
    if config.metadata_path() != WELL_KNOWN {
        router = router.route(WELL_KNOWN, handler);
    }
    // A public document, read cross-origin by browser-based MCP clients.
    router
        .layer(SetResponseHeaderLayer::overriding(
            header::ACCESS_CONTROL_ALLOW_ORIGIN,
            HeaderValue::from_static("*"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::CACHE_CONTROL,
            HeaderValue::from_static("public, max-age=300"),
        ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::{Body, to_bytes};
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt;

    fn config() -> OAuthConfig {
        OAuthConfig::parse(
            "https://heptapedal.com/mcp",
            "https://agent-auth.heptapedal.com/, https://old-auth.heptapedal.com",
            None,
        )
        .unwrap()
    }

    #[test]
    fn metadata_url_inserts_well_known_before_the_path() {
        assert_eq!(
            config().metadata_url(),
            "https://heptapedal.com/.well-known/oauth-protected-resource/mcp"
        );
        assert_eq!(
            config().challenge(),
            r#"Bearer resource_metadata="https://heptapedal.com/.well-known/oauth-protected-resource/mcp""#
        );
    }

    #[test]
    fn rejects_insecure_or_malformed_config() {
        assert!(
            OAuthConfig::parse("http://heptapedal.com/mcp", "https://a.example", None).is_err()
        );
        assert!(
            OAuthConfig::parse("https://heptapedal.com/mcp#x", "https://a.example", None).is_err()
        );
        assert!(
            OAuthConfig::parse("https://heptapedal.com/mcp", "http://a.example", None).is_err()
        );
        assert!(OAuthConfig::parse("https://heptapedal.com/mcp", " , ", None).is_err());
        assert!(
            OAuthConfig::parse("http://localhost:3000/mcp", "http://localhost:3100", None).is_ok()
        );
        assert!(
            OAuthConfig::parse(
                "https://heptapedal.com/mcp",
                "https://a.example",
                Some("agent-auth")
            )
            .is_err()
        );
    }

    #[test]
    fn internal_url_is_only_where_hepta_calls_the_current_issuer() {
        assert_eq!(config().api_url(), "https://agent-auth.heptapedal.com");
        let c = OAuthConfig::parse(
            "https://heptapedal.com/mcp",
            "https://agent-auth.heptapedal.com, https://old-auth.heptapedal.com",
            Some("http://agent-auth:80/"),
        )
        .unwrap();
        assert_eq!(c.api_url(), "http://agent-auth:80");
        assert_eq!(
            c.jwks_sources(),
            [
                (
                    "https://agent-auth.heptapedal.com".to_string(),
                    "http://agent-auth:80/.well-known/jwks.json".to_string()
                ),
                (
                    "https://old-auth.heptapedal.com".to_string(),
                    "https://old-auth.heptapedal.com/.well-known/jwks.json".to_string()
                ),
            ]
        );
        // Still the public issuer everywhere a client looks.
        assert_eq!(c.issuers[0], "https://agent-auth.heptapedal.com");
    }

    async fn get_json(path: &str) -> (StatusCode, serde_json::Value) {
        let resp = router(&config())
            .oneshot(Request::get(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        let status = resp.status();
        let body = to_bytes(resp.into_body(), usize::MAX).await.unwrap();
        (status, serde_json::from_slice(&body).unwrap_or_default())
    }

    #[tokio::test]
    async fn serves_metadata_at_both_locations() {
        for path in [
            "/.well-known/oauth-protected-resource/mcp",
            "/.well-known/oauth-protected-resource",
        ] {
            let (status, m) = get_json(path).await;
            assert_eq!(status, StatusCode::OK, "{path}");
            assert_eq!(m["resource"], "https://heptapedal.com/mcp");
            // Trailing slash trimmed; only the first (current) issuer advertised.
            assert_eq!(
                m["authorization_servers"],
                serde_json::json!(["https://agent-auth.heptapedal.com"])
            );
            assert_eq!(m["scopes_supported"], serde_json::json!(["read", "write"]));
            assert_eq!(m["bearer_methods_supported"], serde_json::json!(["header"]));
        }
    }
}
