//! Similarity search across prompts and stories.
//!
//! Both entities live in their own embedding tables
//! (`prompt_embeddings_<N>` and `story_embeddings_<N>`) and are
//! semantically comparable under Heptapedal's symmetric embedding setup (see
//! `ModelConfig::multilingual_e5_small` doc). A single `search`
//! function runs the per-kind similarity queries and returns a merged,
//! sorted hit list with `matched_on` recording which kind produced each
//! row.

use anyhow::Context;
use pgvector::Vector;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::embedder::Embedder;

/// Which kind of entry an embedding row was produced from.
///
/// Replaces the previous schema's `target` text column. Closing this
/// to an enum at the API layer keeps callers from constructing
/// arbitrary strings and gives `matched_on` on [`SearchHit`] a typed
/// surface.
///
/// Serialization is lowercase (`"prompt"` / `"story"`) so the wire
/// format matches the CLI `--kind` flag and the eventual MCP tool
/// parameter. The CLI's `clap::ValueEnum` lives on a thin newtype in the
/// cli crate, keeping this core type free of CLI dependencies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EntryKind {
    Prompt,
    Story,
}

impl EntryKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Prompt => "prompt",
            Self::Story => "story",
        }
    }

    /// Embeddings table name for this kind at the given vector
    /// dimension. Centralizes the `{prompt|story}_embeddings_<N>`
    /// naming convention (see `CLAUDE.md`) so callers don't have to
    /// know it.
    ///
    /// The returned name is interpolated into SQL as an identifier, not
    /// bound as a parameter (sqlx, like every other Postgres driver,
    /// only binds *values*). Safety is preserved because both inputs
    /// come from our own code path — `EntryKind` is a closed enum and
    /// `dimensions` is a `usize` from `Embedder::dimensions()`.
    pub fn embeddings_table(self, dimensions: usize) -> String {
        match self {
            Self::Prompt => format!("prompt_embeddings_{dimensions}"),
            Self::Story => format!("story_embeddings_{dimensions}"),
        }
    }

    /// FK column name on this kind's embedding row (e.g.
    /// `prompt_embeddings_384.prompt_id`).
    pub fn fk_column(self) -> &'static str {
        match self {
            Self::Prompt => "prompt_id",
            Self::Story => "story_id",
        }
    }

    /// Source entity table name (`prompts` or `stories`).
    pub fn entity_table(self) -> &'static str {
        match self {
            Self::Prompt => "prompts",
            Self::Story => "stories",
        }
    }
}

impl std::fmt::Display for EntryKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for EntryKind {
    type Err = anyhow::Error;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "prompt" => Ok(Self::Prompt),
            "story" => Ok(Self::Story),
            other => anyhow::bail!("unknown entry kind {other:?}"),
        }
    }
}

/// One hit from a similarity search.
///
/// This shape is **the canonical search-result envelope** for both the
/// CLI's `--json` output and the planned MCP `search` tool response.
/// It is tuned for consumption by an LLM agent reading tool output.
///
/// ## Fields and why each is here
///
/// - **`id`** — opaque UUID. Lets the agent issue follow-up calls like
///   `get_prompt(id)` / `get_story(id)`, or tell the user "edit entry
///   `<id>`". Not human-memorable on purpose.
/// - **`kind`** — `prompt` or `story`. The agent needs this to know
///   which follow-up tool to call and how to present the hit.
/// - **`score`** — cosine similarity normalized to `[0.0, 1.0]` via
///   `1 - distance`. Higher is more similar. We expose a single,
///   intuitive scalar instead of pgvector's raw `<=>` distance.
/// - **`text`** — the entry's text in full (not a snippet). The agent
///   typically uses the text directly — to drill, paraphrase, compare
///   against the user's spoken response. Returning a snippet would
///   force a second `get_*` round-trip and hurt latency.
/// - **`tags`** — surfaced as names, not internal IDs. Lets the agent
///   cross-validate ("user asked about IELTS, this is tagged
///   `job-interview` — possibly off-topic").
/// - **`language`** — meaningful when entries span multiple languages.
///   Lets the agent match its response language to the conversation.
/// - **`updated_at`** — ISO 8601 timestamp. Small cost, supports
///   recency-aware framing ("your most recent prepared answer on X
///   is…").
///
/// ## Fields deliberately omitted
///
/// - **The embedding vector itself** — would waste hundreds of tokens
///   per hit; the agent never needs the raw numbers.
/// - **Raw pgvector distance** — superseded by the normalized `score`.
/// - **Linked counterparts** — fetched lazily by the agent via
///   `get_prompt(id)` / `get_story(id)` when needed. Inlining them
///   would balloon search responses.
/// - **`user_id`** — implicit in the authenticated request; echoing
///   it adds nothing and risks leaking identity into LLM context.
/// - **`created_at`** — `updated_at` is the recency signal that
///   matters for this use case; carrying both is noise.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchHit {
    pub id: Uuid,
    pub kind: EntryKind,
    pub score: f32,
    pub text: String,
    pub tags: Vec<String>,
    pub language: String,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

/// Envelope returned by [`search`].
///
/// Echoes back the original `query` and the `model` that produced the
/// embeddings so the agent (and any log reader) can reason about *why*
/// this set was returned, and so captured payloads are self-describing
/// as fixtures.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub query: String,
    pub model: String,
    pub results: Vec<SearchHit>,
}

/// Run a similarity search across one or more entry kinds.
///
/// Empty `kinds` is shorthand for "both kinds" — the typical
/// "find anything similar I've written / prepared" flow. When restricted
/// to a single kind, the result is the top hits from that kind only.
///
/// One SQL query per kind, ordering by cosine distance. There is no
/// ANN index today (see `migrations/20260508034014_create_indexes.sql`
/// for the reasoning); at Heptapedal's scale Postgres picks the per-user
/// btree on the entity table, joins to the embedding rows, and sorts
/// — well under a millisecond for a typical user's data. Results are
/// merged across kinds, `min_score`-filtered, sorted by score desc,
/// and capped at `limit`.
///
/// **Duplicates are not suppressed.** Today the merge is duplicate-
/// free by construction (each per-kind query produces each `id` at
/// most once, and prompts and stories have disjoint id spaces), so
/// in practice nothing collapses anyway. If a future code path ever
/// does produce duplicates — chunk-level rows from #9, a second
/// concurrently-active embedding model, etc. — they should *surface*
/// in the output as a deliberate signal that something has changed,
/// not be silently collapsed by a defensive `HashSet` that hides the
/// shift from the caller.
///
/// See [`SearchHit`] for the rationale behind the returned shape.
// The parameters are distinct, orthogonal search facets (query + five
// independent filters + the kind selector); folding them into a params struct
// would add ceremony without clarifying the call sites. Deliberately over the
// default arg-count lint.
#[allow(clippy::too_many_arguments)]
pub async fn search<E: Embedder>(
    pool: &PgPool,
    embedder: &E,
    user_id: Uuid,
    query: &str,
    limit: i64,
    tags: &[String],
    language: Option<&str>,
    min_score: Option<f32>,
    kinds: &[EntryKind],
) -> anyhow::Result<SearchResult> {
    const DEFAULT_KINDS: &[EntryKind] = &[EntryKind::Prompt, EntryKind::Story];
    let effective_kinds: &[EntryKind] = if kinds.is_empty() {
        DEFAULT_KINDS
    } else {
        kinds
    };

    crate::limits::check_query(query)?;
    let qv = embedder.embed_query(query).await?;
    let qvec = Vector::from(qv);
    let model = embedder.model_id().to_string();
    let dim = embedder.dimensions();

    let mut all_hits: Vec<HitRow> = Vec::new();
    for &kind in effective_kinds {
        let table = kind.embeddings_table(dim);
        let fk = kind.fk_column();
        let entity_table = kind.entity_table();
        let kind_lit = kind.as_str();

        // `kind` is inlined as a SQL literal (it never comes from user
        // input — `EntryKind` is a closed enum); when a partial HNSW is
        // reintroduced per `(entity, model)`, this literal lets the
        // planner match the index without depending on generic-vs-
        // custom plan choice. Model is bound because it varies less
        // per call.
        let sql = format!(
            r#"
            SELECT
                ent.id, ent.text, ent.tags, ent.language, ent.updated_at,
                (1.0 - (e.embedding <=> $1))::real AS score,
                '{kind_lit}' AS kind
            FROM {table} e
            JOIN {entity_table} ent ON ent.id = e.{fk}
            WHERE e.model = $2
              AND ent.user_id = $3
              AND (cardinality($4::text[]) = 0 OR ent.tags @> $4::text[])
              AND ($5::text IS NULL OR ent.language = $5::text)
            ORDER BY e.embedding <=> $1
            LIMIT $6
            "#,
        );

        let hits: Vec<HitRow> = sqlx::query_as::<_, HitRow>(&sql)
            .bind(qvec.clone())
            .bind(&model)
            .bind(user_id)
            .bind(tags)
            .bind(language)
            .bind(limit)
            .fetch_all(pool)
            .await
            .with_context(|| format!("similarity search for kind={kind} failed"))?;
        all_hits.extend(hits);
    }

    if let Some(min) = min_score {
        all_hits.retain(|h| h.score >= min);
    }

    // partial_cmp can't fail for finite f32s produced by 1.0 - distance,
    // but a defensive fallback keeps us panic-free if a NaN slips in.
    all_hits.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let limit_usize = limit.max(0) as usize;
    let mut results: Vec<SearchHit> = Vec::with_capacity(limit_usize.min(all_hits.len()));
    for hit in all_hits.into_iter().take(limit_usize) {
        let kind: EntryKind = hit
            .kind
            .parse()
            .with_context(|| format!("unexpected kind {:?} from DB", hit.kind))?;
        results.push(SearchHit {
            id: hit.id,
            kind,
            score: hit.score,
            text: hit.text,
            tags: hit.tags,
            language: hit.language,
            updated_at: hit.updated_at,
        });
    }

    Ok(SearchResult {
        query: query.to_string(),
        model,
        results,
    })
}

#[derive(sqlx::FromRow)]
struct HitRow {
    id: Uuid,
    text: String,
    tags: Vec<String>,
    language: String,
    updated_at: OffsetDateTime,
    score: f32,
    /// Stored as raw text (`"prompt"` / `"story"`) and parsed into
    /// [`EntryKind`] when constructing the public [`SearchHit`].
    kind: String,
}
