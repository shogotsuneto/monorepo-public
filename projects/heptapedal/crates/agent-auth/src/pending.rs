//! Pending authorizations: validated `/authorize` requests awaiting the user's
//! decision on hepta's consent page (table `pending_authorizations`).
//!
//! A row is created by `/authorize` and consumed exactly once by the consent
//! API: [`take`] deletes it as it reads it, so a second approve (or an approve
//! racing a deny) finds nothing.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use rand::TryRng;
use sqlx::{PgConnection, PgPool};

/// How long the user has to decide. Matches the usual authorization-code
/// lifetime; a stale consent tab simply fails and the client starts over.
pub const TTL_MINUTES: i32 = 10;

/// A validated authorization request, as stored.
pub struct NewPending<'a> {
    pub client_id: &'a str,
    pub client_name: Option<&'a str>,
    pub redirect_uri: &'a str,
    pub scope: &'a str,
    pub state: Option<&'a str>,
    pub code_challenge: &'a str,
    pub resource: &'a str,
}

/// Store `req` and return its new `authorization_id`. Also purges expired
/// rows — inserts are rare (one per connect), so this keeps the table small
/// without a background job.
pub async fn insert(pool: &PgPool, req: &NewPending<'_>) -> anyhow::Result<String> {
    sqlx::query("DELETE FROM pending_authorizations WHERE expires_at < now()")
        .execute(pool)
        .await?;

    let id = new_id();
    sqlx::query(
        "INSERT INTO pending_authorizations
             (id, client_id, client_name, redirect_uri, scope, state, code_challenge, resource,
              expires_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, now() + make_interval(mins => $9))",
    )
    .bind(&id)
    .bind(req.client_id)
    .bind(req.client_name)
    .bind(req.redirect_uri)
    .bind(req.scope)
    .bind(req.state)
    .bind(req.code_challenge)
    .bind(req.resource)
    .bind(TTL_MINUTES)
    .execute(pool)
    .await?;
    Ok(id)
}

/// A pending authorization, as read back.
#[derive(sqlx::FromRow)]
pub struct Pending {
    pub client_id: String,
    pub client_name: Option<String>,
    pub redirect_uri: String,
    pub scope: String,
    pub state: Option<String>,
    pub code_challenge: String,
    pub resource: String,
}

const COLUMNS: &str =
    "client_id, client_name, redirect_uri, scope, state, code_challenge, resource";

/// Look up an unexpired pending authorization without consuming it.
pub async fn get(pool: &PgPool, id: &str) -> sqlx::Result<Option<Pending>> {
    sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM pending_authorizations WHERE id = $1 AND expires_at > now()"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await
}

/// Consume an unexpired pending authorization: delete it and return what it
/// held. `None` if it never existed, expired, or was already decided — the
/// delete is the single-use guarantee, so run it in the same transaction as
/// whatever the decision produces.
pub async fn take(conn: &mut PgConnection, id: &str) -> sqlx::Result<Option<Pending>> {
    sqlx::query_as(&format!(
        "DELETE FROM pending_authorizations WHERE id = $1 AND expires_at > now()
         RETURNING {COLUMNS}"
    ))
    .bind(id)
    .fetch_optional(conn)
    .await
}

/// 256 random bits, base64url (43 chars).
pub fn new_id() -> String {
    let mut bytes = [0u8; 32];
    // The OS generator, directly. These ids are bearer secrets (and the
    // source of codes and refresh tokens): without randomness there is nothing
    // safe to return, so a failing generator stops the request.
    rand::rngs::SysRng
        .try_fill_bytes(&mut bytes)
        .expect("the OS random number generator failed");
    URL_SAFE_NO_PAD.encode(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_43_char_base64url_and_distinct() {
        let (a, b) = (new_id(), new_id());
        assert_eq!(a.len(), 43);
        assert!(
            a.bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
        );
        assert_ne!(a, b);
    }

    /// Against a real database: set `AGENT_AUTH_TEST_DATABASE_URL` to a
    /// migrated agent-auth database and run with `--ignored`.
    #[tokio::test]
    #[ignore = "needs AGENT_AUTH_TEST_DATABASE_URL"]
    async fn insert_stores_row_with_ttl_and_purges_expired() {
        let url = std::env::var("AGENT_AUTH_TEST_DATABASE_URL").unwrap();
        let pool = PgPool::connect(&url).await.unwrap();
        sqlx::query(
            "INSERT INTO pending_authorizations
                 (id, client_id, redirect_uri, scope, code_challenge, resource, expires_at)
             VALUES ('expired-test-row', 'c', 'r', 's', 'x', 'res', now() - interval '1 minute')",
        )
        .execute(&pool)
        .await
        .unwrap();

        let id = insert(
            &pool,
            &NewPending {
                client_id: "https://chatgpt.com/c.json",
                client_name: Some("ChatGPT"),
                redirect_uri: "https://chatgpt.com/cb",
                scope: "read write",
                state: None,
                code_challenge: "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM",
                resource: "https://heptapedal.com/mcp",
            },
        )
        .await
        .unwrap();

        let (scope, minutes): (String, f64) = sqlx::query_as(
            "SELECT scope, EXTRACT(EPOCH FROM expires_at - created_at)::float8 / 60
               FROM pending_authorizations WHERE id = $1",
        )
        .bind(&id)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(scope, "read write");
        assert!((minutes - TTL_MINUTES as f64).abs() < 0.1, "{minutes}");

        let expired: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM pending_authorizations WHERE id = 'expired-test-row'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(expired, 0, "expired row purged");

        sqlx::query("DELETE FROM pending_authorizations WHERE id = $1")
            .bind(&id)
            .execute(&pool)
            .await
            .unwrap();
    }
}
