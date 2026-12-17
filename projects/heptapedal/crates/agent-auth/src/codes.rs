//! Authorization codes (table `authorization_codes`): issued when the user
//! approves, redeemed once at `/token`.
//!
//! Only the code's SHA-256 is stored. The code itself exists in exactly one
//! place — the redirect to the client — so neither a database dump nor a log
//! line can be redeemed.

use sha2::{Digest, Sha256};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::pending::{self, Pending};

/// How long the client has to redeem a code. It does so immediately after the
/// redirect, so a minute is generous (RFC 6749 §4.1.2 recommends at most 10).
pub const TTL_SECONDS: i32 = 60;

/// SHA-256 of a code, as stored.
pub fn hash(code: &str) -> Vec<u8> {
    Sha256::digest(code.as_bytes()).to_vec()
}

/// Issue a code for `user_id` approving `req`, and return it. Also purges
/// expired codes.
pub async fn insert(conn: &mut PgConnection, user_id: Uuid, req: &Pending) -> sqlx::Result<String> {
    sqlx::query("DELETE FROM authorization_codes WHERE expires_at < now()")
        .execute(&mut *conn)
        .await?;

    // Same shape as an authorization id: 256 random bits, base64url.
    let code = pending::new_id();
    sqlx::query(
        "INSERT INTO authorization_codes
             (code_hash, user_id, client_id, client_name, redirect_uri, scope, code_challenge,
              resource, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, now() + make_interval(secs => $9))",
    )
    .bind(hash(&code))
    .bind(user_id)
    .bind(&req.client_id)
    .bind(&req.client_name)
    .bind(&req.redirect_uri)
    .bind(&req.scope)
    .bind(&req.code_challenge)
    .bind(&req.resource)
    .bind(TTL_SECONDS)
    .execute(&mut *conn)
    .await?;
    Ok(code)
}

/// An authorization code, as redeemed.
#[derive(Clone, sqlx::FromRow)]
pub struct Code {
    pub user_id: Uuid,
    pub client_id: String,
    pub client_name: Option<String>,
    pub redirect_uri: String,
    pub scope: String,
    pub code_challenge: String,
    pub resource: String,
}

/// Redeem an unexpired code: delete it and return what it held. `None` if it
/// never existed, expired, or was already redeemed. The delete is the
/// single-use guarantee, and it happens before the caller checks PKCE, so a
/// wrong verifier burns the code too (RFC 6749 §10.5).
pub async fn take(pool: &PgPool, code: &str) -> sqlx::Result<Option<Code>> {
    sqlx::query_as(
        "DELETE FROM authorization_codes WHERE code_hash = $1 AND expires_at > now()
         RETURNING user_id, client_id, client_name, redirect_uri, scope, code_challenge,
                   resource",
    )
    .bind(hash(code))
    .fetch_optional(pool)
    .await
}
