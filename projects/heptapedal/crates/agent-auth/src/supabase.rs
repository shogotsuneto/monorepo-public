//! Verifying the user: Supabase access tokens, checked against the project's
//! JWKS.
//!
//! The consent API learns who is deciding from the user's Supabase JWT, which
//! hepta forwards server-to-server. Supabase is the trust anchor: a token
//! signed by its key, issued by its auth server, for the `authenticated`
//! audience, is a signed-in user — no shared secret with hepta is needed. The
//! token is used for this check only, never logged or stored.
//!
//! Fetching and caching the keys is [`hepta_jwks::JwksCache`]; the claim
//! checks here are this server's own.

use anyhow::{Context, bail};
use axum::Json;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use hepta_jwks::JwksCache;
use jsonwebtoken::{Algorithm, Validation, decode, decode_header};
use serde::Deserialize;
use uuid::Uuid;

pub struct UserVerifier {
    jwks: JwksCache,
    /// `{SUPABASE_URL}/auth/v1`, the `iss` of the project's access tokens.
    issuer: String,
}

/// The claims we read. `exp`, `iss` and `aud` are validated by `jsonwebtoken`.
#[derive(Deserialize)]
struct Claims {
    sub: Uuid,
    /// Present on tokens Supabase issues to *its own* OAuth clients (its OAuth
    /// server feature). Those are a third-party app acting for the user, not
    /// the user signed in to hepta, so they can't approve anything here.
    client_id: Option<serde_json::Value>,
}

impl UserVerifier {
    /// `supabase_url` is the project URL (`https://<ref>.supabase.co`), without
    /// a trailing slash. Its JWKS is public; no API key is sent.
    pub fn new(http: reqwest::Client, supabase_url: &str) -> Self {
        Self {
            jwks: JwksCache::new(
                http,
                format!("{supabase_url}/auth/v1/.well-known/jwks.json"),
                None,
            ),
            issuer: format!("{supabase_url}/auth/v1"),
        }
    }

    /// Best-effort initial key fetch; failure is retried on the first request.
    pub async fn warm(&self) {
        self.jwks.warm().await
    }

    /// Verify a Supabase access token and return the user's id (`sub`).
    pub async fn verify(&self, token: &str) -> anyhow::Result<Uuid> {
        let header = decode_header(token).context("malformed token")?;
        // Only the asymmetric algorithms Supabase signing keys use. Never
        // HS256: that would need the legacy shared secret, which we don't have
        // and don't want.
        if !matches!(header.alg, Algorithm::ES256 | Algorithm::RS256) {
            bail!("unsupported token algorithm {:?}", header.alg);
        }
        let kid = header.kid.context("token has no kid")?;
        let key = self.jwks.decoding_key(&kid).await?;

        let mut validation = Validation::new(header.alg);
        validation.set_audience(&["authenticated"]);
        validation.set_issuer(&[&self.issuer]);
        validation.set_required_spec_claims(&["exp", "iss", "aud", "sub"]);
        let claims = decode::<Claims>(token, &key, &validation)
            .context("invalid token")?
            .claims;
        if claims.client_id.is_some() {
            bail!("token was issued to an OAuth client, not a signed-in user");
        }
        Ok(claims.sub)
    }

    /// Authenticate an API request by its `Authorization: Bearer <Supabase
    /// token>` and return the user id, or the `401` to answer with. Shared by
    /// the consent and connected-apps APIs. The token is never logged.
    pub async fn authenticate(&self, headers: &HeaderMap) -> Result<Uuid, Response> {
        let Some(token) = bearer(headers) else {
            return Err(unauthorized());
        };
        self.verify(token).await.map_err(|e| {
            tracing::info!("user token refused: {e:#}");
            unauthorized()
        })
    }

    /// A verifier with a fixed key set that never fetches.
    #[cfg(test)]
    pub fn with_keys(supabase_url: &str, keys: jsonwebtoken::jwk::JwkSet) -> Self {
        Self {
            jwks: JwksCache::from_keys(keys),
            issuer: format!("{supabase_url}/auth/v1"),
        }
    }
}

/// The token from `Authorization: Bearer <token>` (scheme case-insensitive).
fn bearer(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = value.split_once(' ')?;
    let token = token.trim();
    (scheme.eq_ignore_ascii_case("bearer") && !token.is_empty()).then_some(token)
}

fn unauthorized() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        [(header::WWW_AUTHENTICATE, r#"Bearer error="invalid_token""#)],
        Json(serde_json::json!({ "error": "invalid_token" })),
    )
        .into_response()
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::keys::{SigningKey, TEST_KEY_PEM};

    pub const SUPABASE_URL: &str = "https://project.supabase.co";
    pub const USER: &str = "6f1c1c4e-6a43-4f8e-9d2c-2f0b5d2b7a11";

    /// A verifier that trusts [`TEST_KEY_PEM`], and that key for minting
    /// "Supabase" tokens.
    pub fn verifier() -> (UserVerifier, SigningKey) {
        let key = SigningKey::from_pem(TEST_KEY_PEM).unwrap();
        let jwk = serde_json::to_value(key.public_jwk()).unwrap();
        let keys: jsonwebtoken::jwk::JwkSet =
            serde_json::from_value(serde_json::json!({ "keys": [jwk] })).unwrap();
        (UserVerifier::with_keys(SUPABASE_URL, keys), key)
    }

    pub fn now() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs()
    }

    /// Claims of a normal signed-in-user token.
    pub fn user_claims() -> serde_json::Value {
        serde_json::json!({
            "iss": format!("{SUPABASE_URL}/auth/v1"),
            "aud": "authenticated",
            "sub": USER,
            "exp": now() + 3600,
            "role": "authenticated",
        })
    }

    #[tokio::test]
    async fn accepts_a_user_token() {
        let (v, key) = verifier();
        let token = key.sign("JWT", &user_claims()).unwrap();
        assert_eq!(v.verify(&token).await.unwrap().to_string(), USER);
    }

    #[tokio::test]
    async fn rejects_wrong_issuer_audience_expiry_and_oauth_client_tokens() {
        let (v, key) = verifier();
        let cases = [
            (
                "iss",
                serde_json::json!("https://other.supabase.co/auth/v1"),
            ),
            ("aud", serde_json::json!("anon")),
            ("exp", serde_json::json!(now() - 3600)),
            ("client_id", serde_json::json!("some-oauth-client")),
        ];
        for (claim, value) in cases {
            let mut claims = user_claims();
            claims[claim] = value;
            let token = key.sign("JWT", &claims).unwrap();
            assert!(v.verify(&token).await.is_err(), "{claim} should be refused");
        }
        let mut claims = user_claims();
        claims.as_object_mut().unwrap().remove("sub");
        let token = key.sign("JWT", &claims).unwrap();
        assert!(v.verify(&token).await.is_err(), "missing sub");
    }

    #[tokio::test]
    async fn rejects_unknown_keys_and_garbage() {
        let (v, _) = verifier();
        let other = SigningKey::from_pem(
            "-----BEGIN PRIVATE KEY-----
REDACTED
REDACTED
REDACTED
-----END PRIVATE KEY-----",
        )
        .unwrap();
        let token = other.sign("JWT", &user_claims()).unwrap();
        assert!(v.verify(&token).await.is_err(), "unknown kid");
        assert!(v.verify("not-a-jwt").await.is_err());
    }
    #[test]
    fn bearer_parsing() {
        let mut h = HeaderMap::new();
        assert_eq!(bearer(&h), None);
        h.insert(header::AUTHORIZATION, "Bearer abc".parse().unwrap());
        assert_eq!(bearer(&h), Some("abc"));
        h.insert(header::AUTHORIZATION, "bearer abc".parse().unwrap());
        assert_eq!(bearer(&h), Some("abc"));
        h.insert(header::AUTHORIZATION, "Basic abc".parse().unwrap());
        assert_eq!(bearer(&h), None);
        h.insert(header::AUTHORIZATION, "Bearer ".parse().unwrap());
        assert_eq!(bearer(&h), None);
    }
}
