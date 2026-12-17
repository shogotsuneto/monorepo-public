//! Per-user tag vocabulary.
//!
//! Tags live as `TEXT[]` columns on `prompts` and `stories` (there is no
//! separate tags table — see the schema). This module derives a user's distinct
//! tag set, with usage counts, by unnesting and aggregating across both kinds.
//! That's cheap at Heptapedal's per-user scale — the same per-user-scan
//! reasoning the search path relies on (`migrations/…_create_indexes.sql`): a
//! few hundred-to-thousand rows scanned by the `user_id` btree, unnested, and
//! grouped.
//!
//! The point is to hand an agent (or the web UI) the user's *existing*
//! vocabulary so new entries are tagged consistently instead of inventing a
//! fresh variant each time — and, as a side benefit, the most-used tags read as
//! a hint about what the user uses the service for.

use anyhow::Context;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::search::EntryKind;

/// One tag and how many of the user's entries (prompts + stories combined)
/// carry it. Surfaced by name, not any internal id — see the
/// [`search::SearchHit`](crate::search::SearchHit) rationale for the
/// agent-facing shape conventions.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct TagCount {
    pub tag: String,
    /// Number of the user's entries (across both kinds) tagged with `tag`.
    pub count: i64,
}

/// List the user's tag vocabulary: every distinct tag across their prompts and
/// stories, with usage counts, most-used first (ties broken alphabetically).
/// Empty when the user has tagged nothing.
pub async fn list_tags(pool: &PgPool, user_id: Uuid) -> anyhow::Result<Vec<TagCount>> {
    sqlx::query_as::<_, TagCount>(
        r#"
        SELECT tag, count(*) AS count
        FROM (
            SELECT unnest(tags) AS tag FROM prompts WHERE user_id = $1
            UNION ALL
            SELECT unnest(tags) AS tag FROM stories WHERE user_id = $1
        ) t
        GROUP BY tag
        ORDER BY count(*) DESC, tag ASC
        "#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await
    .context("listing tags failed")
}

/// One entry (a prompt or story) in a tag listing. The same agent-facing shape
/// as [`search::SearchHit`](crate::search::SearchHit) **minus `score`** — there's
/// no ranking here, the match is exact tag containment — so the choice of fields
/// (and the reasoning for each) is identical to that type's.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaggedEntry {
    pub id: Uuid,
    pub kind: EntryKind,
    pub text: String,
    pub tags: Vec<String>,
    pub language: String,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

/// List the user's entries (prompts and/or stories) carrying **all** of `tags`,
/// newest-edited first. This is an **exact tag match, not similarity**, so no
/// embedding is involved — a pure DB read backed by the GIN index on `tags`
/// (unlike [`search`](crate::search::search), which embeds the query and needs
/// the embedder up). Multiple tags narrow by containment (`tags @> $2`, AND), the
/// same semantics as `search`'s tag filter; an empty `tags` matches every entry
/// (an empty array is contained by all). Empty `kinds` means both kinds.
///
/// `offset` / `limit` are a **client-side pagination convenience**: a window
/// over the merged newest-first list, the same semantics whether or not the DB
/// fetch is bounded. We *do* bound each kind's fetch to its newest `offset+limit`
/// rows, which is a correct optimization that can't change the page — the global
/// newest `offset+limit` entries can only come from each kind's own newest
/// `offset+limit` — so the per-kind `LIMIT` and the merged slice agree by
/// construction. (If aggregate needs ever outgrow this, the answer is a rollup
/// like a materialized view, not a semantics change here.)
pub async fn list_entries_by_tags(
    pool: &PgPool,
    user_id: Uuid,
    tags: &[String],
    kinds: &[EntryKind],
    limit: i64,
    offset: i64,
) -> anyhow::Result<Vec<TaggedEntry>> {
    const DEFAULT_KINDS: &[EntryKind] = &[EntryKind::Prompt, EntryKind::Story];
    let effective_kinds = if kinds.is_empty() {
        DEFAULT_KINDS
    } else {
        kinds
    };

    let limit = limit.max(0);
    let offset = offset.max(0);
    // The global page [offset, offset+limit) can only draw from each kind's own
    // newest `offset+limit` rows, so bounding the per-kind fetch to that many is
    // a free scan bound that leaves the merged page identical to a full fetch.
    let per_kind_limit = offset.saturating_add(limit);

    let mut rows: Vec<EntryRow> = Vec::new();
    for &kind in effective_kinds {
        let entity_table = kind.entity_table();
        let kind_lit = kind.as_str();
        // `kind` / table come from the closed `EntryKind` enum (never user
        // input), so interpolating them as a SQL literal / identifier is safe;
        // the tag is bound. `tags @> $2` uses the GIN index on `tags`.
        let sql = format!(
            r#"
            SELECT id, text, tags, language, updated_at, '{kind_lit}' AS kind
            FROM {entity_table}
            WHERE user_id = $1 AND tags @> $2::text[]
            ORDER BY updated_at DESC
            LIMIT $3
            "#,
        );
        let kind_rows: Vec<EntryRow> = sqlx::query_as::<_, EntryRow>(&sql)
            .bind(user_id)
            .bind(tags)
            .bind(per_kind_limit)
            .fetch_all(pool)
            .await
            .with_context(|| format!("listing {entity_table} by tags {tags:?} failed"))?;
        rows.extend(kind_rows);
    }

    // Merge both kinds, then slice the requested page out of the newest-first list.
    rows.sort_by_key(|r| std::cmp::Reverse(r.updated_at));
    rows.into_iter()
        .skip(offset as usize)
        .take(limit as usize)
        .map(|r| {
            let kind: EntryKind = r
                .kind
                .parse()
                .with_context(|| format!("unexpected kind {:?} from DB", r.kind))?;
            Ok(TaggedEntry {
                id: r.id,
                kind,
                text: r.text,
                tags: r.tags,
                language: r.language,
                updated_at: r.updated_at,
            })
        })
        .collect()
}

#[derive(sqlx::FromRow)]
struct EntryRow {
    id: Uuid,
    text: String,
    tags: Vec<String>,
    language: String,
    updated_at: OffsetDateTime,
    /// Raw `"prompt"` / `"story"` literal, parsed into [`EntryKind`] for
    /// [`TaggedEntry`] (mirrors `search`'s `HitRow`).
    kind: String,
}
