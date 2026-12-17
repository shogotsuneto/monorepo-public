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

use axum::http::{HeaderMap, header::AUTHORIZATION};
use sqlx::PgPool;
use uuid::Uuid;

use super::agent::{AgentToken, AgentTokenVerifier};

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

/// The token from `Authorization: Bearer <token>` (scheme case-insensitive,
/// RFC 7235 §2.1).
fn bearer(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = value.split_once(' ')?;
    let token = token.trim();
    (scheme.eq_ignore_ascii_case("bearer") && !token.is_empty()).then_some(token)
}

#[cfg(test)]
mod tests {
    use super::*;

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
