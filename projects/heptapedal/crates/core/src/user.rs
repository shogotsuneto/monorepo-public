//! Dev-time user provisioning.
//!
//! In production this will be driven by Supabase signup events; the CLI
//! relies on [`ensure_user`] to make a hardcoded `HEPTA_USER_ID` usable
//! without manually inserting a row.

use anyhow::Context;
use sqlx::PgPool;
use uuid::Uuid;

/// Ensure a user row exists with the given id and email. Idempotent.
pub async fn ensure_user(pool: &PgPool, id: Uuid, email: &str) -> anyhow::Result<()> {
    sqlx::query(
        r#"
        INSERT INTO users (id, email)
        VALUES ($1, $2)
        ON CONFLICT (id) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(email)
    .execute(pool)
    .await
    .context("failed to insert user")?;
    Ok(())
}
