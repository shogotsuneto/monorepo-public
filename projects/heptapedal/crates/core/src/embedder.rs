//! Embedding backends.
//!
//! The [`Embedder`] trait abstracts over different embedding providers so
//! that swapping the dev-time TEI container for a managed API (OpenAI,
//! Voyage, etc.) or for in-process inference later does not require
//! touching call sites.

use anyhow::Context;
use serde::Serialize;

/// Generic embedding backend.
///
/// Both `embed_documents` and `embed_query` exist because the `e5` family
/// (and several others) expect different prompt prefixes for the two roles
/// to maximize retrieval quality. Implementations whose underlying model
/// is symmetric may treat them identically.
pub trait Embedder {
    /// Model identifier as registered in the `embedding_models` table.
    /// Must match exactly so the DB row, the partial HNSW index predicate,
    /// and the embeddings written by this backend all agree.
    fn model_id(&self) -> &str;

    /// Output vector dimension. Determines which `qa_embeddings_<N>` table
    /// this backend writes to.
    fn dimensions(&self) -> usize;

    /// Embed a batch of "documents" — texts to be stored and later retrieved.
    fn embed_documents(
        &self,
        inputs: &[&str],
    ) -> impl Future<Output = anyhow::Result<Vec<Vec<f32>>>> + Send;

    /// Embed a single "query" — a text used to retrieve documents.
    fn embed_query(&self, input: &str) -> impl Future<Output = anyhow::Result<Vec<f32>>> + Send;
}

/// Per-model wire-format knowledge: how to identify a model in the rest
/// of the system, plus what it expects in front of an input.
///
/// Decoupled from the transport ([`TeiEmbedder`]) so that switching
/// between models served by the same TEI container — or by any future
/// `Embedder` backend that ends up sharing this config shape — is a
/// matter of swapping a value, not re-implementing the backend.
///
/// When wiring a new model, add a sibling factory function alongside
/// [`ModelConfig::multilingual_e5_small`] and reference it from the
/// caller (see `crates/cli/src/main.rs`).
#[derive(Debug, Clone)]
pub struct ModelConfig {
    /// Model identifier. **Must match `embedding_models.name` in the
    /// schema** so the registry row, the partial HNSW index predicate,
    /// and the rows produced by this backend all agree.
    pub model_id: String,
    /// Output vector dimension — determines which `qa_embeddings_<N>`
    /// table this backend writes to.
    pub dimensions: usize,
    /// Prepended verbatim to every document text before embedding when
    /// `Some`. `None` for symmetric models that take raw text on both
    /// sides (e.g. BGE-M3, OpenAI embeddings).
    pub document_prefix: Option<String>,
    /// Prepended verbatim to every query text before embedding when
    /// `Some`. See `document_prefix` for the `None` case.
    pub query_prefix: Option<String>,
}

impl ModelConfig {
    /// `intfloat/multilingual-e5-small` — 384 dim, configured for
    /// **symmetric** use: both stored content and incoming search
    /// queries are embedded with the `"query: "` prefix.
    ///
    /// ## Why symmetric, not e5's standard `"passage: "` / `"query: "`?
    ///
    /// Heptapedal's primary embedding-driven tasks are similarity / paraphrase
    /// retrieval flavored, not classical open-domain Q&A retrieval:
    ///
    /// - "Have I already written about this story?" — compares an
    ///   incoming description against stored *answers* (the user's own
    ///   long-form content), which are themselves passage-like.
    /// - "Find prepared answers to questions like this one." — compares
    ///   an incoming question against stored *questions*, which are
    ///   themselves query-like.
    /// - Future cross-target dedup, clustering of prepared answers,
    ///   "find entries similar to this entry."
    ///
    /// All of these operate on stored↔stored or near-symmetric pairs.
    /// e5's asymmetric `"passage: "` / `"query: "` pairing was trained
    /// to compress passages toward *queryable aspects only* (entities,
    /// topics, key phrases) at the expense of overall semantic content
    /// — useful for short-query → long-passage open QA retrieval,
    /// suboptimal for "are these two pieces of text about the same
    /// thing?". The e5 model card explicitly recommends `"query: "` on
    /// both sides for non-retrieval tasks ([model card], "tasks other
    /// than retrieval").
    ///
    /// [model card]: https://huggingface.co/intfloat/multilingual-e5-small
    ///
    /// ## Trade-off
    ///
    /// This setting is *off-distribution* from e5's training (the model
    /// never saw two `"query: "` texts matched against each other), so
    /// classical IR benchmarks would be lower than with the asymmetric
    /// pairing. The bet: the symmetric semantic-similarity behaviour
    /// Heptapedal actually needs is better served by symmetry than by e5's
    /// queryability-biased asymmetry, even off-distribution. If Heptapedal
    /// ever needs strong classical retrieval, the right move is to
    /// switch to a model designed for both modes (BGE-M3 is the obvious
    /// candidate) via a new sibling factory here — not to flip this
    /// prefix back.
    ///
    /// ## Implications for tool descriptions
    ///
    /// When writing the eventual MCP tool descriptions for `search_qa`
    /// and friends, frame them as **similarity / paraphrase search**,
    /// not as "open-domain Q&A retrieval." That framing matches what
    /// the embedding space actually represents under this config.
    ///
    /// ## Wiring
    ///
    /// `model_id` matches the seeded `embedding_models` row and the
    /// docker-compose `embeddings` service's `--model-id`. Add a
    /// sibling factory function alongside this one when wiring a new
    /// model.
    pub fn multilingual_e5_small() -> Self {
        Self {
            model_id: "intfloat/multilingual-e5-small".into(),
            dimensions: 384,
            // Symmetric configuration — see the doc comment above for
            // the reasoning. Both prefixes are intentionally the same.
            document_prefix: Some("query: ".into()),
            query_prefix: Some("query: ".into()),
        }
    }
}

/// HuggingFace TEI backend.
///
/// Talks to a TEI HTTP server (see `docker-compose.yaml`). All model-
/// specific concerns (model id, vector dimension, input prefixes) live
/// in [`ModelConfig`] and are supplied at construction time — this
/// struct itself is just the HTTP transport.
pub struct TeiEmbedder {
    client: reqwest::Client,
    base_url: String,
    config: ModelConfig,
}

impl TeiEmbedder {
    pub fn new(base_url: impl Into<String>, config: ModelConfig) -> Self {
        Self {
            client: reqwest::Client::new(),
            base_url: base_url.into(),
            config,
        }
    }

    async fn embed_raw(&self, inputs: Vec<String>) -> anyhow::Result<Vec<Vec<f32>>> {
        #[derive(Serialize)]
        struct Req {
            inputs: Vec<String>,
        }

        let url = format!("{}/embed", self.base_url);
        let resp = self
            .client
            .post(&url)
            .json(&Req { inputs })
            .send()
            .await
            .with_context(|| format!("POST {url} failed"))?
            .error_for_status()
            .context("embedding server returned error status")?;
        let vectors: Vec<Vec<f32>> = resp
            .json()
            .await
            .context("failed to parse embedding response as Vec<Vec<f32>>")?;
        Ok(vectors)
    }
}

impl Embedder for TeiEmbedder {
    fn model_id(&self) -> &str {
        &self.config.model_id
    }

    fn dimensions(&self) -> usize {
        self.config.dimensions
    }

    async fn embed_documents(&self, inputs: &[&str]) -> anyhow::Result<Vec<Vec<f32>>> {
        let prepared: Vec<String> = match &self.config.document_prefix {
            Some(p) => inputs.iter().map(|s| format!("{p}{s}")).collect(),
            None => inputs.iter().map(|s| (*s).to_string()).collect(),
        };
        self.embed_raw(prepared).await
    }

    async fn embed_query(&self, input: &str) -> anyhow::Result<Vec<f32>> {
        let prepared = match &self.config.query_prefix {
            Some(p) => vec![format!("{p}{input}")],
            None => vec![input.to_string()],
        };
        let mut vectors = self.embed_raw(prepared).await?;
        vectors
            .pop()
            .context("embedding server returned no vector for query")
    }
}
