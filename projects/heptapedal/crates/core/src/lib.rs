//! Heptapedal core library.
//!
//! Thin façade over Postgres + an embedding backend. The same functions
//! are intended to back three surfaces — the CLI today, the HTTP API
//! tomorrow, and the MCP tool surface after that — so the user-visible
//! shapes ([`prompt::Prompt`], [`story::Story`], [`search::SearchHit`])
//! stay consistent across all of them.
//!
//! ## Layout
//!
//! - [`db`] — connection helper.
//! - [`embedder`] — `Embedder` trait + `TeiEmbedder` impl, `ModelConfig`.
//! - [`prompt`] — `Prompt` entity (questions / speaking-test instructions).
//! - [`story`] — `Story` entity (a single telling of a prepared answer).
//! - [`auth`] — shared `AuthUser` identity type (+ the raw `SessionToken`).
//! - [`agent_auth`] — client for the agent authorization server's consent API.
//! - [`limits`] — size limits on stored text, tags, notes and queries.
//! - [`link`] — many-to-many between prompts and stories.
//! - [`pat`] — user-issued personal access tokens (generate / store / resolve).
//! - [`search`] — similarity search across both entity kinds.
//! - [`tag`] — the user's tag vocabulary (distinct tags + usage counts).
//! - [`user`] — dev-time user provisioning (Supabase-driven in production).

pub mod agent_auth;
pub mod auth;
pub mod db;
pub mod embedder;
pub mod limits;
pub mod link;
pub mod pat;
pub mod prompt;
pub mod search;
pub mod story;
pub mod tag;
pub mod user;

/// Re-exported so downstream crates (e.g. the web `#[server]` functions) can
/// name the pool type they receive from context without depending on `sqlx`
/// directly.
pub use sqlx::PgPool;
