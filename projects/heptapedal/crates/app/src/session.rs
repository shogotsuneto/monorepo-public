//! Session / identity domain.
//!
//! The signed-in user and the helpers that resolve it. [`current_user`] is a
//! server function (per-user data for the UI); the ssr helpers [`auth_user`] /
//! [`require_user`] read the `AuthUser` the gate stashed in request extensions
//! and are reused by the PAT server functions in [`crate::pat`].
//!
//! Also home to [`internal_error`], the shared ssr helper server functions use
//! to log an internal failure and return a generic message — kept next to the
//! other server-fn plumbing so every surface reports failures the same way.

use leptos::prelude::*;

/// The signed-in user, for display. (Not named `CurrentUser` — the `#[server]`
/// macro generates a struct of that name from the `current_user` fn.)
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct UserInfo {
    pub email: String,
}

/// Who is signed in, or `None`.
#[server]
pub async fn current_user() -> Result<Option<UserInfo>, ServerFnError> {
    Ok(auth_user().await.map(|u| UserInfo { email: u.email }))
}

/// Read the user the gate resolved and stashed in request extensions.
#[cfg(feature = "ssr")]
pub(crate) async fn auth_user() -> Option<hepta_core::auth::AuthUser> {
    use axum::Extension;
    leptos_axum::extract::<Extension<hepta_core::auth::AuthUser>>()
        .await
        .ok()
        .map(|Extension(u)| u)
}

/// Like [`auth_user`], but a server-fn error when unauthenticated. Used by every
/// server function that needs an owner (here and in [`crate::pat`]).
#[cfg(feature = "ssr")]
pub(crate) async fn require_user() -> Result<hepta_core::auth::AuthUser, ServerFnError> {
    auth_user()
        .await
        .ok_or_else(|| ServerFnError::new("not signed in"))
}

/// The signed-in user's Supabase access token, for the server functions that
/// act on agent-auth as the user (the consent and connected-apps pages). A
/// server-fn error when unauthenticated, like [`require_user`].
#[cfg(feature = "ssr")]
pub(crate) async fn session_token() -> Result<hepta_core::auth::SessionToken, ServerFnError> {
    use axum::Extension;
    leptos_axum::extract::<Extension<hepta_core::auth::SessionToken>>()
        .await
        .map(|Extension(t)| t)
        .map_err(|_| ServerFnError::new("not signed in"))
}

/// Log an internal server-function failure and return a generic error for the
/// client. Keeps the real cause (a DB / infrastructure error) in the server log
/// — via `tracing`, like the rest of the server — instead of surfacing it in the
/// UI or shipping it over the wire; the client only ever shows
/// [`crate::ui::GENERIC_ERROR`]. `context` names the operation for the log line.
#[cfg(feature = "ssr")]
pub(crate) fn internal_error(context: &str, e: impl std::fmt::Display) -> ServerFnError {
    tracing::error!("{context}: {e}");
    ServerFnError::new(crate::ui::GENERIC_ERROR)
}
