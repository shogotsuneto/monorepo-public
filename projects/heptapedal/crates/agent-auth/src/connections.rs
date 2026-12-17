//! The connected-apps API: how hepta's `/connections` page lists a user's
//! grants and revokes one.
//!
//! - `GET    /grants` — the signed-in user's connected apps.
//! - `DELETE /grants/{id}` — disconnect one: `204`, or `404` if it isn't
//!   theirs.
//!
//! Called server-to-server by hepta with the user's Supabase access token, as
//! the consent API is ([`crate::consent`]); that token is the only credential,
//! and every query is scoped to its user.
//!
//! Revoking ends the grant's refresh tokens at once. Access tokens already
//! issued can't be recalled; they run out within
//! [`crate::token::ACCESS_TTL_SECONDS`].

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::{Json, Router, routing::delete, routing::get};
use serde_json::json;
use sqlx::PgPool;
use tower_http::set_header::SetResponseHeaderLayer;
use uuid::Uuid;

use crate::grants;
use crate::supabase::UserVerifier;

pub struct ConnectionsState {
    pub pool: PgPool,
    pub verifier: Arc<UserVerifier>,
}

pub fn router(state: Arc<ConnectionsState>) -> Router {
    Router::new()
        .route("/grants", get(list))
        .route("/grants/{id}", delete(revoke))
        .layer(SetResponseHeaderLayer::overriding(
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        ))
        .with_state(state)
}

async fn list(State(s): State<Arc<ConnectionsState>>, headers: HeaderMap) -> Response {
    let user_id = match s.verifier.authenticate(&headers).await {
        Ok(user_id) => user_id,
        Err(resp) => return resp,
    };
    match grants::list(&s.pool, user_id).await {
        Ok(list) => Json(json!({ "grants": list })).into_response(),
        Err(e) => server_error("listing grants", &e.into()),
    }
}

async fn revoke(
    State(s): State<Arc<ConnectionsState>>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    let user_id = match s.verifier.authenticate(&headers).await {
        Ok(user_id) => user_id,
        Err(resp) => return resp,
    };
    // Not a UUID: can't be one of theirs.
    let Ok(id) = id.parse::<Uuid>() else {
        return not_found();
    };
    match grants::revoke(&s.pool, user_id, id).await {
        Ok(true) => {
            tracing::info!(%user_id, grant_id = %id, "grant revoked by the user");
            StatusCode::NO_CONTENT.into_response()
        }
        Ok(false) => not_found(),
        Err(e) => server_error("revoking a grant", &e.into()),
    }
}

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
    use axum::body::Body;
    use axum::http::Request;
    use tower::ServiceExt;

    use super::*;
    use crate::codes::Code;
    use crate::supabase::tests::{USER, user_claims, verifier};

    fn app(pool: PgPool) -> (Router, String) {
        let (verifier, key) = verifier();
        let token = key.sign("JWT", &user_claims()).unwrap();
        let state = ConnectionsState {
            pool,
            verifier: Arc::new(verifier),
        };
        (router(Arc::new(state)), token)
    }

    fn request(method: &str, uri: &str, token: Option<&str>) -> Request<Body> {
        let mut req = Request::builder().method(method).uri(uri);
        if let Some(token) = token {
            req = req.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
        req.body(Body::empty()).unwrap()
    }

    #[tokio::test]
    async fn every_route_requires_a_valid_user_token() {
        let pool = PgPool::connect_lazy("postgres://nobody@127.0.0.1:1/none").unwrap();
        let (app, _) = app(pool);
        for (method, uri) in [
            ("GET", "/grants".to_string()),
            ("DELETE", format!("/grants/{}", Uuid::new_v4())),
        ] {
            for token in [None, Some("garbage")] {
                let resp = app
                    .clone()
                    .oneshot(request(method, &uri, token))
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
    async fn lists_and_revokes_only_the_users_own_grants() {
        let url = std::env::var("AGENT_AUTH_TEST_DATABASE_URL").unwrap();
        let pool = PgPool::connect(&url).await.unwrap();
        let (app, token) = app(pool.clone());
        let me: Uuid = USER.parse().unwrap();
        sqlx::query("DELETE FROM grants WHERE user_id = $1")
            .bind(me)
            .execute(&pool)
            .await
            .unwrap();
        let code = |user_id| Code {
            user_id,
            client_id: "https://chatgpt.com/connections-test.json".into(),
            client_name: Some("ChatGPT".into()),
            redirect_uri: "https://chatgpt.com/cb".into(),
            scope: "read offline_access".into(),
            code_challenge: "x".into(),
            resource: "https://heptapedal.com/mcp".into(),
        };
        let (mine, _) = grants::create(&pool, &code(me)).await.unwrap();
        let (theirs, _) = grants::create(&pool, &code(Uuid::new_v4())).await.unwrap();

        let list = |app: Router| {
            let token = token.clone();
            async move {
                let resp = app
                    .oneshot(request("GET", "/grants", Some(&token)))
                    .await
                    .unwrap();
                assert_eq!(resp.status(), StatusCode::OK);
                let bytes = axum::body::to_bytes(resp.into_body(), 1 << 16)
                    .await
                    .unwrap();
                serde_json::from_slice::<serde_json::Value>(&bytes).unwrap()["grants"].clone()
            }
        };
        let listed = list(app.clone()).await;
        let listed = listed.as_array().unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0]["id"], mine.id.to_string());
        assert_eq!(listed[0]["client_name"], "ChatGPT");
        assert_eq!(listed[0]["scope"], "read offline_access");
        assert!(listed[0]["created_at"].as_i64().unwrap() > 1_700_000_000);

        // Someone else's grant (or a malformed id) is a 404, and stays.
        for id in [theirs.id.to_string(), "not-a-uuid".to_string()] {
            let resp = app
                .clone()
                .oneshot(request("DELETE", &format!("/grants/{id}"), Some(&token)))
                .await
                .unwrap();
            assert_eq!(resp.status(), StatusCode::NOT_FOUND, "{id}");
        }
        let resp = app
            .clone()
            .oneshot(request(
                "DELETE",
                &format!("/grants/{}", mine.id),
                Some(&token),
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::NO_CONTENT);
        assert_eq!(list(app.clone()).await, serde_json::json!([]));

        let left: i64 = sqlx::query_scalar("SELECT count(*) FROM grants WHERE id = $1")
            .bind(theirs.id)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(left, 1);
        sqlx::query("DELETE FROM grants WHERE id = $1")
            .bind(theirs.id)
            .execute(&pool)
            .await
            .unwrap();
    }
}
