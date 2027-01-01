//! Authentication for the web surface.
//!
//! Split into two layers — the seam this design hinges on:
//!   - [`session`] — *method-agnostic*: the HttpOnly session cookie + Supabase
//!     JWT verification ([`session::Verifier`], JWKS/ES256) + identity
//!     resolution. Everything after login is here and is identical no matter how
//!     the user authenticated.
//!   - [`password`] — the *email/password* method (sign in + sign up + password
//!     reset): acquire a Supabase session, then hand off to [`session`].
//!
//! A future Google-OAuth method would be a third file (`oauth.rs`, routes
//! `/auth/google` + `/auth/callback`) that ends by calling [`session::set_session`]
//! — nothing in [`session`] or the surfaces would change.
//!
//! [`mcp`] is a different surface entirely: MCP clients authenticate with a
//! bearer token, not the web cookie — a user-issued personal access token
//! (resolved against `personal_access_tokens`) or an OAuth access token from
//! the agent authorization server ([`agent`]).

pub mod agent;
pub mod captcha;
pub mod consent;
pub mod mcp;
mod password;
pub mod session;

pub use session::Verifier;

use std::sync::Arc;

use anyhow::Context;
use axum::{
    Router,
    extract::{Request, State},
    http::{HeaderMap, header::AUTHORIZATION},
    middleware::Next,
    response::{IntoResponse, Redirect, Response},
    routing::post,
};
use axum_extra::extract::cookie::CookieJar;
use sqlx::PgPool;

/// Static auth configuration, read once from the environment at startup.
#[derive(Clone)]
pub struct AuthConfig {
    pub supabase_url: String,
    /// Supabase **publishable** key (`sb_publishable_…`, the modern replacement
    /// for the legacy `anon` key). Sent as the `apikey` header on GoTrue calls;
    /// safe to expose to clients.
    pub publishable_key: String,
    /// Mark cookies `Secure`. **On by default** (secure unless explicitly
    /// disabled); set `HEPTA_COOKIE_SECURE=false` for local http dev, where a
    /// `Secure` cookie wouldn't be sent over plain http.
    pub cookie_secure: bool,
    /// Public **origin** of this app (scheme + host, no path, no trailing slash),
    /// sent to GoTrue as `redirect_to` on the confirmation / recovery emails so
    /// their links come back here.
    ///
    /// **Optional** and environment-specific: set it for local dev / the Kind
    /// stack (`http://localhost:3000`, `http://localhost:8088`) so the links
    /// point at that server; leave it unset in a production deployment whose
    /// origin already matches the project **Site URL**, where GoTrue uses the
    /// Site URL as the default. We send the origin only — the email templates add
    /// the `/set-password` / `/reset-password` path — so **neither this value nor
    /// the Site URL may carry a trailing slash** (the template joins them with
    /// `/`; a trailing slash would double it into `//set-password`). The value
    /// must be in the Supabase **Redirect URLs** allowlist, or GoTrue drops it
    /// and falls back to the Site URL.
    pub email_redirect_base: Option<String>,
    /// Turnstile bot protection on the email-sending forms (sign up, password
    /// reset); `None` = off. See [`captcha`].
    pub captcha: Option<captcha::Captcha>,
}

impl AuthConfig {
    pub fn from_env() -> anyhow::Result<Self> {
        Ok(Self {
            supabase_url: std::env::var("SUPABASE_URL").context("SUPABASE_URL not set")?,
            publishable_key: std::env::var("SUPABASE_PUBLISHABLE_KEY")
                .context("SUPABASE_PUBLISHABLE_KEY not set")?,
            // Secure by default: only an explicit "false"/"0" turns it off.
            cookie_secure: std::env::var("HEPTA_COOKIE_SECURE")
                .map(|v| !matches!(v.as_str(), "false" | "0"))
                .unwrap_or(true),
            // Trailing slash trimmed so the template's `{{ .RedirectTo }}/…` join
            // never doubles; empty is treated as unset (→ Site URL default).
            email_redirect_base: std::env::var("HEPTA_EMAIL_REDIRECT_BASE")
                .ok()
                .map(|v| v.trim_end_matches('/').to_string())
                .filter(|v| !v.is_empty()),
            captcha: captcha::Captcha::from_env()?,
        })
    }
}

/// Shared state for the `/auth` routes (GoTrue client + DB for provisioning).
#[derive(Clone)]
pub struct AuthState {
    pub config: AuthConfig,
    pub http: reqwest::Client,
    pub pool: PgPool,
}

/// The `/auth` surface: the login methods. Mounted at `/auth`.
pub fn router(state: AuthState) -> Router {
    Router::new()
        .route("/login", post(password::login))
        .route("/signup", post(password::signup))
        .route("/signup-complete", post(password::signup_complete))
        .route("/recover", post(password::recover))
        .route("/reset", post(password::reset))
        .route("/logout", post(password::logout))
        .with_state(state)
}

/// Gating middleware for the web (Leptos) routes: redirect unauthenticated
/// requests for protected paths to `/login`. The login page, the `/auth`
/// endpoints, and static assets are public. Verification is JWKS-based — no DB.
///
/// A redirected `GET` carries the page it wanted as `/login?next=…`, so login
/// returns there — needed for the OAuth consent page, which an MCP client
/// sends a possibly signed-out browser to, with the request in its query.
pub async fn gate(
    State(verifier): State<Arc<Verifier>>,
    jar: CookieJar,
    mut req: Request,
    next: Next,
) -> Response {
    match verifier.resolve(&jar).await {
        // Authenticated: stash the identity so gated handlers (e.g. the token
        // pages) can read `Extension<AuthUser>` without re-resolving.
        // The raw token rides along for the consent page, which forwards it to
        // the agent authorization server.
        Some((user, token)) => {
            req.extensions_mut().insert(user);
            req.extensions_mut().insert(token);
            next.run(req).await
        }
        None if is_public_path(req.uri().path()) => next.run(req).await,
        None => Redirect::to(&login_url(&req)).into_response(),
    }
}

/// `/login`, with `next` set to the requested page for a `GET` (a `POST`
/// can't be replayed by a redirect, so it just goes to `/login`).
fn login_url(req: &Request) -> String {
    let Some(target) = req
        .uri()
        .path_and_query()
        .filter(|_| req.method() == axum::http::Method::GET)
        .map(|pq| pq.as_str())
        .filter(|t| safe_next(t).is_some())
    else {
        return "/login".to_string();
    };
    let next: String = url::form_urlencoded::byte_serialize(target.as_bytes()).collect();
    format!("/login?next={next}")
}

/// `next` if it's safe to redirect to after login: a path on this site
/// (`/…`), never another origin. Rejects scheme-relative `//host` and the
/// backslash variants browsers normalize into it, and control characters.
pub(crate) fn safe_next(next: &str) -> Option<&str> {
    let ok = next.starts_with('/')
        && !next.starts_with("//")
        && !next.contains('\\')
        && !next.chars().any(char::is_control)
        && next.len() <= 4096;
    ok.then_some(next)
}

fn is_public_path(path: &str) -> bool {
    // `/` is public: it serves the landing page to logged-out visitors (and the
    // dashboard once signed in — the page itself branches on the session).
    path == "/"
        || path == "/login"
        || path == "/signup"
        || path == "/set-password"
        || path == "/forgot-password"
        || path == "/reset-password"
        || path.starts_with("/auth/")
        || path.starts_with("/pkg/")
        || path == "/favicon.ico"
        || path == "/favicon.svg"
        // Server-function calls (`/api/*`) must not be *redirected* when there's
        // no session — they return data, not pages. The gate still stashes the
        // user when a session exists; each server fn enforces auth itself.
        || path.starts_with("/api/")
}

/// The token from `Authorization: Bearer <token>` (scheme case-insensitive,
/// RFC 7235 §2.1).
pub(crate) fn bearer(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = value.split_once(' ')?;
    let token = token.trim();
    (scheme.eq_ignore_ascii_case("bearer") && !token.is_empty()).then_some(token)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;

    #[test]
    fn safe_next_allows_local_paths_only() {
        for ok in ["/", "/oauth/consent?authorization_id=abc", "/browse"] {
            assert_eq!(safe_next(ok), Some(ok), "{ok}");
        }
        for bad in [
            "",
            "https://evil.example/",
            "//evil.example/",
            "/\\evil.example/",
            "\\\\evil.example",
            "javascript:alert(1)",
            "/a\nb",
        ] {
            assert_eq!(safe_next(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn login_redirect_carries_the_page_for_get_only() {
        let get = Request::get("/oauth/consent?authorization_id=a%2Bb&x=1")
            .body(Body::empty())
            .unwrap();
        assert_eq!(
            login_url(&get),
            "/login?next=%2Foauth%2Fconsent%3Fauthorization_id%3Da%252Bb%26x%3D1"
        );
        let post = Request::post("/browse").body(Body::empty()).unwrap();
        assert_eq!(login_url(&post), "/login");
    }

    #[test]
    fn bearer_parsing() {
        let mut h = HeaderMap::new();
        assert_eq!(bearer(&h), None);
        for (value, want) in [
            ("Bearer abc", Some("abc")),
            ("bearer abc", Some("abc")),
            ("Bearer  abc ", Some("abc")),
            ("Basic abc", None),
            ("Bearer ", None),
            ("Bearerabc", None),
        ] {
            h.insert(AUTHORIZATION, value.parse().unwrap());
            assert_eq!(bearer(&h), want, "{value:?}");
        }
    }
}
