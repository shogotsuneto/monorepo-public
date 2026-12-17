//! The authorization endpoint (`GET /authorize`).
//!
//! Validates an OAuth 2.1 authorization request, stores it as a pending
//! authorization, and sends the browser to hepta's consent page. This server
//! never shows a page or authenticates the user itself; the decision happens
//! on hepta, which then calls back into this server's consent API
//! ([`crate::consent`]).
//!
//! Validation runs in the order RFC 6749 §4.1.2.1 requires. Until the client
//! and its `redirect_uri` are known to be genuine, an error is shown
//! **here** as a plain `400`, never redirected — redirecting to an unverified
//! URI would make this an open redirector. After that, errors go back to the
//! client's `redirect_uri` as `error=…`, with `state` and `iss` (RFC 9207).

use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::{RawQuery, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Redirect, Response};
use axum::{Router, routing::get};
use sqlx::PgPool;
use tower_http::set_header::SetResponseHeaderLayer;
use url::Url;

use crate::cimd::{ClientMetadata, Resolver};
use crate::metadata::{OFFLINE_ACCESS, SCOPES_SUPPORTED};
use crate::pending::{self, NewPending};

/// Granted when a request names no scope: everything the resource offers,
/// without a refresh token (unless the client registers one, see
/// [`with_offline_access`]).
const DEFAULT_SCOPE: &str = "read write";
/// `state` is opaque to us, but echoed into a URL and stored; bound it.
const MAX_STATE_LEN: usize = 2048;

pub struct AuthorizeState {
    pub pool: PgPool,
    pub resolver: Resolver,
    pub issuer: String,
    pub resource: String,
    pub consent_url: Url,
}

pub fn router(state: Arc<AuthorizeState>) -> Router {
    Router::new()
        .route("/authorize", get(authorize))
        // Every response here is specific to one request.
        .layer(SetResponseHeaderLayer::overriding(
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        ))
        .with_state(state)
}

async fn authorize(State(s): State<Arc<AuthorizeState>>, RawQuery(query): RawQuery) -> Response {
    let params = match Params::parse(query.as_deref().unwrap_or("")) {
        Ok(p) => p,
        Err(e) => return invalid_request_page(&e),
    };

    // 1. The client. Until it and its redirect URI check out, nothing redirects.
    let Some(client_id) = params.get("client_id") else {
        return invalid_request_page("missing client_id");
    };
    let client = match s.resolver.resolve(client_id).await {
        Ok(c) => c,
        Err(e) => {
            // Info, not warn: this is also how an unknown client's client_id
            // shows up, e.g. when adding a host to the allowlist.
            tracing::info!(client_id, "authorization refused: {e:#}");
            return invalid_request_page(&format!("{e:#}"));
        }
    };
    let redirect_uri = match select_redirect_uri(params.get("redirect_uri"), &client) {
        Ok(uri) => uri,
        Err(e) => {
            tracing::info!(client_id, "authorization refused: {e}");
            return invalid_request_page(&e);
        }
    };

    // 2. The rest of the request. Errors from here go back to the client.
    let state = params.get("state");
    tracing::info!(
        client_id,
        redirect_uri,
        scope = params.get("scope"),
        resource = params.get("resource"),
        code_challenge_method = params.get("code_challenge_method"),
        has_state = state.is_some(),
        "authorization request"
    );
    let req = match validate(&params, &s.resource) {
        Ok(req) => req,
        Err(e) => {
            tracing::info!(
                client_id,
                error = e.code,
                "authorization refused: {}",
                e.description
            );
            return error_redirect(redirect_uri, &e, state, &s.issuer);
        }
    };

    // 3. Park it for the consent page.
    let scope = if client.refreshes {
        with_offline_access(&req.scope)
    } else {
        req.scope
    };
    let stored = pending::insert(
        &s.pool,
        &NewPending {
            client_id,
            client_name: client.client_name.as_deref(),
            redirect_uri,
            scope: &scope,
            state,
            code_challenge: req.code_challenge,
            resource: req.resource,
        },
    )
    .await;
    match stored {
        Ok(id) => {
            let mut consent = s.consent_url.clone();
            consent
                .query_pairs_mut()
                .append_pair("authorization_id", &id);
            Redirect::to(consent.as_str()).into_response()
        }
        Err(e) => {
            tracing::error!(client_id, "storing pending authorization failed: {e:#}");
            let e = OAuthError::new("server_error", "could not start the authorization");
            error_redirect(redirect_uri, &e, state, &s.issuer)
        }
    }
}

/// Query parameters. RFC 6749 §3.1: an empty value counts as absent, and a
/// parameter may not appear twice.
pub struct Params(HashMap<String, String>);

impl Params {
    /// Also used for `/token`'s form body, which follows the same rules.
    pub fn parse(query: &str) -> Result<Self, String> {
        let mut map = HashMap::new();
        for (k, v) in url::form_urlencoded::parse(query.as_bytes()) {
            if v.is_empty() {
                continue;
            }
            if map.insert(k.to_string(), v.to_string()).is_some() {
                return Err(format!("parameter {k:?} given more than once"));
            }
        }
        Ok(Self(map))
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).map(String::as_str)
    }
    /// The parameter names, sorted. Safe to log; the values aren't.
    pub fn names(&self) -> String {
        let mut names: Vec<&str> = self.0.keys().map(String::as_str).collect();
        names.sort_unstable();
        names.join(",")
    }
}

/// The requested `redirect_uri` must exactly match one in the client's
/// metadata. It may be omitted only when the client lists exactly one.
fn select_redirect_uri<'a>(
    requested: Option<&'a str>,
    client: &'a ClientMetadata,
) -> Result<&'a str, String> {
    match requested {
        Some(uri) if client.redirect_uris.iter().any(|r| r == uri) => Ok(uri),
        Some(uri) => Err(format!(
            "redirect_uri {uri:?} is not registered for this client"
        )),
        None => match client.redirect_uris.as_slice() {
            [only] => Ok(only),
            _ => Err("missing redirect_uri (the client registers several)".to_string()),
        },
    }
}

#[derive(Debug, PartialEq)]
struct ValidRequest<'a> {
    scope: String,
    code_challenge: &'a str,
    resource: &'a str,
}

#[derive(Debug, PartialEq)]
struct OAuthError {
    code: &'static str,
    description: String,
}

impl OAuthError {
    fn new(code: &'static str, description: impl Into<String>) -> Self {
        Self {
            code,
            description: description.into(),
        }
    }
}

/// Everything after the client and redirect URI.
fn validate<'a>(params: &'a Params, resource: &'a str) -> Result<ValidRequest<'a>, OAuthError> {
    match params.get("response_type") {
        Some("code") => {}
        Some(other) => {
            return Err(OAuthError::new(
                "unsupported_response_type",
                format!("response_type {other:?} is not supported (only \"code\")"),
            ));
        }
        None => return Err(OAuthError::new("invalid_request", "missing response_type")),
    }

    // PKCE is mandatory, and only S256: a missing method would mean "plain".
    let code_challenge = params.get("code_challenge").ok_or_else(|| {
        OAuthError::new(
            "invalid_request",
            "missing code_challenge (PKCE is required)",
        )
    })?;
    if params.get("code_challenge_method") != Some("S256") {
        return Err(OAuthError::new(
            "invalid_request",
            "code_challenge_method must be S256",
        ));
    }
    // An S256 challenge is base64url(SHA-256), unpadded: exactly 43 characters.
    if code_challenge.len() != 43
        || !code_challenge
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
    {
        return Err(OAuthError::new(
            "invalid_request",
            "code_challenge is not a base64url SHA-256 value",
        ));
    }

    let scope = canonical_scope(params.get("scope"))?;

    // RFC 8707. There is one resource; a request that names none gets it, and a
    // request that names another is refused.
    match params.get("resource") {
        None => {}
        Some(r) if r == resource => {}
        Some(r) => {
            return Err(OAuthError::new(
                "invalid_target",
                format!("unknown resource {r:?}"),
            ));
        }
    }

    if params.get("state").is_some_and(|s| s.len() > MAX_STATE_LEN) {
        return Err(OAuthError::new("invalid_request", "state is too long"));
    }

    Ok(ValidRequest {
        scope,
        code_challenge,
        resource,
    })
}

/// Validate a space-separated scope and return it de-duplicated in
/// [`SCOPES_SUPPORTED`] order; absent means [`DEFAULT_SCOPE`].
fn canonical_scope(requested: Option<&str>) -> Result<String, OAuthError> {
    let Some(requested) = requested else {
        return Ok(DEFAULT_SCOPE.to_string());
    };
    let wanted: Vec<&str> = requested.split(' ').filter(|s| !s.is_empty()).collect();
    if let Some(unknown) = wanted.iter().find(|s| !SCOPES_SUPPORTED.contains(s)) {
        return Err(OAuthError::new(
            "invalid_scope",
            format!("unknown scope {unknown:?}"),
        ));
    }
    let scope: Vec<&str> = SCOPES_SUPPORTED
        .iter()
        .copied()
        .filter(|s| wanted.contains(s))
        .collect();
    if scope.is_empty() {
        return Ok(DEFAULT_SCOPE.to_string());
    }
    Ok(scope.join(" "))
}

/// Add `offline_access` to a canonical scope, keeping [`SCOPES_SUPPORTED`]
/// order. For clients that register the `refresh_token` grant: ChatGPT does,
/// but asks for `read write` only (issue #104), and without it each
/// connection would last one 10-minute access token. The consent page shows
/// it, so the user still decides.
fn with_offline_access(scope: &str) -> String {
    let wanted: Vec<&str> = scope.split(' ').chain([OFFLINE_ACCESS]).collect();
    SCOPES_SUPPORTED
        .iter()
        .copied()
        .filter(|s| wanted.contains(s))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Send `error` back to the (verified) redirect URI.
fn error_redirect(
    redirect_uri: &str,
    e: &OAuthError,
    state: Option<&str>,
    issuer: &str,
) -> Response {
    let url = response_url(
        redirect_uri,
        &[("error", e.code), ("error_description", &e.description)],
        state,
        issuer,
    );
    Redirect::to(url.as_str()).into_response()
}

/// An authorization response URL (RFC 6749 §4.1.2): `redirect_uri` with
/// `params` appended — keeping any query it already has — then `state` when
/// the request had one, and `iss` (RFC 9207). Used for errors here and for the
/// consent API's approve / deny.
pub fn response_url(
    redirect_uri: &str,
    params: &[(&str, &str)],
    state: Option<&str>,
    issuer: &str,
) -> Url {
    let mut url = Url::parse(redirect_uri).expect("redirect URIs are validated URLs");
    {
        let mut q = url.query_pairs_mut();
        for (k, v) in params {
            q.append_pair(k, v);
        }
        if let Some(state) = state {
            q.append_pair("state", state);
        }
        q.append_pair("iss", issuer);
    }
    url
}

/// An error shown here rather than redirected (see the module docs). Plain
/// text, so client-supplied values in the message can't become markup.
fn invalid_request_page(reason: &str) -> Response {
    (
        StatusCode::BAD_REQUEST,
        [
            (header::CONTENT_TYPE, "text/plain; charset=utf-8"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        format!("Invalid authorization request: {reason}\n"),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RESOURCE: &str = "https://heptapedal.com/mcp";
    const CHALLENGE: &str = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";

    fn params(q: &str) -> Params {
        Params::parse(q).unwrap()
    }

    fn base() -> String {
        format!("response_type=code&code_challenge={CHALLENGE}&code_challenge_method=S256")
    }

    #[test]
    fn params_drop_empty_values_and_refuse_duplicates() {
        let p = params("a=1&b=&c=x%20y");
        assert_eq!(p.get("a"), Some("1"));
        assert_eq!(p.get("b"), None);
        assert_eq!(p.get("c"), Some("x y"));
        assert!(Params::parse("a=1&a=2").is_err());
        assert_eq!(Params::parse("b=2&a=1&c=").unwrap().names(), "a,b");
    }

    #[test]
    fn redirect_uri_must_match_exactly_or_be_the_only_one() {
        let one = ClientMetadata {
            client_id: "https://c.example/c".into(),
            client_name: None,
            redirect_uris: vec!["https://c.example/cb".into()],
            refreshes: false,
        };
        assert_eq!(
            select_redirect_uri(Some("https://c.example/cb"), &one),
            Ok("https://c.example/cb")
        );
        assert_eq!(select_redirect_uri(None, &one), Ok("https://c.example/cb"));
        assert!(select_redirect_uri(Some("https://c.example/cb/"), &one).is_err());
        assert!(select_redirect_uri(Some("https://c.example/cb?x=1"), &one).is_err());

        let two = ClientMetadata {
            redirect_uris: vec!["https://c.example/a".into(), "https://c.example/b".into()],
            ..one
        };
        assert!(select_redirect_uri(None, &two).is_err());
        assert_eq!(
            select_redirect_uri(Some("https://c.example/b"), &two),
            Ok("https://c.example/b")
        );
    }

    #[test]
    fn accepts_a_minimal_request_with_defaults() {
        let p = params(&base());
        let req = validate(&p, RESOURCE).unwrap();
        assert_eq!(req.scope, "read write");
        assert_eq!(req.resource, RESOURCE);
        assert_eq!(req.code_challenge, CHALLENGE);
    }

    #[test]
    fn scope_is_validated_and_canonicalized() {
        let q = format!("{}&scope=offline_access%20write%20read%20write", base());
        assert_eq!(
            validate(&params(&q), RESOURCE).unwrap().scope,
            "read write offline_access"
        );
        let q = format!("{}&scope=read", base());
        assert_eq!(validate(&params(&q), RESOURCE).unwrap().scope, "read");
        let q = format!("{}&scope=read%20admin", base());
        assert_eq!(
            validate(&params(&q), RESOURCE).unwrap_err().code,
            "invalid_scope"
        );
    }

    #[test]
    fn offline_access_is_added_in_canonical_order() {
        assert_eq!(
            with_offline_access("read write"),
            "read write offline_access"
        );
        assert_eq!(with_offline_access("read"), "read offline_access");
        assert_eq!(
            with_offline_access("read offline_access"),
            "read offline_access"
        );
    }

    #[test]
    fn resource_must_be_ours_when_given() {
        let q = format!(
            "{}&resource={}",
            base(),
            url::form_urlencoded::byte_serialize(RESOURCE.as_bytes()).collect::<String>()
        );
        assert!(validate(&params(&q), RESOURCE).is_ok());
        let q = format!("{}&resource=https%3A%2F%2Fevil.example%2Fmcp", base());
        assert_eq!(
            validate(&params(&q), RESOURCE).unwrap_err().code,
            "invalid_target"
        );
    }

    #[test]
    fn rejects_bad_response_type_and_pkce() {
        let cases = [
            ("code_challenge=x", "invalid_request"), // no response_type
            ("response_type=token", "unsupported_response_type"),
            ("response_type=code", "invalid_request"), // no PKCE
            (
                &*format!("response_type=code&code_challenge={CHALLENGE}"),
                "invalid_request",
            ), // plain
            (
                &*format!(
                    "response_type=code&code_challenge={CHALLENGE}&code_challenge_method=plain"
                ),
                "invalid_request",
            ),
            (
                "response_type=code&code_challenge=short&code_challenge_method=S256",
                "invalid_request",
            ),
            (
                &*format!(
                    "response_type=code&code_challenge={}!&code_challenge_method=S256",
                    &CHALLENGE[..42]
                ),
                "invalid_request",
            ),
        ];
        for (q, code) in cases {
            assert_eq!(
                validate(&params(q), RESOURCE).unwrap_err().code,
                code,
                "{q}"
            );
        }
        let q = format!("{}&state={}", base(), "s".repeat(MAX_STATE_LEN + 1));
        assert_eq!(
            validate(&params(&q), RESOURCE).unwrap_err().code,
            "invalid_request"
        );
    }

    #[test]
    fn error_redirect_appends_error_state_and_iss() {
        let resp = error_redirect(
            "https://c.example/cb?keep=1",
            &OAuthError::new("invalid_scope", "unknown scope"),
            Some("st&ate"),
            "https://agent-auth.example.com",
        );
        assert_eq!(resp.status(), StatusCode::SEE_OTHER);
        let loc = Url::parse(resp.headers()[header::LOCATION].to_str().unwrap()).unwrap();
        let q: HashMap<_, _> = loc.query_pairs().into_owned().collect();
        assert_eq!(q["keep"], "1");
        assert_eq!(q["error"], "invalid_scope");
        assert_eq!(q["state"], "st&ate");
        assert_eq!(q["iss"], "https://agent-auth.example.com");
    }
}
