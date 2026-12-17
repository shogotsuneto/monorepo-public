//! Many-to-many between prompts and stories.
//!
//! Each `Link` records a candidate mapping: "this story is usable as
//! an answer to this prompt." Optional `notes` capture per-link
//! delivery hints ("open with the punchline", "use the short version").
//!
//! Operations are user-scoped: linking requires that the caller owns
//! both the prompt and the story being linked; unlink and list
//! similarly filter by ownership.

use anyhow::Context;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

/// One link row.
#[derive(Debug, Clone, sqlx::FromRow, Serialize, Deserialize)]
pub struct Link {
    pub prompt_id: Uuid,
    pub story_id: Uuid,
    pub notes: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

/// Create (or upsert) a link between a prompt and a story.
///
/// Both ids must belong to `user_id`; the SQL uses a `WHERE EXISTS`
/// check on `prompts` and `stories` so a caller can't link to another
/// user's row by guessing an id. Returns `true` when the link
/// landed (created or updated), `false` when either id is not owned by
/// the caller.
///
/// Re-linking the same pair refreshes `notes` (last write wins) and
/// keeps the original `created_at` — useful for editing the delivery
/// hint without losing history.
pub async fn link(
    pool: &PgPool,
    user_id: Uuid,
    prompt_id: Uuid,
    story_id: Uuid,
    notes: Option<&str>,
) -> anyhow::Result<bool> {
    if let Some(notes) = notes {
        crate::limits::check_notes(notes)?;
    }
    let result = sqlx::query(
        r#"
        INSERT INTO prompt_story_links (prompt_id, story_id, notes)
        SELECT $1, $2, $3
        WHERE EXISTS (SELECT 1 FROM prompts  WHERE id = $1 AND user_id = $4)
          AND EXISTS (SELECT 1 FROM stories WHERE id = $2 AND user_id = $4)
        ON CONFLICT (prompt_id, story_id)
        DO UPDATE SET notes = EXCLUDED.notes
        "#,
    )
    .bind(prompt_id)
    .bind(story_id)
    .bind(notes)
    .bind(user_id)
    .execute(pool)
    .await
    .context("insert prompt_story_links failed")?;
    Ok(result.rows_affected() > 0)
}

/// Remove a link. Returns `true` when a row was deleted, `false`
/// otherwise (either the link didn't exist, or one of the ids isn't
/// owned by the caller — collapsed to avoid existence probing).
pub async fn unlink(
    pool: &PgPool,
    user_id: Uuid,
    prompt_id: Uuid,
    story_id: Uuid,
) -> anyhow::Result<bool> {
    let result = sqlx::query(
        r#"
        DELETE FROM prompt_story_links l
        USING prompts p
        WHERE l.prompt_id = $1
          AND l.story_id  = $2
          AND p.id = l.prompt_id
          AND p.user_id = $3
        "#,
    )
    .bind(prompt_id)
    .bind(story_id)
    .bind(user_id)
    .execute(pool)
    .await
    .context("delete prompt_story_links failed")?;
    Ok(result.rows_affected() > 0)
}

/// List the stories linked to a prompt (newest link first).
///
/// Returns `None` if the prompt doesn't belong to `user_id` so callers
/// can distinguish "no links" from "not your prompt." The non-existent
/// prompt case also yields `None`.
pub async fn list_stories_for_prompt(
    pool: &PgPool,
    user_id: Uuid,
    prompt_id: Uuid,
) -> anyhow::Result<Option<Vec<Link>>> {
    if !owns_prompt(pool, user_id, prompt_id).await? {
        return Ok(None);
    }
    let rows: Vec<Link> = sqlx::query_as::<_, Link>(
        r#"
        SELECT prompt_id, story_id, notes, created_at
        FROM prompt_story_links
        WHERE prompt_id = $1
        ORDER BY created_at DESC
        "#,
    )
    .bind(prompt_id)
    .fetch_all(pool)
    .await
    .context("list links for prompt failed")?;
    Ok(Some(rows))
}

/// List the prompts linked to a story (newest link first). `None`
/// follows the same convention as [`list_stories_for_prompt`].
pub async fn list_prompts_for_story(
    pool: &PgPool,
    user_id: Uuid,
    story_id: Uuid,
) -> anyhow::Result<Option<Vec<Link>>> {
    if !owns_story(pool, user_id, story_id).await? {
        return Ok(None);
    }
    let rows: Vec<Link> = sqlx::query_as::<_, Link>(
        r#"
        SELECT prompt_id, story_id, notes, created_at
        FROM prompt_story_links
        WHERE story_id = $1
        ORDER BY created_at DESC
        "#,
    )
    .bind(story_id)
    .fetch_all(pool)
    .await
    .context("list links for story failed")?;
    Ok(Some(rows))
}

/// List *all* of a user's links in one query (newest link first).
///
/// For surfaces that show the whole prompt↔story graph at once (the web
/// `/browse` page), rather than one anchor's neighbours via
/// [`list_stories_for_prompt`] / [`list_prompts_for_story`]. Filtering by the
/// prompt's owner is sufficient: a link can only exist when the caller owns
/// *both* endpoints (enforced in [`link`]), so every row reached through the
/// user's prompts is fully theirs. The caller joins these pairs back to the
/// entity text it already has, so no entity columns are returned here.
pub async fn list_links(pool: &PgPool, user_id: Uuid) -> anyhow::Result<Vec<Link>> {
    sqlx::query_as::<_, Link>(
        r#"
        SELECT l.prompt_id, l.story_id, l.notes, l.created_at
        FROM prompt_story_links l
        JOIN prompts p ON p.id = l.prompt_id
        WHERE p.user_id = $1
        ORDER BY l.created_at DESC
        "#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await
    .context("list links failed")
}

async fn owns_prompt(pool: &PgPool, user_id: Uuid, id: Uuid) -> anyhow::Result<bool> {
    let exists: Option<i32> =
        sqlx::query_scalar("SELECT 1 FROM prompts WHERE id = $1 AND user_id = $2")
            .bind(id)
            .bind(user_id)
            .fetch_optional(pool)
            .await
            .context("ownership check (prompt) failed")?;
    Ok(exists.is_some())
}

async fn owns_story(pool: &PgPool, user_id: Uuid, id: Uuid) -> anyhow::Result<bool> {
    let exists: Option<i32> =
        sqlx::query_scalar("SELECT 1 FROM stories WHERE id = $1 AND user_id = $2")
            .bind(id)
            .bind(user_id)
            .fetch_optional(pool)
            .await
            .context("ownership check (story) failed")?;
    Ok(exists.is_some())
}
