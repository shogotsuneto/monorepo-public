//! Storage for user-issued personal access tokens (`personal_access_tokens`).
//!
//! These are opaque bearer tokens (PATs) a signed-in user mints; today the only
//! surface that accepts one is MCP, but the credential is surface-agnostic (a
//! per-token scope would be an added column, not a different table). This is the
//! data layer only: it stores and looks up tokens by their **SHA-256 hash** and
//! never sees plaintext — generating tokens and hashing inbound ones is the
//! server's job (`hepta-server`'s `auth::mcp`). Like the other entities,
//! reads/writes are scoped by `user_id`; token *resolution* is the one
//! exception, keyed by the hash (the hash *is* the credential).

use anyhow::Context;
use base64::Engine;
use rand::TryRng;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

/// Prefix that makes a Heptapedal PAT recognisable (cf. GitHub's `ghp_…`).
const PAT_PREFIX: &str = "hep_pat_";
/// Characters of the plaintext kept for display in the management UI.
const DISPLAY_PREFIX_LEN: usize = 16;

/// A PAT as shown in the management UI — metadata only, never the secret.
#[derive(Debug, Clone, sqlx::FromRow, Serialize, Deserialize)]
pub struct PatInfo {
    pub id: Uuid,
    pub name: String,
    /// First characters of the token, for recognising it in a list.
    pub prefix: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_used_at: Option<OffsetDateTime>,
}

/// Issue a new PAT for a user: generate `hep_pat_` + base64url(32 random bytes),
/// store its SHA-256 hash, and return the **plaintext** — the only time it's
/// available. PATs are high-entropy random, so a fast hash is the right choice
/// (no slow KDF).
pub async fn issue(pool: &PgPool, user_id: Uuid, name: &str) -> anyhow::Result<String> {
    let mut bytes = [0u8; 32];
    // The OS generator, directly: a token is only as good as its randomness,
    // so a failure to read it is an error, never a fallback.
    rand::rngs::SysRng
        .try_fill_bytes(&mut bytes)
        .context("the OS random number generator failed")?;
    let plaintext = format!(
        "{PAT_PREFIX}{}",
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
    );
    let prefix: String = plaintext.chars().take(DISPLAY_PREFIX_LEN).collect();
    insert(pool, user_id, name, &hash(&plaintext), &prefix).await?;
    Ok(plaintext)
}

/// Whether `token` has a PAT's shape — how `/mcp` tells a PAT from an OAuth
/// access token (a JWT, which can't start with this prefix).
pub fn looks_like_pat(token: &str) -> bool {
    token.starts_with(PAT_PREFIX)
}

/// SHA-256 of a token's plaintext — what we store and look up by.
pub fn hash(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

/// Resolve a PAT's plaintext to its owning `user_id` (hashes, then looks up).
pub async fn resolve(pool: &PgPool, token: &str) -> anyhow::Result<Option<Uuid>> {
    resolve_hash(pool, &hash(token)).await
}

/// Store a new PAT row (hash + display prefix). Internal — callers use
/// [`issue`].
async fn insert(
    pool: &PgPool,
    user_id: Uuid,
    name: &str,
    token_hash: &[u8],
    token_prefix: &str,
) -> anyhow::Result<Uuid> {
    sqlx::query_scalar(
        r#"
        INSERT INTO personal_access_tokens (user_id, name, token_hash, token_prefix)
        VALUES ($1, $2, $3, $4)
        RETURNING id
        "#,
    )
    .bind(user_id)
    .bind(name)
    .bind(token_hash)
    .bind(token_prefix)
    .fetch_one(pool)
    .await
    .context("insert personal_access_token failed")
}

/// List a user's active (non-revoked) PATs, newest first.
pub async fn list(pool: &PgPool, user_id: Uuid) -> anyhow::Result<Vec<PatInfo>> {
    sqlx::query_as::<_, PatInfo>(
        r#"
        SELECT id, name, token_prefix AS prefix, created_at, last_used_at
        FROM personal_access_tokens
        WHERE user_id = $1 AND revoked_at IS NULL
        ORDER BY created_at DESC
        "#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await
    .context("list personal_access_tokens failed")
}

/// Revoke a PAT the caller owns. Returns `false` if no active token with that
/// id belongs to the user (already revoked, or not theirs).
pub async fn revoke(pool: &PgPool, user_id: Uuid, id: Uuid) -> anyhow::Result<bool> {
    let result = sqlx::query(
        r#"
        UPDATE personal_access_tokens
        SET revoked_at = now()
        WHERE id = $1 AND user_id = $2 AND revoked_at IS NULL
        "#,
    )
    .bind(id)
    .bind(user_id)
    .execute(pool)
    .await
    .context("revoke personal_access_token failed")?;
    Ok(result.rows_affected() > 0)
}

/// Resolve a token hash to its owner, or `None` if there is no active token with
/// that hash. On a hit, stamps `last_used_at` so the UI can show activity.
pub async fn resolve_hash(pool: &PgPool, token_hash: &[u8]) -> anyhow::Result<Option<Uuid>> {
    sqlx::query_scalar::<_, Uuid>(
        r#"
        UPDATE personal_access_tokens
        SET last_used_at = now()
        WHERE token_hash = $1 AND revoked_at IS NULL
        RETURNING user_id
        "#,
    )
    .bind(token_hash)
    .fetch_optional(pool)
    .await
    .context("resolve personal_access_token failed")
}
