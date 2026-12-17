//! Grants and their refresh tokens (tables `grants`, `refresh_tokens`).
//!
//! A grant is one connected app: created at `/token` when a code that grants
//! `offline_access` is exchanged, and revoked by deleting it. Its refresh
//! tokens are **rotated on every use** (OAuth 2.1 §4.3.1 requires rotation or
//! sender-constraining for public clients): each refresh marks the presented
//! token used and issues its successor. A used token presented again means two
//! parties hold the same token — the client and a thief, in some order — so
//! the whole grant is revoked and both have to start over. The one exception
//! is a prompt retry by a client that never got the successor (a lost
//! response): see [`rotate`].
//!
//! Like codes, only SHA-256 hashes of tokens are stored.

use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::codes::{self, Code};
use crate::metadata::SCOPES_SUPPORTED;
use crate::pending;

/// How long a refresh token stays usable. Each rotation issues a fresh one, so
/// a connection lasts while the app keeps using it at least this often.
pub const REFRESH_TTL_DAYS: i32 = 30;

/// A grant, as a refresh sees it.
#[derive(Debug, sqlx::FromRow)]
pub struct Grant {
    pub id: Uuid,
    pub user_id: Uuid,
    pub scope: String,
    pub resource: String,
}

/// Create a grant for a redeemed `code` and return it with its first refresh
/// token. Also purges expired refresh tokens and the grants left with none.
pub async fn create(pool: &PgPool, code: &Code) -> anyhow::Result<(Grant, String)> {
    let mut tx = pool.begin().await?;
    purge_expired(&mut tx).await?;
    let grant: Grant = sqlx::query_as(
        "INSERT INTO grants (user_id, client_id, client_name, scope, resource)
         VALUES ($1, $2, $3, $4, $5)
         RETURNING id, user_id, scope, resource",
    )
    .bind(code.user_id)
    .bind(&code.client_id)
    .bind(&code.client_name)
    .bind(&code.scope)
    .bind(&code.resource)
    .fetch_one(&mut *tx)
    .await?;
    let token = insert_token(&mut tx, grant.id).await?;
    tx.commit().await?;
    Ok((grant, token))
}

/// A grant as the user's connected-apps page lists it. Times are Unix
/// seconds.
#[derive(Debug, serde::Serialize, sqlx::FromRow)]
pub struct Listed {
    pub id: Uuid,
    pub client_id: String,
    pub client_name: Option<String>,
    pub scope: String,
    pub created_at: i64,
    pub last_used_at: i64,
}

/// `user_id`'s connected apps, most recently used first: the grants that
/// still have a usable refresh token. One whose tokens all expired is gone in
/// all but name (and purged at the next grant creation), so it isn't listed.
pub async fn list(pool: &PgPool, user_id: Uuid) -> sqlx::Result<Vec<Listed>> {
    sqlx::query_as(
        "SELECT g.id, g.client_id, g.client_name, g.scope,
                EXTRACT(EPOCH FROM g.created_at)::bigint AS created_at,
                EXTRACT(EPOCH FROM g.last_used_at)::bigint AS last_used_at
           FROM grants g
          WHERE g.user_id = $1
            AND EXISTS (SELECT 1 FROM refresh_tokens t
                         WHERE t.grant_id = g.id AND t.used_at IS NULL AND t.expires_at > now())
          ORDER BY g.last_used_at DESC",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await
}

/// Revoke `user_id`'s grant `id`, ending its refresh tokens. `false` when no
/// such grant is theirs.
pub async fn revoke(pool: &PgPool, user_id: Uuid, id: Uuid) -> sqlx::Result<bool> {
    let done = sqlx::query("DELETE FROM grants WHERE id = $1 AND user_id = $2")
        .bind(id)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

/// The outcome of presenting a refresh token.
#[derive(Debug)]
pub enum Rotation {
    /// Valid: the token is now used. `scope` is what the new access token
    /// gets (the grant's, or the narrower one asked for); `token` replaces
    /// the one presented.
    Rotated {
        grant: Grant,
        scope: String,
        token: String,
    },
    /// Already used: the grant has been revoked.
    Reused,
    /// Valid, but the requested scope isn't within the grant's. Nothing
    /// changed; the presented token still works.
    ScopeNotGranted,
    /// Unknown, expired, revoked, or issued to another client.
    Invalid,
}

/// Exchange `token`, presented by `client_id`, for its successor. `scope` is
/// the scope the client asked for, if any; it may only narrow the grant.
///
/// A used token presented again is reuse, and revokes the grant — except as a
/// retry: within [`REUSE_GRACE_SECONDS`] of its first use, and while the
/// successor it was exchanged for has never been used. The client then most
/// likely never received that successor, so it is answered again. Only hashes
/// are stored, so the same successor can't be returned; a new one is issued,
/// and the old one is marked used (not deleted), so presenting it later still
/// counts as reuse.
pub async fn rotate(
    pool: &PgPool,
    token: &str,
    client_id: &str,
    scope: Option<&str>,
) -> anyhow::Result<Rotation> {
    let hash = codes::hash(token);
    let mut tx = pool.begin().await?;
    // Lock the token, so of two concurrent refreshes with it one rotates and
    // the other sees it used.
    let presented: Option<Presented> = sqlx::query_as(
        "SELECT g.id, g.user_id, g.scope, g.resource,
                t.used_at IS NOT NULL AS used,
                t.expires_at > now() AS unexpired,
                t.used_at > now() - make_interval(secs => $3) AS in_grace,
                t.replaced_by
           FROM refresh_tokens t JOIN grants g ON g.id = t.grant_id
          WHERE t.token_hash = $1 AND g.client_id = $2
            FOR UPDATE OF t",
    )
    .bind(&hash)
    .bind(client_id)
    .bind(REUSE_GRACE_SECONDS)
    .fetch_optional(&mut *tx)
    .await?;
    // Unknown, or issued to another client: nothing to touch.
    let Some(p) = presented else {
        return Ok(Rotation::Invalid);
    };

    if !p.used {
        if !p.unexpired {
            return Ok(Rotation::Invalid);
        }
        return finish(tx, p.grant, &hash, scope, false).await;
    }

    // Used. A retry if the successor is still unused (and live); lock it, so
    // a concurrent refresh with the successor can't slip past.
    let successor_unused = match (p.in_grace, &p.replaced_by) {
        (Some(true), Some(successor)) => sqlx::query_scalar::<_, bool>(
            "SELECT true FROM refresh_tokens
              WHERE token_hash = $1 AND used_at IS NULL AND expires_at > now()
                FOR UPDATE",
        )
        .bind(successor)
        .fetch_optional(&mut *tx)
        .await?
        .is_some(),
        _ => false,
    };
    if successor_unused {
        return finish(tx, p.grant, &hash, scope, true).await;
    }

    sqlx::query("DELETE FROM grants WHERE id = $1")
        .bind(p.grant.id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    tracing::warn!(grant_id = %p.grant.id, client_id, "refresh token reused: grant revoked");
    Ok(Rotation::Reused)
}

/// How long after a refresh token's first use presenting it again is taken as
/// a retry (the response was lost) rather than reuse, provided its successor
/// was never used. Short: it is the window in which a stolen, already-used
/// token is still accepted. A retry doesn't extend it.
pub const REUSE_GRACE_SECONDS: f64 = 60.0;

/// A presented refresh token, locked, with its grant.
#[derive(sqlx::FromRow)]
struct Presented {
    #[sqlx(flatten)]
    grant: Grant,
    used: bool,
    unexpired: bool,
    /// NULL when unused.
    in_grace: Option<bool>,
    replaced_by: Option<Vec<u8>>,
}

/// Issue the successor of the token hashed `hash`, which is locked in `tx`
/// and valid (`retry`: used, but answered again; see [`rotate`]).
async fn finish(
    mut tx: sqlx::Transaction<'_, sqlx::Postgres>,
    grant: Grant,
    hash: &[u8],
    scope: Option<&str>,
    retry: bool,
) -> anyhow::Result<Rotation> {
    let Some(scope) = narrow(&grant.scope, scope) else {
        return Ok(Rotation::ScopeNotGranted);
    };
    if retry {
        // Abandon the successor the client never got.
        sqlx::query(
            "UPDATE refresh_tokens s SET used_at = now()
               FROM refresh_tokens t
              WHERE t.token_hash = $1 AND s.token_hash = t.replaced_by",
        )
        .bind(hash)
        .execute(&mut *tx)
        .await?;
        tracing::info!(grant_id = %grant.id, "refresh token retried within grace");
    }
    let token = insert_token(&mut tx, grant.id).await?;
    // used_at keeps its first value on a retry, so the grace doesn't extend.
    sqlx::query(
        "UPDATE refresh_tokens SET used_at = COALESCE(used_at, now()), replaced_by = $2
          WHERE token_hash = $1",
    )
    .bind(hash)
    .bind(codes::hash(&token))
    .execute(&mut *tx)
    .await?;
    sqlx::query("UPDATE grants SET last_used_at = now() WHERE id = $1")
        .bind(grant.id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Rotation::Rotated {
        grant,
        scope,
        token,
    })
}

/// The scope for a refresh: the grant's when none is asked for, otherwise
/// the requested one (in canonical order) if every part of it was granted.
fn narrow(granted: &str, requested: Option<&str>) -> Option<String> {
    let Some(requested) = requested else {
        return Some(granted.to_string());
    };
    let granted: Vec<&str> = granted.split(' ').collect();
    let wanted: Vec<&str> = requested.split(' ').filter(|s| !s.is_empty()).collect();
    if wanted.is_empty() || wanted.iter().any(|s| !granted.contains(s)) {
        return None;
    }
    Some(
        SCOPES_SUPPORTED
            .iter()
            .copied()
            .filter(|s| wanted.contains(s))
            .collect::<Vec<_>>()
            .join(" "),
    )
}

async fn insert_token(conn: &mut PgConnection, grant_id: Uuid) -> sqlx::Result<String> {
    // 256 random bits, base64url, like codes.
    let token = pending::new_id();
    sqlx::query(
        "INSERT INTO refresh_tokens (token_hash, grant_id, expires_at)
         VALUES ($1, $2, now() + make_interval(days => $3))",
    )
    .bind(codes::hash(&token))
    .bind(grant_id)
    .bind(REFRESH_TTL_DAYS)
    .execute(conn)
    .await?;
    Ok(token)
}

/// Drop expired refresh tokens, then grants with no usable token left: such a
/// grant can never be used again, so it no longer counts as connected.
async fn purge_expired(conn: &mut PgConnection) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM refresh_tokens WHERE expires_at < now()")
        .execute(&mut *conn)
        .await?;
    sqlx::query(
        "DELETE FROM grants g WHERE NOT EXISTS (
             SELECT 1 FROM refresh_tokens t WHERE t.grant_id = g.id AND t.used_at IS NULL)",
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn narrow_only_narrows() {
        let granted = "read write offline_access";
        assert_eq!(narrow(granted, None).as_deref(), Some(granted));
        assert_eq!(narrow(granted, Some("read")).as_deref(), Some("read"));
        assert_eq!(
            narrow(granted, Some("offline_access  read")).as_deref(),
            Some("read offline_access")
        );
        assert_eq!(narrow("read offline_access", Some("read write")), None);
        assert_eq!(narrow(granted, Some(" ")), None);
        assert_eq!(narrow(granted, Some("admin")), None);
    }

    /// Against a real database: set `AGENT_AUTH_TEST_DATABASE_URL` to a
    /// migrated agent-auth database and run with `--ignored`.
    #[tokio::test]
    #[ignore = "needs AGENT_AUTH_TEST_DATABASE_URL"]
    async fn rotation_and_reuse_detection() {
        let url = std::env::var("AGENT_AUTH_TEST_DATABASE_URL").unwrap();
        let pool = PgPool::connect(&url).await.unwrap();
        let client = "https://chatgpt.com/grants-test.json";
        let code = Code {
            user_id: Uuid::new_v4(),
            client_id: client.into(),
            client_name: Some("ChatGPT".into()),
            redirect_uri: "https://chatgpt.com/cb".into(),
            scope: "read write offline_access".into(),
            code_challenge: "x".into(),
            resource: "https://heptapedal.com/mcp".into(),
        };
        let (grant, t1) = create(&pool, &code).await.unwrap();

        // Another client can't use it, and that doesn't consume it.
        assert!(matches!(
            rotate(&pool, &t1, "https://evil.example/c.json", None)
                .await
                .unwrap(),
            Rotation::Invalid
        ));
        // A wider scope is refused without consuming it either.
        let mut narrow_code = code.clone();
        narrow_code.scope = "read offline_access".into();
        let (_, n1) = create(&pool, &narrow_code).await.unwrap();
        assert!(matches!(
            rotate(&pool, &n1, client, Some("write")).await.unwrap(),
            Rotation::ScopeNotGranted
        ));
        assert!(matches!(
            rotate(&pool, &n1, client, None).await.unwrap(),
            Rotation::Rotated { .. }
        ));

        // Rotate, narrowing the access token's scope.
        let t2 = match rotate(&pool, &t1, client, Some("read")).await.unwrap() {
            Rotation::Rotated {
                grant: g,
                scope,
                token,
            } => {
                assert_eq!(g.id, grant.id);
                assert_eq!(g.scope, "read write offline_access");
                assert_eq!(scope, "read");
                token
            }
            other => panic!("{other:?}"),
        };
        assert_ne!(t1, t2);

        let rotated = |r: Rotation| match r {
            Rotation::Rotated { token, .. } => token,
            other => panic!("{other:?}"),
        };
        // Presenting t1 again at once, t2 unused: a retry. It gets a new
        // successor, and abandons t2.
        let t2b = rotated(rotate(&pool, &t1, client, None).await.unwrap());
        assert_ne!(t2b, t2);
        // The client uses its successor; t1 again is now reuse, and revokes
        // the grant, so t3 dies with it.
        let t3 = rotated(rotate(&pool, &t2b, client, None).await.unwrap());
        assert!(matches!(
            rotate(&pool, &t1, client, None).await.unwrap(),
            Rotation::Reused
        ));
        assert!(matches!(
            rotate(&pool, &t3, client, None).await.unwrap(),
            Rotation::Invalid
        ));
        let left: i64 = sqlx::query_scalar("SELECT count(*) FROM grants WHERE id = $1")
            .bind(grant.id)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(left, 0);

        // An abandoned successor presented later is reuse.
        let (_, a1) = create(&pool, &code).await.unwrap();
        let a2 = rotated(rotate(&pool, &a1, client, None).await.unwrap());
        rotated(rotate(&pool, &a1, client, None).await.unwrap());
        assert!(matches!(
            rotate(&pool, &a2, client, None).await.unwrap(),
            Rotation::Reused
        ));

        // Past the grace, a used token is reuse even with its successor unused.
        let (_, b1) = create(&pool, &code).await.unwrap();
        let b2 = rotated(rotate(&pool, &b1, client, None).await.unwrap());
        sqlx::query(
            "UPDATE refresh_tokens SET used_at = now() - make_interval(secs => $2)
              WHERE token_hash = $1",
        )
        .bind(codes::hash(&b1))
        .bind(REUSE_GRACE_SECONDS + 1.0)
        .execute(&pool)
        .await
        .unwrap();
        assert!(matches!(
            rotate(&pool, &b1, client, None).await.unwrap(),
            Rotation::Reused
        ));
        assert!(matches!(
            rotate(&pool, &b2, client, None).await.unwrap(),
            Rotation::Invalid
        ));

        sqlx::query("DELETE FROM grants WHERE client_id = $1")
            .bind(client)
            .execute(&pool)
            .await
            .unwrap();
    }
}
