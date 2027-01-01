//! MCP credential resolution.
//!
//! An MCP request's `Authorization: Bearer …` is one of two credentials,
//! told apart by shape:
//!
//! - a user-issued opaque **personal access token** (`hep_pat_…`), looked up
//!   by hash in [`hepta_core::pat`] — what clients that take a header use
//!   (Claude Code);
//! - otherwise an **agent access token**, a JWT from the agent authorization
//!   server, verified by [`super::agent`] — what OAuth-only clients use
//!   (ChatGPT). Accepted only when OAuth is configured.
//!
//! The `/mcp` *protocol* surface that calls [`resolve`] lives in [`crate::mcp`].

use axum::http::HeaderMap;
use sqlx::PgPool;
use uuid::Uuid;

use super::agent::{AgentToken, AgentTokenVerifier};
use super::bearer;

/// Who a request authenticated as.
pub enum Credential {
    /// A PAT: full access to its owner's data.
    Pat { user_id: Uuid },
    /// An agent token: its user, limited to its scope.
    Agent(AgentToken),
}

pub enum Resolution {
    Authenticated(Credential),
    /// No bearer token at all: the client should go and get one.
    Missing,
    /// A token that isn't valid (RFC 6750 `invalid_token`).
    Invalid,
}

/// Resolve an inbound request's bearer token. `agent_token_verifier` is `None`
/// when OAuth is off, and then only PATs are accepted.
pub async fn resolve(
    pool: &PgPool,
    agent_token_verifier: Option<&AgentTokenVerifier>,
    headers: &HeaderMap,
) -> Resolution {
    let Some(token) = bearer(headers) else {
        return Resolution::Missing;
    };
    if hepta_core::pat::looks_like_pat(token) {
        return match hepta_core::pat::resolve(pool, token).await {
            Ok(Some(user_id)) => Resolution::Authenticated(Credential::Pat { user_id }),
            Ok(None) => Resolution::Invalid,
            Err(e) => {
                tracing::error!("PAT lookup failed: {e:#}");
                Resolution::Invalid
            }
        };
    }
    let Some(agent_token_verifier) = agent_token_verifier else {
        return Resolution::Invalid;
    };
    match agent_token_verifier.verify(token).await {
        Ok(t) => Resolution::Authenticated(Credential::Agent(t)),
        Err(e) => {
            tracing::info!("agent token refused: {e:#}");
            Resolution::Invalid
        }
    }
}
