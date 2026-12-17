//! Command-line interface definitions (clap). The verbs intentionally mirror
//! the future MCP tools so behaviour verified here transfers to the agent
//! surface.

use clap::{Parser, Subcommand};
use hepta_core::search::EntryKind;
use uuid::Uuid;

/// CLI-only mirror of [`EntryKind`] carrying the `clap::ValueEnum` derive, so
/// the core type stays free of CLI dependencies. The variants and their value
/// names match `EntryKind`'s lowercase serialization (`prompt` / `story`).
#[derive(Clone, Copy, Debug, clap::ValueEnum)]
pub enum KindArg {
    Prompt,
    Story,
}

impl From<KindArg> for EntryKind {
    fn from(k: KindArg) -> Self {
        match k {
            KindArg::Prompt => EntryKind::Prompt,
            KindArg::Story => EntryKind::Story,
        }
    }
}

#[derive(Parser)]
#[command(
    version,
    about = "Heptapedal — personal Q&A store for interview & language test prep"
)]
pub struct Cli {
    #[command(subcommand)]
    pub cmd: Cmd,
}

#[derive(Subcommand)]
pub enum Cmd {
    /// Create the dev user row in the `users` table (idempotent).
    ///
    /// Required once before any prompt / story `add`. In production
    /// this is replaced by user provisioning driven by Supabase
    /// signup.
    Init {
        #[arg(long, default_value = "dev@local")]
        email: String,
    },
    /// Prompt operations.
    Prompt {
        #[command(subcommand)]
        action: PromptCmd,
    },
    /// Story operations.
    Story {
        #[command(subcommand)]
        action: StoryCmd,
    },
    /// Create (or update notes on) a link between a prompt and a story.
    Link {
        prompt_id: Uuid,
        story_id: Uuid,
        /// Optional per-link delivery hint ("open with the punchline").
        #[arg(long)]
        notes: Option<String>,
    },
    /// Remove a link between a prompt and a story.
    Unlink { prompt_id: Uuid, story_id: Uuid },
    /// Search prompts and/or stories by semantic similarity to QUERY.
    Search {
        query: String,
        #[arg(long, default_value_t = 5)]
        limit: i64,
        #[arg(long = "tag", value_name = "TAG")]
        tags: Vec<String>,
        #[arg(long)]
        language: Option<String>,
        /// Drop results with cosine similarity below this threshold (0.0–1.0).
        #[arg(long)]
        min_score: Option<f32>,
        /// Restrict matching to a specific entry kind. Repeatable.
        /// Defaults to both `prompt` and `story` when omitted.
        #[arg(long = "kind", value_enum, value_name = "KIND")]
        kinds: Vec<KindArg>,
        /// Emit JSON. The shape matches the planned MCP `search` response.
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
pub enum PromptCmd {
    /// Add a new prompt and embed its text.
    Add {
        text: String,
        #[arg(long, default_value = "en")]
        language: String,
        /// Repeatable: `--tag interview --tag behavioral`.
        #[arg(long = "tag", value_name = "TAG")]
        tags: Vec<String>,
    },
    /// Fetch a single prompt by id.
    Get {
        id: Uuid,
        #[arg(long)]
        json: bool,
    },
    /// Update fields of an existing prompt. Pass only what to change.
    Update {
        id: Uuid,
        #[arg(long)]
        text: Option<String>,
        #[arg(long)]
        language: Option<String>,
        /// Replace tags with the provided list (repeatable).
        #[arg(long = "tag", value_name = "TAG")]
        tag: Vec<String>,
        /// Clear all tags. Mutually exclusive with `--tag`.
        #[arg(long, conflicts_with = "tag")]
        clear_tags: bool,
        #[arg(long)]
        json: bool,
    },
    /// Delete a prompt. Cascades to its embedding row and any links.
    Delete { id: Uuid },
    /// List recent prompts (newest first).
    List {
        #[arg(long, default_value_t = 20)]
        limit: i64,
        #[arg(long)]
        json: bool,
    },
    /// Show the stories linked to a prompt.
    Links {
        id: Uuid,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
pub enum StoryCmd {
    /// Add a new story and embed its text.
    Add {
        text: String,
        #[arg(long, default_value = "en")]
        language: String,
        #[arg(long = "tag", value_name = "TAG")]
        tags: Vec<String>,
    },
    /// Fetch a single story by id.
    Get {
        id: Uuid,
        #[arg(long)]
        json: bool,
    },
    /// Update fields of an existing story. Pass only what to change.
    Update {
        id: Uuid,
        #[arg(long)]
        text: Option<String>,
        #[arg(long)]
        language: Option<String>,
        #[arg(long = "tag", value_name = "TAG")]
        tag: Vec<String>,
        #[arg(long, conflicts_with = "tag")]
        clear_tags: bool,
        #[arg(long)]
        json: bool,
    },
    /// Delete a story. Cascades to its embedding row and any links.
    Delete { id: Uuid },
    /// List recent stories (newest first).
    List {
        #[arg(long, default_value_t = 20)]
        limit: i64,
        #[arg(long)]
        json: bool,
    },
    /// Show the prompts a story is linked to.
    Links {
        id: Uuid,
        #[arg(long)]
        json: bool,
    },
}
