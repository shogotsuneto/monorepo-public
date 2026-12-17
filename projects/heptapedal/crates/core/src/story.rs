//! Story entity: a single *telling* of a prepared answer / anecdote.
//!
//! The same underlying experience told two ways (1-min vs 2-min,
//! reflective vs action-oriented) is two `Story` rows — the schema
//! imposes no canonical "anecdote" identity, leaving variants to live
//! as their own rows that can both link to the same prompts.
//!
//! Stand-alone — a `Story` can exist with zero linked prompts (a
//! story bank entry the user hasn't yet mapped to questions). See
//! [`crate::link`] for the many-to-many to `Prompt`.

use anyhow::Context;
use pgvector::Vector;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::embedder::Embedder;
use crate::search::EntryKind;

const KIND: EntryKind = EntryKind::Story;

/// A story row, with timestamps included for caller-side display and
/// audit reasoning.
#[derive(Debug, Clone, sqlx::FromRow, Serialize, Deserialize)]
pub struct Story {
    pub id: Uuid,
    pub text: String,
    pub tags: Vec<String>,
    pub language: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

/// Partial-update payload for [`update_story`].
///
/// Semantics mirror [`crate::prompt::UpdateFields`].
#[derive(Debug, Clone, Default)]
pub struct UpdateFields {
    pub text: Option<String>,
    pub language: Option<String>,
    pub tags: Option<Vec<String>>,
}

impl UpdateFields {
    pub fn is_empty(&self) -> bool {
        self.text.is_none() && self.language.is_none() && self.tags.is_none()
    }
}

/// Insert a new story and write its embedding.
///
/// The embedder is invoked **before** the transaction so a slow or
/// failing TEI call doesn't hold a Postgres pool connection. Both
/// database writes (entity row + embedding row) still live in the
/// same transaction, so the story and its vector either both land or
/// neither does.
pub async fn add_story<E: Embedder>(
    pool: &PgPool,
    embedder: &E,
    user_id: Uuid,
    text: &str,
    language: &str,
    tags: &[String],
) -> anyhow::Result<Uuid> {
    crate::limits::check_entry(Some(text), Some(language), Some(tags))?;
    let vectors = embedder.embed_documents(&[text]).await?;
    let vec = vectors
        .into_iter()
        .next()
        .context("embedder returned no vector for story")?;
    let embedding = Vector::from(vec);

    let mut tx = pool.begin().await?;

    let id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO stories (user_id, text, language, tags)
        VALUES ($1, $2, $3, $4)
        RETURNING id
        "#,
    )
    .bind(user_id)
    .bind(text)
    .bind(language)
    .bind(tags)
    .fetch_one(&mut *tx)
    .await
    .context("insert stories failed")?;

    let table = KIND.embeddings_table(embedder.dimensions());
    let sql = format!(
        r#"
        INSERT INTO {table} (story_id, model, embedding)
        VALUES ($1, $2, $3)
        "#,
    );
    sqlx::query(&sql)
        .bind(id)
        .bind(embedder.model_id())
        .bind(embedding)
        .execute(&mut *tx)
        .await
        .with_context(|| format!("insert {table} failed"))?;

    tx.commit().await?;
    Ok(id)
}

/// Fetch a story by id, scoped to `user_id`. `None` collapses both
/// "no such row" and "row belongs to another user" so callers can't
/// probe existence of other users' rows by id.
pub async fn get_story(pool: &PgPool, user_id: Uuid, id: Uuid) -> anyhow::Result<Option<Story>> {
    sqlx::query_as::<_, Story>(
        r#"
        SELECT id, text, tags, language, created_at, updated_at
        FROM stories
        WHERE id = $1 AND user_id = $2
        "#,
    )
    .bind(id)
    .bind(user_id)
    .fetch_optional(pool)
    .await
    .context("fetch story failed")
}

/// Update a story's text fields in place. If `fields.text` is `Some`,
/// the embedding is refreshed; if only `language` / `tags` change, the
/// embedding is left alone.
///
/// The embedder is invoked **before** the transaction so a slow TEI
/// call doesn't hold a Postgres pool connection. Embedding
/// `fields.text` directly (rather than the post-UPDATE returned text)
/// is correct because the SQL `COALESCE($3::text, text)` writes exactly
/// the value in `fields.text` when it's `Some`. The price is one
/// wasted embedding when the story id doesn't belong to the caller —
/// assumed rare relative to the ongoing DB pool contention cost of
/// embedding inside the transaction.
///
/// The embedding write itself is still inside the same transaction as
/// the text update, so the row's text and its vector never drift apart.
///
/// **Single-model assumption**: each embedding refresh updates the row
/// keyed by `(story_id, model=<current embedder>)`. If a second
/// embedding model is ever active concurrently, rows for the *other*
/// model would silently keep their stale embedding — revisit (probably
/// by re-embedding every model present) when adding a second model.
pub async fn update_story<E: Embedder>(
    pool: &PgPool,
    embedder: &E,
    user_id: Uuid,
    id: Uuid,
    fields: UpdateFields,
) -> anyhow::Result<Option<Story>> {
    if fields.is_empty() {
        anyhow::bail!("no fields to update");
    }
    crate::limits::check_entry(
        fields.text.as_deref(),
        fields.language.as_deref(),
        fields.tags.as_deref(),
    )?;

    let new_embedding: Option<Vector> = if let Some(new_text) = fields.text.as_deref() {
        let vectors = embedder.embed_documents(&[new_text]).await?;
        let vec = vectors
            .into_iter()
            .next()
            .context("embedder returned no vector for story")?;
        Some(Vector::from(vec))
    } else {
        None
    };

    let mut tx = pool.begin().await?;

    let row: Option<Story> = sqlx::query_as::<_, Story>(
        r#"
        UPDATE stories SET
            text     = COALESCE($3::text,   text),
            language = COALESCE($4::text,   language),
            tags     = COALESCE($5::text[], tags)
        WHERE id = $1 AND user_id = $2
        RETURNING id, text, tags, language, created_at, updated_at
        "#,
    )
    .bind(id)
    .bind(user_id)
    .bind(fields.text.as_deref())
    .bind(fields.language.as_deref())
    .bind(fields.tags.clone())
    .fetch_optional(&mut *tx)
    .await
    .context("update stories failed")?;

    let Some(story) = row else {
        // No row matched — id doesn't exist or belongs to another
        // user. We may have paid for an embedding above; that's the
        // worst-case price for moving the embed out of the
        // transaction in the common case.
        return Ok(None);
    };

    if let Some(embedding) = new_embedding {
        let table = KIND.embeddings_table(embedder.dimensions());
        let sql = format!(
            r#"
            UPDATE {table}
            SET embedding = $1
            WHERE story_id = $2 AND model = $3
            "#,
        );
        sqlx::query(&sql)
            .bind(embedding)
            .bind(id)
            .bind(embedder.model_id())
            .execute(&mut *tx)
            .await
            .with_context(|| format!("update {table} failed"))?;
    }

    tx.commit().await?;
    Ok(Some(story))
}

/// Delete a story. Embeddings rows and link rows go with it via
/// `ON DELETE CASCADE` on the schema side.
pub async fn delete_story(pool: &PgPool, user_id: Uuid, id: Uuid) -> anyhow::Result<bool> {
    let result = sqlx::query("DELETE FROM stories WHERE id = $1 AND user_id = $2")
        .bind(id)
        .bind(user_id)
        .execute(pool)
        .await
        .context("delete stories failed")?;
    Ok(result.rows_affected() > 0)
}

/// List recent stories for a user, newest first.
pub async fn list_stories(pool: &PgPool, user_id: Uuid, limit: i64) -> anyhow::Result<Vec<Story>> {
    sqlx::query_as::<_, Story>(
        r#"
        SELECT id, text, tags, language, created_at, updated_at
        FROM stories
        WHERE user_id = $1
        ORDER BY updated_at DESC
        LIMIT $2
        "#,
    )
    .bind(user_id)
    .bind(limit)
    .fetch_all(pool)
    .await
    .context("list stories failed")
}
