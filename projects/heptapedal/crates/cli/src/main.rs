//! Heptapedal CLI.
//!
//! Subcommands intentionally mirror the future MCP tools so behaviour verified
//! here transfers directly to the agent surface. `--json` on the read paths
//! (`get`, `list`, `links`, `search`) emits the exact envelope the MCP tools
//! will return.
//!
//! Layout: [`cli`] holds the clap definitions, [`commands`] the dispatch and
//! handlers, and [`output`] the human-readable rendering. `main` just wires up
//! the pool / embedder / user and hands off to [`commands::run`].

mod cli;
mod commands;
mod output;

use anyhow::Context;
use clap::Parser;
use uuid::Uuid;

use cli::Cli;
use hepta_core::{
    db,
    embedder::{ModelConfig, TeiEmbedder},
};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    let pool = db::connect().await?;
    let embedder_url =
        std::env::var("HEPTA_EMBEDDER_URL").unwrap_or_else(|_| "http://localhost:8080".to_string());
    let embedder = TeiEmbedder::new(embedder_url, ModelConfig::multilingual_e5_small());
    let user_id = current_user_id()?;

    commands::run(cli.cmd, &pool, &embedder, user_id).await
}

fn current_user_id() -> anyhow::Result<Uuid> {
    let s = std::env::var("HEPTA_USER_ID")
        .context("HEPTA_USER_ID not set — pick a UUID and add it to .envrc")?;
    Uuid::parse_str(&s).context("HEPTA_USER_ID is not a valid UUID")
}
