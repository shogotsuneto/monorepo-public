//! Database connection helper.

use anyhow::Context;
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;

/// Connect to Postgres using `DATABASE_URL`.
///
/// Pool size is intentionally small for a single-user developer workload;
/// raise it when introducing the HTTP/MCP servers.
pub async fn connect() -> anyhow::Result<PgPool> {
    let url =
        std::env::var("DATABASE_URL").context("DATABASE_URL is not set (see .envrc.example)")?;
    let pool = PgPoolOptions::new()
        .max_connections(4)
        .connect(&url)
        .await
        .context("failed to connect to Postgres")?;
    Ok(pool)
}
