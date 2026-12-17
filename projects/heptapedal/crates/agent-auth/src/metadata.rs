//! Discovery documents: RFC 8414 authorization server metadata and the JWKS.
//!
//! Both are fixed for the life of the process (they depend only on the issuer
//! and the signing key), so they're built once and served as-is.

use std::sync::Arc;

use axum::http::{HeaderValue, header};
use axum::{Json, Router, extract::State, routing::get};
use serde::Serialize;
use tower_http::set_header::SetResponseHeaderLayer;

use crate::keys::{PublicJwk, SigningKey};

/// Scopes this server can grant. `read` / `write` gate hepta's MCP tools;
/// `offline_access` is the standard scope for a refresh token.
pub const SCOPES_SUPPORTED: &[&str] = &["read", "write", "offline_access"];
/// The scope that gets a refresh token (and so a grant).
pub const OFFLINE_ACCESS: &str = "offline_access";

/// RFC 8414 authorization server metadata. Only what's true of this server is
/// advertised: no `registration_endpoint` (clients identify with CIMD, not
/// DCR), PKCE `S256` only, public clients only.
#[derive(Serialize)]
struct AuthorizationServerMetadata {
    issuer: String,
    authorization_endpoint: String,
    token_endpoint: String,
    jwks_uri: String,
    scopes_supported: &'static [&'static str],
    response_types_supported: &'static [&'static str],
    grant_types_supported: &'static [&'static str],
    /// Required by the MCP authorization spec; clients refuse an AS without it.
    code_challenge_methods_supported: &'static [&'static str],
    token_endpoint_auth_methods_supported: &'static [&'static str],
    /// The client's `client_id` is an HTTPS URL to its metadata document
    /// (Client ID Metadata Documents), the MCP-preferred alternative to DCR.
    client_id_metadata_document_supported: bool,
    /// RFC 9207: every authorization response (error or code) carries `iss`,
    /// so a client talking to several servers can't be fed another's response.
    authorization_response_iss_parameter_supported: bool,
}

#[derive(Serialize)]
struct Jwks {
    keys: Vec<PublicJwk>,
}

pub struct Discovery {
    metadata: AuthorizationServerMetadata,
    jwks: Jwks,
}

impl Discovery {
    pub fn new(issuer: &str, key: &SigningKey) -> Self {
        Self {
            metadata: AuthorizationServerMetadata {
                issuer: issuer.to_string(),
                authorization_endpoint: format!("{issuer}/authorize"),
                token_endpoint: format!("{issuer}/token"),
                jwks_uri: format!("{issuer}{JWKS_PATH}"),
                scopes_supported: SCOPES_SUPPORTED,
                response_types_supported: &["code"],
                grant_types_supported: &["authorization_code", "refresh_token"],
                code_challenge_methods_supported: &["S256"],
                token_endpoint_auth_methods_supported: &["none"],
                client_id_metadata_document_supported: true,
                authorization_response_iss_parameter_supported: true,
            },
            jwks: Jwks {
                keys: vec![key.public_jwk().clone()],
            },
        }
    }
}

const METADATA_PATH: &str = "/.well-known/oauth-authorization-server";
const JWKS_PATH: &str = "/.well-known/jwks.json";

/// The discovery routes. Public documents, so they're readable cross-origin
/// (browser-based MCP clients fetch them directly) and briefly cacheable.
pub fn router(discovery: Arc<Discovery>) -> Router {
    Router::new()
        .route(METADATA_PATH, get(metadata))
        .route(JWKS_PATH, get(jwks))
        .layer(SetResponseHeaderLayer::overriding(
            header::ACCESS_CONTROL_ALLOW_ORIGIN,
            HeaderValue::from_static("*"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::CACHE_CONTROL,
            HeaderValue::from_static("public, max-age=300"),
        ))
        .with_state(discovery)
}

async fn metadata(State(d): State<Arc<Discovery>>) -> Json<serde_json::Value> {
    Json(serde_json::to_value(&d.metadata).expect("metadata serializes"))
}

async fn jwks(State(d): State<Arc<Discovery>>) -> Json<serde_json::Value> {
    Json(serde_json::to_value(&d.jwks).expect("jwks serializes"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::TEST_KEY_PEM;
    use axum::body::{Body, to_bytes};
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt;

    const ISSUER: &str = "https://agent-auth.example.com";

    async fn get_json(path: &str) -> (StatusCode, axum::http::HeaderMap, serde_json::Value) {
        let key = SigningKey::from_pem(&TEST_KEY_PEM).unwrap();
        let app = router(Arc::new(Discovery::new(ISSUER, &key)));
        let resp = app
            .oneshot(Request::get(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        let (status, headers) = (resp.status(), resp.headers().clone());
        let body = to_bytes(resp.into_body(), usize::MAX).await.unwrap();
        (status, headers, serde_json::from_slice(&body).unwrap())
    }

    #[tokio::test]
    async fn metadata_describes_this_server() {
        let (status, headers, m) = get_json(METADATA_PATH).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(headers[header::ACCESS_CONTROL_ALLOW_ORIGIN], "*");

        // RFC 8414 §3.3: `issuer` must equal the issuer the metadata was
        // fetched for, byte for byte.
        assert_eq!(m["issuer"], ISSUER);
        assert_eq!(m["authorization_endpoint"], format!("{ISSUER}/authorize"));
        assert_eq!(m["token_endpoint"], format!("{ISSUER}/token"));
        assert_eq!(m["jwks_uri"], format!("{ISSUER}{JWKS_PATH}"));
        assert_eq!(
            m["code_challenge_methods_supported"],
            serde_json::json!(["S256"])
        );
        assert_eq!(m["client_id_metadata_document_supported"], true);
        assert!(m.get("registration_endpoint").is_none(), "no DCR in v1");
    }

    #[tokio::test]
    async fn jwks_publishes_the_signing_key() {
        let key = SigningKey::from_pem(&TEST_KEY_PEM).unwrap();
        let (status, _, jwks) = get_json(JWKS_PATH).await;
        assert_eq!(status, StatusCode::OK);
        let keys = jwks["keys"].as_array().unwrap();
        assert_eq!(keys.len(), 1);
        assert_eq!(keys[0]["kid"], key.kid());
        assert_eq!(keys[0]["alg"], "ES256");
        assert_eq!(keys[0]["use"], "sig");
        // Public only: no private scalar.
        assert!(keys[0].get("d").is_none());
    }
}
