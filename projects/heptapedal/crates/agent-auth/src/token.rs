//! The token endpoint (`POST /token`, RFC 6749 §3.2).
//!
//! Two grant types, both for public clients (no client authentication; the
//! `client_id` is the CIMD URL):
//!
//! - `authorization_code`: redeem a code from the consent API. PKCE (S256) is
//!   checked against the stored challenge, and `client_id`, `redirect_uri` and
//!   `resource` against what was approved. A code is single use and burned by
//!   any attempt, right or wrong.
//! - `refresh_token`: rotate a refresh token (see [`crate::grants`]).
//!
//! Every success returns a fresh access token: an RFC 9068 JWT (`typ:
//! at+jwt`) whose `aud` is the resource, which is what hepta's `/mcp` checks.
//! A refresh token comes with it only when the user granted `offline_access`.
//! Errors are RFC 6749 §5.2 JSON. Nothing a client sends is logged except its
//! `client_id` and, on a refusal, the parameter names (not values): which ones
//! a client sends is what tells a client-authentication mismatch apart.
//!
//! A client whose metadata prefers `private_key_jwt` but also supports `none`
//! (ChatGPT) is served as public, so a `client_assertion` it might still send
//! is ignored, not verified. PKCE binds the code either way.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::extract::rejection::RawFormRejection;
use axum::extract::{RawForm, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::{Json, Router, routing::post};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::Serialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use tower_http::set_header::SetResponseHeaderLayer;
use uuid::Uuid;

use crate::authorize::Params;
use crate::codes;
use crate::grants::{self, Rotation};
use crate::keys::SigningKey;
use crate::metadata::OFFLINE_ACCESS;

/// Access token lifetime. Short, because an access token can't be revoked:
/// disconnecting an app takes effect when this runs out.
pub const ACCESS_TTL_SECONDS: u64 = 600;

pub struct TokenState {
    pub pool: PgPool,
    pub key: SigningKey,
    pub issuer: String,
    /// The one resource (see [`crate::config::Config::resource`]).
    pub resource: String,
}

pub fn router(state: Arc<TokenState>) -> Router {
    Router::new()
        .route("/token", post(token))
        // RFC 6749 §5.1: token responses must not be cached.
        .layer(SetResponseHeaderLayer::overriding(
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::PRAGMA,
            HeaderValue::from_static("no-cache"),
        ))
        .with_state(state)
}

async fn token(
    State(s): State<Arc<TokenState>>,
    body: Result<RawForm, RawFormRejection>,
) -> Response {
    // RFC 6749 §3.2: the body is `application/x-www-form-urlencoded`. Anything
    // else gets the same JSON error shape as the rest, not a bare 415.
    let Ok(RawForm(body)) = body else {
        return TokenError::invalid_request("the body must be application/x-www-form-urlencoded")
            .into_response();
    };
    let params = match std::str::from_utf8(&body)
        .map_err(|_| "the body is not UTF-8".to_string())
        .and_then(Params::parse)
    {
        Ok(p) => p,
        Err(e) => return TokenError::invalid_request(e).into_response(),
    };
    let result = match params.get("grant_type") {
        Some("authorization_code") => redeem_code(&s, &params).await,
        Some("refresh_token") => refresh(&s, &params).await,
        Some(other) => Err(TokenError::new(
            "unsupported_grant_type",
            format!("grant_type {other:?} is not supported"),
        )),
        None => Err(TokenError::invalid_request("missing grant_type")),
    };
    match result {
        Ok(issued) => Json(issued).into_response(),
        Err(e) => {
            tracing::info!(
                client_id = params.get("client_id"),
                grant_type = params.get("grant_type"),
                params = params.names(),
                error = e.code,
                "token request refused: {}",
                e.description
            );
            e.into_response()
        }
    }
}

/// RFC 6749 §5.1.
#[derive(Serialize)]
struct Issued {
    access_token: String,
    token_type: &'static str,
    expires_in: u64,
    scope: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    refresh_token: Option<String>,
}

async fn redeem_code(s: &TokenState, params: &Params) -> Result<Issued, TokenError> {
    let code = required(params, "code")?;
    let client_id = required(params, "client_id")?;
    let verifier = required(params, "code_verifier")?;

    let Some(code) = codes::take(&s.pool, code)
        .await
        .map_err(|e| TokenError::server("redeeming a code", &e.into()))?
    else {
        return Err(TokenError::invalid_grant(
            "the code is invalid, expired, or already used",
        ));
    };
    // From here the code is spent, whatever the outcome.
    if code.client_id != client_id {
        return Err(TokenError::invalid_grant(
            "the code was issued to another client",
        ));
    }
    // OAuth 2.1 drops the redirect_uri check (PKCE binds the code instead),
    // but a client that sends one must send the one it used.
    if params
        .get("redirect_uri")
        .is_some_and(|r| r != code.redirect_uri)
    {
        return Err(TokenError::invalid_grant("redirect_uri does not match"));
    }
    if !pkce_matches(verifier, &code.code_challenge) {
        return Err(TokenError::invalid_grant("PKCE verification failed"));
    }
    check_resource(params, &code.resource)?;

    let refresh_token = if has_scope(&code.scope, OFFLINE_ACCESS) {
        let (grant, token) = grants::create(&s.pool, &code)
            .await
            .map_err(|e| TokenError::server("creating a grant", &e))?;
        tracing::info!(user_id = %code.user_id, grant_id = %grant.id, client_id, "grant created");
        Some(token)
    } else {
        None
    };
    let access_token = s
        .access_token(code.user_id, client_id, &code.scope, &code.resource)
        .map_err(|e| TokenError::server("signing an access token", &e))?;
    tracing::info!(user_id = %code.user_id, client_id, scope = code.scope, "code redeemed");
    Ok(Issued {
        access_token,
        token_type: "Bearer",
        expires_in: ACCESS_TTL_SECONDS,
        scope: code.scope,
        refresh_token,
    })
}

async fn refresh(s: &TokenState, params: &Params) -> Result<Issued, TokenError> {
    let token = required(params, "refresh_token")?;
    let client_id = required(params, "client_id")?;
    // Checked before the token is touched, so a bad request doesn't spend it.
    // Grants are only ever for the configured resource.
    check_resource(params, &s.resource)?;

    let rotation = grants::rotate(&s.pool, token, client_id, params.get("scope"))
        .await
        .map_err(|e| TokenError::server("rotating a refresh token", &e))?;
    let (grant, scope, refresh_token) = match rotation {
        Rotation::Rotated {
            grant,
            scope,
            token,
        } => (grant, scope, token),
        Rotation::ScopeNotGranted => {
            return Err(TokenError::new(
                "invalid_scope",
                "the requested scope exceeds the grant",
            ));
        }
        Rotation::Reused | Rotation::Invalid => {
            return Err(TokenError::invalid_grant(
                "the refresh token is invalid, expired, or revoked",
            ));
        }
    };
    let access_token = s
        .access_token(grant.user_id, client_id, &scope, &grant.resource)
        .map_err(|e| TokenError::server("signing an access token", &e))?;
    Ok(Issued {
        access_token,
        token_type: "Bearer",
        expires_in: ACCESS_TTL_SECONDS,
        scope,
        refresh_token: Some(refresh_token),
    })
}

/// RFC 9068 access token claims.
#[derive(Serialize)]
struct AccessClaims<'a> {
    iss: &'a str,
    /// The Supabase user id: also hepta's `users.id`.
    sub: String,
    aud: &'a str,
    client_id: &'a str,
    scope: &'a str,
    iat: u64,
    exp: u64,
    jti: String,
}

impl TokenState {
    fn access_token(
        &self,
        user_id: Uuid,
        client_id: &str,
        scope: &str,
        resource: &str,
    ) -> anyhow::Result<String> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
        self.key.sign(
            "at+jwt",
            &AccessClaims {
                iss: &self.issuer,
                sub: user_id.to_string(),
                aud: resource,
                client_id,
                scope,
                iat: now,
                exp: now + ACCESS_TTL_SECONDS,
                jti: Uuid::new_v4().to_string(),
            },
        )
    }
}

/// RFC 7636 §4.6, S256: `BASE64URL(SHA256(verifier)) == challenge`. The
/// verifier must itself be well-formed (§4.1: 43–128 unreserved characters).
fn pkce_matches(verifier: &str, challenge: &str) -> bool {
    let well_formed = (43..=128).contains(&verifier.len())
        && verifier
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'.' | b'_' | b'~'));
    well_formed && URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes())) == challenge
}

/// RFC 8707: a `resource` in the token request must be the one granted.
fn check_resource(params: &Params, granted: &str) -> Result<(), TokenError> {
    match params.get("resource") {
        Some(r) if r != granted => Err(TokenError::new(
            "invalid_target",
            format!("unknown resource {r:?}"),
        )),
        _ => Ok(()),
    }
}

fn has_scope(scope: &str, wanted: &str) -> bool {
    scope.split(' ').any(|s| s == wanted)
}

fn required<'a>(params: &'a Params, name: &str) -> Result<&'a str, TokenError> {
    params
        .get(name)
        .ok_or_else(|| TokenError::invalid_request(format!("missing {name}")))
}

/// An RFC 6749 §5.2 error response.
struct TokenError {
    status: StatusCode,
    code: &'static str,
    description: String,
}

impl TokenError {
    fn new(code: &'static str, description: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            code,
            description: description.into(),
        }
    }

    fn invalid_request(description: impl Into<String>) -> Self {
        Self::new("invalid_request", description)
    }

    fn invalid_grant(description: impl Into<String>) -> Self {
        Self::new("invalid_grant", description)
    }

    fn server(what: &str, e: &anyhow::Error) -> Self {
        tracing::error!("{what} failed: {e:#}");
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            code: "server_error",
            description: "internal error".to_string(),
        }
    }
}

impl IntoResponse for TokenError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(json!({ "error": self.code, "error_description": self.description })),
        )
            .into_response()
    }
}

#[cfg(test)]
mod tests {

    use axum::body::Body;
    use axum::http::Request;
    use tower::ServiceExt;

    use super::*;
    use crate::keys::TEST_KEY_PEM;
    use crate::pending::Pending;

    const ISSUER: &str = "https://agent-auth.example.com";
    const RESOURCE: &str = "https://heptapedal.com/mcp";
    /// RFC 7636 Appendix B.
    const VERIFIER: &str = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
    const CHALLENGE: &str = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";

    fn app(pool: PgPool) -> Router {
        router(Arc::new(TokenState {
            pool,
            key: SigningKey::from_pem(&TEST_KEY_PEM).unwrap(),
            issuer: ISSUER.to_string(),
            resource: RESOURCE.to_string(),
        }))
    }

    fn lazy_pool() -> PgPool {
        PgPool::connect_lazy("postgres://nobody@127.0.0.1:1/none").unwrap()
    }

    async fn post(app: &Router, form: &[(&str, &str)]) -> (StatusCode, serde_json::Value) {
        let body = url::form_urlencoded::Serializer::new(String::new())
            .extend_pairs(form)
            .finish();
        let resp = app
            .clone()
            .oneshot(
                Request::post("/token")
                    .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.headers()[header::CACHE_CONTROL], "no-store");
        let status = resp.status();
        let bytes = axum::body::to_bytes(resp.into_body(), 1 << 16)
            .await
            .unwrap();
        (status, serde_json::from_slice(&bytes).unwrap())
    }

    #[test]
    fn pkce_s256() {
        assert!(pkce_matches(VERIFIER, CHALLENGE));
        assert!(!pkce_matches(VERIFIER, &CHALLENGE.replace('E', "F")));
        // A challenge computed over a malformed verifier still doesn't pass.
        let short = "abc";
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(short.as_bytes()));
        assert!(!pkce_matches(short, &challenge));
        let spaced = format!("{VERIFIER} x");
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(spaced.as_bytes()));
        assert!(!pkce_matches(&spaced, &challenge));
    }

    /// Requests that fail before any database access.
    #[tokio::test]
    async fn malformed_requests_are_refused() {
        let app = app(lazy_pool());
        for (form, error) in [
            (vec![], "invalid_request"),
            (vec![("grant_type", "password")], "unsupported_grant_type"),
            (
                vec![("grant_type", "authorization_code"), ("client_id", "c")],
                "invalid_request",
            ),
            (
                vec![("grant_type", "refresh_token"), ("refresh_token", "t")],
                "invalid_request",
            ),
            (
                vec![
                    ("grant_type", "refresh_token"),
                    ("refresh_token", "t"),
                    ("client_id", "c"),
                    ("resource", "https://evil.example/mcp"),
                ],
                "invalid_target",
            ),
            (
                vec![
                    ("grant_type", "refresh_token"),
                    ("grant_type", "refresh_token"),
                ],
                "invalid_request",
            ),
        ] {
            let (status, body) = post(&app, &form).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{form:?}");
            assert_eq!(body["error"], error, "{form:?}");
        }
    }

    #[tokio::test]
    async fn a_non_form_body_gets_an_oauth_error() {
        let resp = app(lazy_pool())
            .oneshot(
                Request::post("/token")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"grant_type":"refresh_token"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
        let bytes = axum::body::to_bytes(resp.into_body(), 1 << 16)
            .await
            .unwrap();
        let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(body["error"], "invalid_request");
    }

    /// Verify an access token with the published key, as hepta will.
    fn verify(token: &str) -> serde_json::Value {
        let key = SigningKey::from_pem(&TEST_KEY_PEM).unwrap();
        let jwk: jsonwebtoken::jwk::Jwk =
            serde_json::from_value(serde_json::to_value(key.public_jwk()).unwrap()).unwrap();
        let header = jsonwebtoken::decode_header(token).unwrap();
        assert_eq!(header.typ.as_deref(), Some("at+jwt"));
        let mut validation = jsonwebtoken::Validation::new(jsonwebtoken::Algorithm::ES256);
        validation.set_audience(&[RESOURCE]);
        validation.set_issuer(&[ISSUER]);
        jsonwebtoken::decode::<serde_json::Value>(
            token,
            &jsonwebtoken::DecodingKey::from_jwk(&jwk).unwrap(),
            &validation,
        )
        .unwrap()
        .claims
    }

    async fn issue_code(pool: &PgPool, user_id: Uuid, client_id: &str, scope: &str) -> String {
        let mut conn = pool.acquire().await.unwrap();
        codes::insert(
            &mut conn,
            user_id,
            &Pending {
                client_id: client_id.into(),
                client_name: Some("ChatGPT".into()),
                redirect_uri: "https://chatgpt.com/cb".into(),
                scope: scope.into(),
                state: None,
                code_challenge: CHALLENGE.into(),
                resource: RESOURCE.into(),
            },
        )
        .await
        .unwrap()
    }

    /// Against a real database: set `AGENT_AUTH_TEST_DATABASE_URL` to a
    /// migrated agent-auth database and run with `--ignored`.
    #[tokio::test]
    #[ignore = "needs AGENT_AUTH_TEST_DATABASE_URL"]
    async fn code_then_refresh_then_reuse() {
        let url = std::env::var("AGENT_AUTH_TEST_DATABASE_URL").unwrap();
        let pool = PgPool::connect(&url).await.unwrap();
        let app = app(pool.clone());
        let user = Uuid::new_v4();
        let client = "https://chatgpt.com/token-test.json";

        // Without offline_access: an access token only, and no grant.
        let code = issue_code(&pool, user, client, "read").await;
        let (status, body) = post(
            &app,
            &[
                ("grant_type", "authorization_code"),
                ("code", &code),
                ("client_id", client),
                ("code_verifier", VERIFIER),
                ("redirect_uri", "https://chatgpt.com/cb"),
                ("resource", RESOURCE),
            ],
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert!(body.get("refresh_token").is_none());
        assert_eq!(body["token_type"], "Bearer");
        assert_eq!(body["expires_in"], ACCESS_TTL_SECONDS);
        let claims = verify(body["access_token"].as_str().unwrap());
        assert_eq!(claims["sub"], user.to_string());
        assert_eq!(claims["client_id"], client);
        assert_eq!(claims["scope"], "read");
        assert_eq!(
            claims["exp"].as_u64().unwrap() - claims["iat"].as_u64().unwrap(),
            ACCESS_TTL_SECONDS
        );

        // The code was single use.
        let redeem = |code: String, verifier: &'static str, client: &'static str| {
            let app = app.clone();
            async move {
                post(
                    &app,
                    &[
                        ("grant_type", "authorization_code"),
                        ("code", &code),
                        ("client_id", client),
                        ("code_verifier", verifier),
                    ],
                )
                .await
            }
        };
        let (status, body) = redeem(code, VERIFIER, client).await;
        assert_eq!(
            (status, body["error"].as_str()),
            (StatusCode::BAD_REQUEST, Some("invalid_grant"))
        );

        // A wrong verifier or client fails, and burns the code.
        for (verifier, as_client) in [
            ("x".repeat(43).leak() as &'static str, client),
            (VERIFIER, "https://evil.example/c.json"),
        ] {
            let code = issue_code(&pool, user, client, "read").await;
            let (status, body) = redeem(code.clone(), verifier, as_client).await;
            assert_eq!(body["error"], "invalid_grant", "{status}");
            let (_, body) = redeem(code, VERIFIER, client).await;
            assert_eq!(body["error"], "invalid_grant");
        }

        // With offline_access: a refresh token, rotated on use.
        let code = issue_code(&pool, user, client, "read write offline_access").await;
        let (status, body) = redeem(code, VERIFIER, client).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["scope"], "read write offline_access");
        let r1 = body["refresh_token"].as_str().unwrap().to_string();

        let refresh = |token: String, scope: Option<&'static str>| {
            let app = app.clone();
            async move {
                let mut form = vec![
                    ("grant_type", "refresh_token"),
                    ("refresh_token", token.as_str()),
                    ("client_id", client),
                ];
                if let Some(scope) = scope {
                    form.push(("scope", scope));
                }
                post(&app, &form).await
            }
        };
        let (status, body) = refresh(r1.clone(), Some("read")).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["scope"], "read");
        assert_eq!(
            verify(body["access_token"].as_str().unwrap())["scope"],
            "read"
        );
        let r2 = body["refresh_token"].as_str().unwrap().to_string();
        assert_ne!(r1, r2);

        // Widening is refused, and doesn't spend the token.
        let (_, body) = refresh(r2.clone(), Some("read write admin")).await;
        assert_eq!(body["error"], "invalid_scope");
        let (status, body) = refresh(r2.clone(), None).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["scope"], "read write offline_access");
        let r3 = body["refresh_token"].as_str().unwrap().to_string();

        // Reusing r1 revokes the grant: r3 stops working too.
        let (_, body) = refresh(r1, None).await;
        assert_eq!(body["error"], "invalid_grant");
        let (_, body) = refresh(r3, None).await;
        assert_eq!(body["error"], "invalid_grant");
        let grants: i64 = sqlx::query_scalar("SELECT count(*) FROM grants WHERE user_id = $1")
            .bind(user)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(grants, 0);
    }
}
