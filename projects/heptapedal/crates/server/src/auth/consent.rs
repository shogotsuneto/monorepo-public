//! `POST /oauth/consent/decision` — the approve / deny buttons of the OAuth
//! consent page (issue #84; the page itself is `hepta_app`'s `consent`).
//!
//! A plain form POST, not a server function, because the answer is a redirect
//! to *another site* (the MCP client's `redirect_uri`): a `303` the browser
//! follows natively, with or without the wasm bundle. The decision is recorded
//! on the agent authorization server with the user's own Supabase token, and
//! the browser is sent **only** to the URL that server returns.
//!
//! Behind the cookie gate, so the user is signed in. Cross-site forgery is
//! covered by the session cookie being `SameSite=Lax`: a POST from another
//! site arrives without it and is bounced to `/login`.

use std::sync::Arc;

use axum::response::{IntoResponse, Redirect, Response};
use axum::{Extension, Form, Router, extract::State, routing::post};
use hepta_core::agent_auth::{AgentAuthClient, Decision, is_authorization_id};
use hepta_core::auth::{AuthUser, SessionToken};
use serde::Deserialize;

pub const DECISION_PATH: &str = "/oauth/consent/decision";

pub fn router<S: Clone + Send + Sync + 'static>(client: Arc<AgentAuthClient>) -> Router<S> {
    Router::new()
        .route(DECISION_PATH, post(decide))
        .with_state(client)
}

#[derive(Deserialize)]
struct DecisionForm {
    authorization_id: String,
    /// `approve` or `deny` — the value of the button pressed.
    decision: String,
}

async fn decide(
    State(client): State<Arc<AgentAuthClient>>,
    user: Option<Extension<AuthUser>>,
    token: Option<Extension<SessionToken>>,
    Form(form): Form<DecisionForm>,
) -> Response {
    // The gate guarantees both; without them, start over at login.
    let (Some(Extension(user)), Some(Extension(token))) = (user, token) else {
        return Redirect::to("/login").into_response();
    };
    let id = &form.authorization_id;
    if !is_authorization_id(id) {
        return Redirect::to("/oauth/consent").into_response();
    }
    let decision = match form.decision.as_str() {
        "approve" => Decision::Approve,
        "deny" => Decision::Deny,
        _ => return back_to_page(id, true),
    };

    match client.decide(id, &token, decision).await {
        Ok(Some(to)) => {
            tracing::info!(user_id = %user.id, ?decision, "agent authorization decided");
            Redirect::to(to.as_str()).into_response()
        }
        // Expired or already decided: the page explains.
        Ok(None) => back_to_page(id, false),
        Err(e) => {
            tracing::error!(user_id = %user.id, "recording the consent decision failed: {e:#}");
            back_to_page(id, true)
        }
    }
}

/// Back to the consent page for `id` (validated, so URL-safe as is).
fn back_to_page(id: &str, error: bool) -> Response {
    let error = if error { "&error=1" } else { "" };
    Redirect::to(&format!("/oauth/consent?authorization_id={id}{error}")).into_response()
}
