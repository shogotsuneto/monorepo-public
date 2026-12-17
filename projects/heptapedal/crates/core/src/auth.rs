//! Shared identity type.
//!
//! Lives in `core` so both the server (which resolves it from a Supabase
//! session — see `hepta-server`'s `auth::session`) and the web UI's `#[server]`
//! functions (which read it after the gate has resolved it) can name it. The
//! resolution *mechanism* (JWKS verification, cookies) stays in the server; this
//! is just the resolved result.

use uuid::Uuid;

/// An authenticated user. `id` is the Supabase user UUID (`sub`), which is also
/// our `users.id`.
#[derive(Debug, Clone)]
pub struct AuthUser {
    pub id: Uuid,
    pub email: String,
}

/// The raw Supabase access token behind the current session — stashed next to
/// [`AuthUser`] by the server's gate, for forwarding to a service that verifies
/// the user itself (the agent authorization server's consent API, see
/// [`crate::agent_auth`]). A credential: never log it. `Debug` is redacted.
#[derive(Clone)]
pub struct SessionToken(pub String);

impl std::fmt::Debug for SessionToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SessionToken(..)")
    }
}
