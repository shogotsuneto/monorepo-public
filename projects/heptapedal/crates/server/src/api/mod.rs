//! The core's JSON API for clients other than the Leptos UI, nested at `/v1`.
//!
//! Its first client is the Next.js frontend's server (a backend-for-frontend):
//! it signs the user in with Supabase and calls this API with the user's
//! Supabase access token as `Authorization: Bearer …`. The token is checked by
//! the same [`Verifier`] as the Leptos session cookie, and the user is only ever
//! the token's `sub` (specs/019-heptapedal-web-browse/research.md, R1 and R2;
//! the contract is in its `contracts/core-api.md`).
//!
//! Unlike the Leptos server functions at `/api`, which only the Leptos UI
//! calls, this is a stable API: a change that removes or changes a field goes
//! under a new prefix.

mod browse;

use std::sync::Arc;

use axum::{
    Json, Router,
    extract::FromRequestParts,
    http::{HeaderValue, StatusCode, header::WWW_AUTHENTICATE, request::Parts},
    response::{IntoResponse, Response},
    routing::get,
};
use hepta_core::auth::AuthUser;
use serde_json::json;

use crate::auth::{Verifier, bearer};

pub use browse::{BrowseSource, PgBrowse};

/// What the `/v1` handlers share: the token verifier and where the data comes
/// from (the database in the server, an in-memory fake in the tests).
pub struct ApiState<S> {
    verifier: Arc<Verifier>,
    source: S,
}

impl<S: Clone> Clone for ApiState<S> {
    fn clone(&self) -> Self {
        Self {
            verifier: self.verifier.clone(),
            source: self.source.clone(),
        }
    }
}

/// The `/v1` surface. Mounted outside the web cookie gate: every route
/// authenticates with the bearer itself, through [`ApiUser`].
pub fn router<S>(verifier: Arc<Verifier>, source: S) -> Router
where
    S: BrowseSource + Clone + Send + Sync + 'static,
{
    Router::new()
        .route("/browse", get(browse::browse::<S>))
        .with_state(ApiState { verifier, source })
}

/// The user a `/v1` request authenticated as. Extracting it refuses the
/// request with `401` when the bearer is missing or not a valid session token.
pub struct ApiUser(pub AuthUser);

impl<S> FromRequestParts<ApiState<S>> for ApiUser
where
    S: Send + Sync,
{
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &ApiState<S>,
    ) -> Result<Self, Self::Rejection> {
        let Some(token) = bearer(&parts.headers) else {
            return Err(unauthorized());
        };
        match state.verifier.verify(token).await {
            Ok(user) => Ok(Self(user)),
            Err(e) => {
                // The reason only: the token is a credential.
                tracing::info!("api: token refused: {e:#}");
                Err(unauthorized())
            }
        }
    }
}

fn unauthorized() -> Response {
    let mut resp = (
        StatusCode::UNAUTHORIZED,
        Json(json!({ "error": "unauthorized" })),
    )
        .into_response();
    resp.headers_mut()
        .insert(WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
    resp
}

fn internal(context: &str, e: anyhow::Error) -> Response {
    tracing::error!("api: {context}: {e:#}");
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({ "error": "internal" })),
    )
        .into_response()
}
