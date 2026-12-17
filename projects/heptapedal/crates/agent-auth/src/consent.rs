//! The consent API: how hepta's consent page reads a pending authorization and
//! records the user's decision.
//!
//! - `GET  /authorizations/{id}` — what is being asked (client, redirect URI,
//!   scopes), for the page to show.
//! - `POST /authorizations/{id}/approve` — issue an authorization code.
//! - `POST /authorizations/{id}/deny` — refuse (`error=access_denied`).
//!
//! hepta calls these **server-to-server**, forwarding the signed-in user's
//! Supabase access token as `Authorization: Bearer …`; that token is the only
//! credential (see [`crate::supabase`]). Approve and deny answer with JSON
//! `{"redirect_to": "…"}` — the authorization response URL — rather than a
//! redirect, since the caller is hepta's server, which then sends the browser
//! there. hepta must send the browser only to that URL.
//!
//! A decision consumes the pending authorization ([`pending::take`]): the
//! first approve or deny wins, and anything after it gets `404`. Nothing here
//! can change what was requested — the code carries exactly the stored scope,
//! redirect URI and PKCE challenge.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::{Json, Router, routing::get, routing::post};
use serde::Serialize;
use serde_json::json;
use sqlx::PgPool;
use tower_http::set_header::SetResponseHeaderLayer;

use crate::authorize::response_url;
use crate::supabase::UserVerifier;
use crate::{codes, pending};

pub struct ConsentState {
    pub pool: PgPool,
    pub verifier: Arc<UserVerifier>,
    pub issuer: String,
}

pub fn router(state: Arc<ConsentState>) -> Router {
    Router::new()
        .route("/authorizations/{id}", get(show))
        .route("/authorizations/{id}/approve", post(approve))
        .route("/authorizations/{id}/deny", post(deny))
        .layer(SetResponseHeaderLayer::overriding(
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        ))
        .with_state(state)
}

/// What the consent page shows.
#[derive(Serialize)]
struct AuthorizationView {
    client_id: String,
    client_name: Option<String>,
    redirect_uri: String,
    scopes: Vec<String>,
}

async fn show(
    State(s): State<Arc<ConsentState>>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = s.verifier.authenticate(&headers).await {
        return resp;
    }
    match pending::get(&s.pool, &id).await {
        Ok(Some(p)) => Json(AuthorizationView {
            client_id: p.client_id,
            client_name: p.client_name,
            redirect_uri: p.redirect_uri,
            scopes: p.scope.split(' ').map(str::to_string).collect(),
        })
        .into_response(),
        Ok(None) => not_found(),
        Err(e) => server_error("reading pending authorization", &e.into()),
    }
}

async fn approve(
    State(s): State<Arc<ConsentState>>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    let user_id = match s.verifier.authenticate(&headers).await {
        Ok(user_id) => user_id,
        Err(resp) => return resp,
    };
    let issued = async {
        let mut tx = s.pool.begin().await?;
        let Some(p) = pending::take(&mut tx, &id).await? else {
            return Ok(None);
        };
        let code = codes::insert(&mut tx, user_id, &p).await?;
        tx.commit().await?;
        anyhow::Ok(Some((p, code)))
    }
    .await;
    match issued {
        Ok(Some((p, code))) => {
            tracing::info!(%user_id, client_id = p.client_id, scope = p.scope, "authorization approved");
            let url = response_url(
                &p.redirect_uri,
                &[("code", &code)],
                p.state.as_deref(),
                &s.issuer,
            );
            redirect_to(url)
        }
        Ok(None) => not_found(),
        Err(e) => server_error("approving authorization", &e),
    }
}

async fn deny(
    State(s): State<Arc<ConsentState>>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    let user_id = match s.verifier.authenticate(&headers).await {
        Ok(user_id) => user_id,
        Err(resp) => return resp,
    };
    let taken = async {
        let mut conn = s.pool.acquire().await?;
        anyhow::Ok(pending::take(&mut conn, &id).await?)
    }
    .await;
    match taken {
        Ok(Some(p)) => {
            tracing::info!(%user_id, client_id = p.client_id, "authorization denied");
            let url = response_url(
                &p.redirect_uri,
                &[
                    ("error", "access_denied"),
                    ("error_description", "the user denied the request"),
                ],
                p.state.as_deref(),
                &s.issuer,
            );
            redirect_to(url)
        }
        Ok(None) => not_found(),
        Err(e) => server_error("denying authorization", &e),
    }
}

fn redirect_to(url: url::Url) -> Response {
    Json(json!({ "redirect_to": url.as_str() })).into_response()
}

/// Unknown, expired, or already decided — indistinguishable on purpose; the
/// page tells the user to start again from the app.
fn not_found() -> Response {
    (StatusCode::NOT_FOUND, Json(json!({ "error": "not_found" }))).into_response()
}

fn server_error(what: &str, e: &anyhow::Error) -> Response {
    tracing::error!("{what} failed: {e:#}");
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({ "error": "server_error" })),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use axum::body::Body;
    use axum::http::Request;
    use tower::ServiceExt;

    use super::*;
    use crate::pending::NewPending;
    use crate::supabase::tests::{USER, user_claims, verifier};
    use uuid::Uuid;

    const ISSUER: &str = "https://agent-auth.example.com";

    fn app(pool: PgPool) -> (Router, crate::keys::SigningKey) {
        let (verifier, key) = verifier();
        let state = ConsentState {
            pool,
            verifier: Arc::new(verifier),
            issuer: ISSUER.to_string(),
        };
        (router(Arc::new(state)), key)
    }

    fn request(method: &str, uri: &str, token: Option<&str>) -> Request<Body> {
        let mut req = Request::builder().method(method).uri(uri);
        if let Some(token) = token {
            req = req.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
        req.body(Body::empty()).unwrap()
    }

    async fn json_body(resp: Response) -> serde_json::Value {
        let bytes = axum::body::to_bytes(resp.into_body(), 1 << 16)
            .await
            .unwrap();
        serde_json::from_slice(&bytes).unwrap()
    }

    /// Authentication comes before any database access, so this runs without
    /// one (the lazy pool never connects).
    #[tokio::test]
    async fn every_route_requires_a_valid_user_token() {
        let pool = PgPool::connect_lazy("postgres://nobody@127.0.0.1:1/none").unwrap();
        let (app, key) = app(pool);
        let mut wrong_aud = user_claims();
        wrong_aud["aud"] = json!("anon");
        let bad = key.sign("JWT", &wrong_aud).unwrap();
        for (method, uri) in [
            ("GET", "/authorizations/x"),
            ("POST", "/authorizations/x/approve"),
            ("POST", "/authorizations/x/deny"),
        ] {
            for token in [None, Some("garbage"), Some(bad.as_str())] {
                let resp = app
                    .clone()
                    .oneshot(request(method, uri, token))
                    .await
                    .unwrap();
                assert_eq!(resp.status(), StatusCode::UNAUTHORIZED, "{method} {uri}");
                assert_eq!(resp.headers()[header::CACHE_CONTROL], "no-store");
            }
        }
    }

    /// Against a real database: set `AGENT_AUTH_TEST_DATABASE_URL` to a
    /// migrated agent-auth database and run with `--ignored`.
    #[tokio::test]
    #[ignore = "needs AGENT_AUTH_TEST_DATABASE_URL"]
    async fn approve_issues_one_code_and_consumes_the_request() {
        let url = std::env::var("AGENT_AUTH_TEST_DATABASE_URL").unwrap();
        let pool = PgPool::connect(&url).await.unwrap();
        let (app, key) = app(pool.clone());
        let token = key.sign("JWT", &user_claims()).unwrap();

        let new = |state| NewPending {
            client_id: "https://chatgpt.com/c.json",
            client_name: Some("ChatGPT"),
            redirect_uri: "https://chatgpt.com/cb?keep=1",
            scope: "read write",
            state,
            code_challenge: "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM",
            resource: "https://heptapedal.com/mcp",
        };
        let id = pending::insert(&pool, &new(Some("st"))).await.unwrap();

        // Show.
        let resp = app
            .clone()
            .oneshot(request(
                "GET",
                &format!("/authorizations/{id}"),
                Some(&token),
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let view = json_body(resp).await;
        assert_eq!(view["client_name"], "ChatGPT");
        assert_eq!(view["scopes"], json!(["read", "write"]));

        // Approve: a redirect carrying code, state and iss.
        let approve_uri = format!("/authorizations/{id}/approve");
        let resp = app
            .clone()
            .oneshot(request("POST", &approve_uri, Some(&token)))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let to = url::Url::parse(json_body(resp).await["redirect_to"].as_str().unwrap()).unwrap();
        assert_eq!(to.path(), "/cb");
        let q: HashMap<_, _> = to.query_pairs().into_owned().collect();
        assert_eq!(q["keep"], "1");
        assert_eq!(q["state"], "st");
        assert_eq!(q["iss"], ISSUER);

        // The code is stored hashed, for this user, with the request's values.
        let (user_id, scope, minutes): (Uuid, String, f64) = sqlx::query_as(
            "SELECT user_id, scope, EXTRACT(EPOCH FROM expires_at - created_at)::float8 / 60
               FROM authorization_codes WHERE code_hash = $1",
        )
        .bind(codes::hash(&q["code"]))
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(user_id.to_string(), USER);
        assert_eq!(scope, "read write");
        assert!((minutes - 1.0).abs() < 0.01, "{minutes}");

        // Single use: the request is gone for show, approve and deny alike.
        for (method, uri) in [
            ("GET", format!("/authorizations/{id}")),
            ("POST", approve_uri.clone()),
            ("POST", format!("/authorizations/{id}/deny")),
        ] {
            let resp = app
                .clone()
                .oneshot(request(method, &uri, Some(&token)))
                .await
                .unwrap();
            assert_eq!(resp.status(), StatusCode::NOT_FOUND, "{method} {uri}");
        }

        // Deny: access_denied, no state when the request had none, no code.
        let id = pending::insert(&pool, &new(None)).await.unwrap();
        let resp = app
            .clone()
            .oneshot(request(
                "POST",
                &format!("/authorizations/{id}/deny"),
                Some(&token),
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let to = url::Url::parse(json_body(resp).await["redirect_to"].as_str().unwrap()).unwrap();
        let q: HashMap<_, _> = to.query_pairs().into_owned().collect();
        assert_eq!(q["error"], "access_denied");
        assert_eq!(q["iss"], ISSUER);
        assert!(!q.contains_key("state") && !q.contains_key("code"));

        sqlx::query("DELETE FROM authorization_codes WHERE user_id = $1")
            .bind(user_id)
            .execute(&pool)
            .await
            .unwrap();
    }
}
