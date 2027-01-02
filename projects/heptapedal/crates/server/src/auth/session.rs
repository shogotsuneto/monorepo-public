//! Session layer — method-agnostic.
//!
//! Every login method (today: email/password in [`super::password`]; later:
//! Google OAuth) ends the same way — it sets the session cookie holding a
//! Supabase access token (JWT). From there, identity resolution is identical no
//! matter how the user authenticated: read the cookie, verify the JWT, extract
//! the user. This shared layer is what lets every surface treat a logged-in
//! request the same way; only *acquiring* the cookie differs per method.
//!
//! Verification uses Supabase's **asymmetric signing keys** (ES256): the public
//! keys are fetched from the project's JWKS endpoint and cached in [`Verifier`].
//! No shared secret is involved (the legacy HS256 "JWT Secret" is not used). On
//! an unknown `kid` — i.e. Supabase rotated keys — the set is refetched.

use anyhow::Context;
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use hepta_core::auth::{AuthUser, SessionToken};
use jsonwebtoken::{Algorithm, Validation, decode, decode_header};
use serde::Deserialize;
use time::Duration;
use uuid::Uuid;

use hepta_jwks::JwksCache;

/// Name of the cookie holding the Supabase access token when cookies are
/// `Secure` (every real deployment). The `__Host-` prefix makes the browser
/// *enforce* what the attributes already say — `Secure`, `Path=/`, no `Domain`
/// — so the cookie is host-only and can't be read by, or overwritten
/// ("cookie tossing") from, a sibling subdomain such as a separately-hosted
/// authorization server.
pub const SESSION_COOKIE: &str = "__Host-hepta_session";

/// Name used when cookies are **not** `Secure` (`HEPTA_COOKIE_SECURE=false`,
/// local plain-http dev): browsers reject a `__Host-` cookie without `Secure`.
/// Also the pre-`__Host-` production name, cleared on login/logout so it
/// doesn't linger.
pub const INSECURE_SESSION_COOKIE: &str = "hepta_session";

/// The session cookie's name for the given `Secure` setting.
pub fn session_cookie_name(secure: bool) -> &'static str {
    if secure {
        SESSION_COOKIE
    } else {
        INSECURE_SESSION_COOKIE
    }
}

/// The subset of Supabase access-token claims we read. `exp`/`iss`/`aud` are
/// validated by `jsonwebtoken` from the raw token, so they don't need to appear
/// here.
#[derive(Debug, Deserialize)]
struct Claims {
    sub: Uuid,
    email: String,
    /// Present on tokens Supabase issues to *its own* OAuth clients (its OAuth
    /// server feature): a third-party app acting for the user, not the user
    /// signed in here. Never a session. (agent-auth's verifier refuses these
    /// too.)
    client_id: Option<serde_json::Value>,
}

/// Verifies Supabase access tokens against the project's JWKS (asymmetric
/// signing keys). Public keys are fetched from
/// `{SUPABASE_URL}/auth/v1/.well-known/jwks.json` and cached (see
/// [`JwksCache`] for the fetch / rotation behaviour).
pub struct Verifier {
    jwks: JwksCache,
    /// `{SUPABASE_URL}/auth/v1`, the `iss` of the project's access tokens.
    issuer: String,
    /// The one session cookie name [`resolve`](Self::resolve) reads (see
    /// [`session_cookie_name`]). Only that name: accepting the unprefixed one
    /// as a fallback under `Secure` would reopen the subdomain-tossing hole the
    /// prefix closes.
    cookie_name: &'static str,
}

impl Verifier {
    pub fn new(
        http: reqwest::Client,
        supabase_url: &str,
        apikey: String,
        cookie_secure: bool,
    ) -> Self {
        // Tokens' `iss` has no doubled slash, whatever the configured URL ends in.
        let supabase_url = supabase_url.trim_end_matches('/');
        Self {
            jwks: JwksCache::new(
                http,
                format!("{supabase_url}/auth/v1/.well-known/jwks.json"),
                Some(apikey),
            ),
            issuer: format!("{supabase_url}/auth/v1"),
            cookie_name: session_cookie_name(cookie_secure),
        }
    }

    /// A verifier with a fixed key set that never fetches.
    #[cfg(test)]
    pub(crate) fn with_keys(supabase_url: &str, jwks: JwksCache) -> Self {
        Self {
            jwks,
            issuer: format!("{supabase_url}/auth/v1"),
            cookie_name: session_cookie_name(true),
        }
    }

    /// Best-effort initial JWKS fetch (see [`JwksCache::warm`]).
    pub async fn warm(&self) {
        self.jwks.warm().await
    }

    /// Resolve the current user from the request cookies, or `None` if there is
    /// no valid session. Also returns the verified token itself, for the few
    /// places that forward it (see [`SessionToken`]).
    pub async fn resolve(&self, jar: &CookieJar) -> Option<(AuthUser, SessionToken)> {
        let token = jar.get(self.cookie_name)?.value().to_string();
        let user = self.verify(&token).await.ok()?;
        Some((user, SessionToken(token)))
    }

    /// Verify a raw Supabase access token and resolve its user: the check
    /// behind both the session cookie ([`resolve`](Self::resolve)) and the
    /// `/v1` API's bearer ([`crate::api`]), so the two cannot drift apart.
    pub async fn verify(&self, token: &str) -> anyhow::Result<AuthUser> {
        let header = decode_header(token).context("malformed token header")?;
        // Only the asymmetric algorithms Supabase signing keys use. The
        // algorithm is otherwise the token's own claim about itself: never let
        // it pick `none` or HS256 (the legacy shared secret, which we don't
        // have and don't want).
        if !matches!(header.alg, Algorithm::ES256 | Algorithm::RS256) {
            anyhow::bail!("unsupported token algorithm {:?}", header.alg);
        }
        let kid = header.kid.context("token has no kid")?;
        let key = self.jwks.decoding_key(&kid).await?;

        let mut validation = Validation::new(header.alg);
        validation.set_audience(&["authenticated"]);
        validation.set_issuer(&[&self.issuer]);
        validation.set_required_spec_claims(&["exp", "iss", "aud", "sub"]);
        let claims = decode::<Claims>(token, &key, &validation)
            .context("invalid session token")?
            .claims;
        if claims.client_id.is_some() {
            anyhow::bail!("token was issued to an OAuth client, not a signed-in user");
        }
        Ok(AuthUser {
            id: claims.sub,
            email: claims.email,
        })
    }
}

/// Add the session cookie carrying the Supabase access token. `secure` is off
/// for local http dev (see `HEPTA_COOKIE_SECURE`), which also picks the
/// unprefixed name (see [`session_cookie_name`]).
pub fn set_session(
    jar: CookieJar,
    access_token: String,
    max_age: Duration,
    secure: bool,
) -> CookieJar {
    let cookie = Cookie::build((session_cookie_name(secure), access_token))
        .http_only(true)
        .same_site(SameSite::Lax)
        .secure(secure)
        .path("/")
        .max_age(max_age)
        .build();
    clear_legacy(jar, secure).add(cookie)
}

/// Remove the session cookie (logout). The removal must carry the same
/// `Secure` / `Path` as the cookie it deletes — a `__Host-` `Set-Cookie`
/// without `Secure` is rejected by the browser, so it would never clear.
pub fn clear_session(jar: CookieJar, secure: bool) -> CookieJar {
    let jar = clear_legacy(jar, secure);
    jar.remove(
        Cookie::build((session_cookie_name(secure), ""))
            .secure(secure)
            .path("/")
            .build(),
    )
}

/// Under `Secure`, also expire a leftover unprefixed cookie from before the
/// `__Host-` rename. It's never read in that mode, but it still carries a
/// (possibly unexpired) access token, so don't leave it in the browser.
fn clear_legacy(jar: CookieJar, secure: bool) -> CookieJar {
    if secure && jar.get(INSECURE_SESSION_COOKIE).is_some() {
        jar.remove(
            Cookie::build((INSECURE_SESSION_COOKIE, ""))
                .path("/")
                .build(),
        )
    } else {
        jar
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::agent::tests::{KEY_A, jwks, sign_with};
    use axum::response::IntoResponse;
    use serde_json::{Value, json};

    const SUPABASE_URL: &str = "https://project.supabase.co";
    const USER: &str = "6f1e8c1a-3b0e-4b9c-9a51-2f7d3c4b5a69";

    /// Trusts key A as kid "a" (see [`crate::auth::agent::tests`]).
    fn verifier() -> Verifier {
        Verifier::with_keys(SUPABASE_URL, jwks("a", &KEY_A))
    }

    /// What Supabase puts in a signed-in user's access token (the part we read).
    fn session_claims() -> Value {
        let now = jsonwebtoken::get_current_timestamp();
        json!({
            "iss": format!("{SUPABASE_URL}/auth/v1"), "sub": USER,
            "aud": "authenticated", "email": "user@example.com",
            "iat": now, "exp": now + 3600,
        })
    }

    fn sign(claims: &Value) -> String {
        sign_with(&KEY_A, "a", Some("JWT"), claims)
    }

    #[tokio::test]
    async fn accepts_a_session_token() {
        let user = verifier().verify(&sign(&session_claims())).await.unwrap();
        assert_eq!(user.id.to_string(), USER);
        assert_eq!(user.email, "user@example.com");
    }

    #[tokio::test]
    async fn refuses_another_issuer_or_audience() {
        for (claim, value) in [
            ("iss", "https://other.supabase.co/auth/v1"),
            ("aud", "anon"),
        ] {
            let mut claims = session_claims();
            claims[claim] = json!(value);
            assert!(verifier().verify(&sign(&claims)).await.is_err(), "{claim}");
        }
        let mut claims = session_claims();
        claims.as_object_mut().unwrap().remove("iss");
        assert!(verifier().verify(&sign(&claims)).await.is_err(), "no iss");
    }

    #[tokio::test]
    async fn refuses_a_token_issued_to_an_oauth_client() {
        let mut claims = session_claims();
        claims["client_id"] = json!("some-third-party-app");
        let err = verifier().verify(&sign(&claims)).await.unwrap_err();
        assert!(err.to_string().contains("OAuth client"), "{err}");
    }

    #[tokio::test]
    async fn refuses_a_symmetric_algorithm() {
        // HS256 with our own kid: the header's `alg` must not choose how the
        // token is checked.
        let mut header = jsonwebtoken::Header::new(Algorithm::HS256);
        header.kid = Some("a".into());
        let token = jsonwebtoken::encode(
            &header,
            &session_claims(),
            &jsonwebtoken::EncodingKey::from_secret(b"guess"),
        )
        .unwrap();
        let err = verifier().verify(&token).await.unwrap_err();
        assert!(
            err.to_string().contains("unsupported token algorithm"),
            "{err}"
        );
    }

    #[tokio::test]
    async fn a_trailing_slash_on_the_project_url_does_not_change_the_issuer() {
        let v = Verifier::new(
            reqwest::Client::new(),
            "https://project.supabase.co/",
            "k".into(),
            true,
        );
        assert_eq!(v.issuer, "https://project.supabase.co/auth/v1");
    }

    /// The `Set-Cookie` headers a jar would emit.
    fn set_cookies(jar: CookieJar) -> Vec<String> {
        let resp = (jar, ()).into_response();
        resp.headers()
            .get_all(axum::http::header::SET_COOKIE)
            .iter()
            .map(|v| v.to_str().unwrap().to_string())
            .collect()
    }

    #[test]
    fn secure_session_uses_host_prefix_with_required_attributes() {
        let headers = set_cookies(set_session(
            CookieJar::new(),
            "tok".into(),
            Duration::hours(1),
            true,
        ));
        assert_eq!(headers.len(), 1);
        let h = &headers[0];
        assert!(h.starts_with("__Host-hepta_session=tok"), "{h}");
        assert!(
            h.contains("Secure") && h.contains("Path=/") && !h.contains("Domain"),
            "{h}"
        );
    }

    #[test]
    fn insecure_session_keeps_unprefixed_name() {
        let headers = set_cookies(set_session(
            CookieJar::new(),
            "tok".into(),
            Duration::hours(1),
            false,
        ));
        assert_eq!(headers.len(), 1);
        assert!(
            headers[0].starts_with("hepta_session=tok"),
            "{}",
            headers[0]
        );
        assert!(!headers[0].contains("Secure"), "{}", headers[0]);
    }

    #[test]
    fn secure_login_expires_a_legacy_cookie() {
        // The legacy cookie arrives from the browser (not set in this response).
        let jar = CookieJar::from_headers(&{
            let mut h = axum::http::HeaderMap::new();
            h.insert(
                axum::http::header::COOKIE,
                "hepta_session=old".parse().unwrap(),
            );
            h
        });
        let _ = jar
            .get(INSECURE_SESSION_COOKIE)
            .expect("legacy cookie present");
        let headers = set_cookies(set_session(jar, "tok".into(), Duration::hours(1), true));
        assert!(
            headers
                .iter()
                .any(|h| h.starts_with("__Host-hepta_session=tok"))
        );
        assert!(
            headers
                .iter()
                .any(|h| h.starts_with("hepta_session=;") && h.contains("Max-Age=0")),
            "{headers:?}"
        );
    }

    #[test]
    fn secure_clear_removal_carries_secure() {
        let jar = CookieJar::from_headers(&{
            let mut h = axum::http::HeaderMap::new();
            h.insert(
                axum::http::header::COOKIE,
                "__Host-hepta_session=tok".parse().unwrap(),
            );
            h
        });
        let headers = set_cookies(clear_session(jar, true));
        let h = headers
            .iter()
            .find(|h| h.starts_with("__Host-hepta_session="))
            .expect("removal emitted");
        assert!(
            h.contains("Max-Age=0") && h.contains("Secure") && h.contains("Path=/"),
            "{h}"
        );
    }
}
