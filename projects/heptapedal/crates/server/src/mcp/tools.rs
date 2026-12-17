//! MCP tools: the story / prompt write→read loop.
//!
//! Two resources — a `story` (a single *telling* of a prepared answer) and a
//! `prompt` (a question / speaking-test instruction) — joined many-to-many.
//! The tools cover each entity's full lifecycle plus the link between them, so
//! an agent can manage the whole graph end-to-end over MCP without the CLI:
//! write (`add_*` / `update_*` / `delete_*`, `link_prompt_story` /
//! `unlink_prompt_story`) and read (`search` / `get_*`, `list_stories_for_prompt`
//! / `list_prompts_for_story`, `list_tags`, `list_entries_by_tags`). `search`
//! spans both kinds (similarity, embeds the query); `list_tags` surfaces the
//! user's tag vocabulary and `list_entries_by_tags` enumerates entries under one
//! or more tags by exact match (pure SQL, no embedding). Each tool is a thin adapter over
//! [`hepta_core`] — no domain logic lives here.
//!
//! `search` is framed as **similarity / paraphrase** search, not Q&A retrieval,
//! matching Heptapedal's symmetric embedding setup (see
//! `ModelConfig::multilingual_e5_small`).
//!
//! The transport is the official Rust SDK ([`rmcp`]): each tool is a `#[tool]`
//! method on [`McpServer`], its input schema **derived from the argument struct**
//! (`schemars`) so the wire schema can't drift from the `serde` type it
//! deserializes into; field docs become the schema `description`s. The owning
//! `user_id` is resolved by the token middleware ([`super`]) and read back out
//! of the request extensions ([`user_id`]).
//!
//! Each tool is annotated `readOnlyHint` (MCP tool annotations), and that
//! annotation is also its scope: read-only tools need `read`, the rest
//! `write` ([`required_scope`]). A PAT carries both; an OAuth token only what
//! the user approved, and sees and can call only those tools.

use std::sync::Arc;

use rmcp::{
    ErrorData as McpError, RoleServer, ServerHandler,
    handler::server::{router::tool::ToolRouter, tool::ToolCallContext, wrapper::Parameters},
    model::{
        CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
        ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool,
    },
    schemars::JsonSchema,
    service::RequestContext,
    tool, tool_handler, tool_router,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgPool;
use tracing::Instrument;
use uuid::Uuid;

use hepta_core::{
    embedder::TeiEmbedder,
    limits::LimitError,
    link,
    prompt::{self, UpdateFields as PromptUpdateFields},
    search::{self, EntryKind},
    story::{self, UpdateFields as StoryUpdateFields},
    tag,
};

use super::{McpUser, Scopes};

/// Unwrap a `hepta_core` result, or return [`failed`]'s answer from the tool.
macro_rules! core_call {
    ($e:expr) => {
        match $e {
            Ok(v) => v,
            Err(e) => return failed(e),
        }
    };
}

/// The MCP tool server: the DB pool and the embedder, plus the rmcp tool
/// router. Writes embed on insert/update and `search` embeds the query, so the
/// surface needs a live embedder (the TEI server) just like the CLI does.
#[derive(Clone)]
pub struct McpServer {
    pool: PgPool,
    embedder: Arc<TeiEmbedder>,
    tool_router: ToolRouter<McpServer>,
}

#[tool_router]
impl McpServer {
    pub fn new(pool: PgPool, embedder: Arc<TeiEmbedder>) -> Self {
        Self {
            pool,
            embedder,
            tool_router: Self::tool_router(),
        }
    }

    #[tool(
        description = "Similarity / paraphrase search over your prepared stories (tellings of \
         an answer) and prompts (questions you might be asked). Returns the \
         entries most semantically similar to `query` — meaning-based, not \
         keyword match — so you can find what you've already prepared on a \
         topic. Each hit carries its `kind` (story or prompt) and an `id` for \
         follow-up with get_story / get_prompt.",
        annotations(read_only_hint = true)
    )]
    async fn search(
        &self,
        Parameters(a): Parameters<SearchArgs>,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let user_id = user_id(&ctx)?;
        let kinds = a
            .kinds
            .iter()
            .map(|k| k.parse::<EntryKind>())
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        let result = core_call!(
            search::search(
                &self.pool,
                &*self.embedder,
                user_id,
                &a.query,
                a.limit.unwrap_or(10),
                &a.tags,
                a.language.as_deref(),
                a.min_score,
                &kinds,
            )
            .await
        );
        ok_json(serde_json::to_value(result).map_err(internal)?)
    }

    #[tool(
        description = "List your existing tag vocabulary — every tag you've used across your \
         stories and prompts, with how many entries carry each, most-used first. \
         Call this before tagging new or edited entries (add_story / add_prompt / \
         update_*) so your tags stay consistent instead of spawning near-duplicate \
         variants; the top tags also hint at what you use Heptapedal for. Returns \
         an empty list if you haven't tagged anything yet.",
        annotations(read_only_hint = true)
    )]
    async fn list_tags(&self, ctx: RequestContext<RoleServer>) -> Result<CallToolResult, McpError> {
        let user_id = user_id(&ctx)?;
        let tags = tag::list_tags(&self.pool, user_id)
            .await
            .map_err(internal)?;
        ok_json(serde_json::to_value(tags).map_err(internal)?)
    }

    #[tool(
        description = "List your entries (stories and/or prompts) carrying all of the given \
         `tags`, newest-edited first. This is an exact tag match, not meaning-based, so it's \
         the way to enumerate everything under a tag — e.g. to review or clean one up \
         (pair it with list_tags). Pass one tag to list it, or several to narrow to entries \
         carrying every one of them. Use search instead when you want similar entries by \
         meaning. Omit `kinds` for both kinds.",
        annotations(read_only_hint = true)
    )]
    async fn list_entries_by_tags(
        &self,
        Parameters(a): Parameters<ListEntriesByTagsArgs>,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let user_id = user_id(&ctx)?;
        if a.tags.is_empty() {
            return Err(McpError::invalid_params(
                "provide at least one tag in `tags`".to_string(),
                None,
            ));
        }
        let kinds = a
            .kinds
            .iter()
            .map(|k| k.parse::<EntryKind>())
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        let entries = tag::list_entries_by_tags(
            &self.pool,
            user_id,
            &a.tags,
            &kinds,
            a.limit.unwrap_or(50),
            a.offset.unwrap_or(0),
        )
        .await
        .map_err(internal)?;
        ok_json(serde_json::to_value(entries).map_err(internal)?)
    }

    #[tool(
        description = "Save a new story — one telling of a prepared answer or anecdote. It is \
         embedded on save so it becomes findable via search. Returns the stored \
         record, including its `id`. Tip: call list_tags first and reuse existing \
         tags where they fit, so your vocabulary stays consistent.",
        annotations(read_only_hint = false, destructive_hint = false)
    )]
    async fn add_story(
        &self,
        Parameters(a): Parameters<AddStoryArgs>,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let user_id = user_id(&ctx)?;
        let id = core_call!(
            story::add_story(
                &self.pool,
                &*self.embedder,
                user_id,
                &a.text,
                &a.language,
                &a.tags,
            )
            .await
        );
        // Return the stored row so the agent gets the full record (incl. id +
        // timestamps) to follow up on.
        let created = story::get_story(&self.pool, user_id, id)
            .await
            .map_err(internal)?;
        ok_json(serde_json::to_value(created).map_err(internal)?)
    }

    #[tool(
        description = "Fetch one story by id (e.g. an id returned by search).",
        annotations(read_only_hint = true)
    )]
    async fn get_story(
        &self,
        Parameters(a): Parameters<IdArgs>,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let user_id = user_id(&ctx)?;
        match story::get_story(&self.pool, user_id, a.id)
            .await
            .map_err(internal)?
        {
            Some(s) => ok_json(serde_json::to_value(s).map_err(internal)?),
            None => ok_json(json!({ "found": false, "id": a.id })),
        }
    }

    #[tool(
        description = "Update a story's text, language, and/or tags. Changing the text \
         re-embeds it so search stays accurate. Returns the updated record.",
        annotations(read_only_hint = false)
    )]
    async fn update_story(
        &self,
        Parameters(a): Parameters<UpdateStoryArgs>,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let user_id = user_id(&ctx)?;
        let fields = StoryUpdateFields {
            text: a.text,
            language: a.language,
            tags: a.tags,
        };
        if fields.is_empty() {
            return Err(McpError::invalid_params(
                "provide at least one of text / language / tags to update",
                None,
            ));
        }
        match core_call!(
            story::update_story(&self.pool, &*self.embedder, user_id, a.id, fields).await
        ) {
            Some(s) => ok_json(serde_json::to_value(s).map_err(internal)?),
            None => ok_json(json!({ "found": false, "id": a.id })),
        }
    }

    #[tool(
        description = "Delete a story by id. Its embedding goes with it.",
        annotations(read_only_hint = false)
    )]
    async fn delete_story(
        &self,
        Parameters(a): Parameters<IdArgs>,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let user_id = user_id(&ctx)?;
        let deleted = story::delete_story(&self.pool, user_id, a.id)
            .await
            .map_err(internal)?;
        ok_json(json!({ "deleted": deleted, "id": a.id }))
    }

    #[tool(
        description = "Save a new prompt — a question or speaking-test instruction you might \
         be asked to respond to. It is embedded on save so it becomes findable \
         via search. Returns the stored record, including its `id`. Tip: call \
         list_tags first and reuse existing tags where they fit, so your \
         vocabulary stays consistent.",
        annotations(read_only_hint = false, destructive_hint = false)
    )]
    async fn add_prompt(
        &self,
        Parameters(a): Parameters<AddPromptArgs>,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let user_id = user_id(&ctx)?;
        let id = core_call!(
            prompt::add_prompt(
                &self.pool,
                &*self.embedder,
                user_id,
                &a.text,
                &a.language,
                &a.tags,
            )
            .await
        );
        let created = prompt::get_prompt(&self.pool, user_id, id)
            .await
            .map_err(internal)?;
        ok_json(serde_json::to_value(created).map_err(internal)?)
    }

    #[tool(
        description = "Fetch one prompt by id (e.g. an id returned by search).",
        annotations(read_only_hint = true)
    )]
    async fn get_prompt(
        &self,
        Parameters(a): Parameters<IdArgs>,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let user_id = user_id(&ctx)?;
        match prompt::get_prompt(&self.pool, user_id, a.id)
            .await
            .map_err(internal)?
        {
            Some(p) => ok_json(serde_json::to_value(p).map_err(internal)?),
            None => ok_json(json!({ "found": false, "id": a.id })),
        }
    }

    #[tool(
        description = "Update a prompt's text, language, and/or tags. Changing the text \
         re-embeds it so search stays accurate. Returns the updated record.",
        annotations(read_only_hint = false)
    )]
    async fn update_prompt(
        &self,
        Parameters(a): Parameters<UpdatePromptArgs>,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let user_id = user_id(&ctx)?;
        let fields = PromptUpdateFields {
            text: a.text,
            language: a.language,
            tags: a.tags,
        };
        if fields.is_empty() {
            return Err(McpError::invalid_params(
                "provide at least one of text / language / tags to update",
                None,
            ));
        }
        match core_call!(
            prompt::update_prompt(&self.pool, &*self.embedder, user_id, a.id, fields).await
        ) {
            Some(p) => ok_json(serde_json::to_value(p).map_err(internal)?),
            None => ok_json(json!({ "found": false, "id": a.id })),
        }
    }

    #[tool(
        description = "Delete a prompt by id. Its embedding and any links to stories go with it.",
        annotations(read_only_hint = false)
    )]
    async fn delete_prompt(
        &self,
        Parameters(a): Parameters<IdArgs>,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let user_id = user_id(&ctx)?;
        let deleted = prompt::delete_prompt(&self.pool, user_id, a.id)
            .await
            .map_err(internal)?;
        ok_json(json!({ "deleted": deleted, "id": a.id }))
    }

    #[tool(
        description = "Link a story to a prompt — record that the story is usable as an answer \
         to the prompt. Optionally attach a `notes` delivery hint; re-linking the \
         same pair just updates the notes. Returns `linked: false` if either id \
         isn't one of your records.",
        annotations(read_only_hint = false, destructive_hint = false)
    )]
    async fn link_prompt_story(
        &self,
        Parameters(a): Parameters<LinkArgs>,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let user_id = user_id(&ctx)?;
        let linked = core_call!(
            link::link(
                &self.pool,
                user_id,
                a.prompt_id,
                a.story_id,
                a.notes.as_deref(),
            )
            .await
        );
        ok_json(json!({ "linked": linked, "prompt_id": a.prompt_id, "story_id": a.story_id }))
    }

    #[tool(
        description = "Remove the link between a prompt and a story. Returns `unlinked: false` \
         if no such link existed (or an id isn't one of your records).",
        annotations(read_only_hint = false)
    )]
    async fn unlink_prompt_story(
        &self,
        Parameters(a): Parameters<UnlinkArgs>,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let user_id = user_id(&ctx)?;
        let unlinked = link::unlink(&self.pool, user_id, a.prompt_id, a.story_id)
            .await
            .map_err(internal)?;
        ok_json(json!({ "unlinked": unlinked, "prompt_id": a.prompt_id, "story_id": a.story_id }))
    }

    #[tool(
        description = "List the links from a prompt to its stories (newest first). Each link \
         carries the `story_id` and any `notes`; fetch the story text with \
         get_story. Returns `found: false` if the prompt isn't one of your records.",
        annotations(read_only_hint = true)
    )]
    async fn list_stories_for_prompt(
        &self,
        Parameters(a): Parameters<PromptIdArgs>,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let user_id = user_id(&ctx)?;
        match link::list_stories_for_prompt(&self.pool, user_id, a.prompt_id)
            .await
            .map_err(internal)?
        {
            Some(links) => ok_json(serde_json::to_value(links).map_err(internal)?),
            None => ok_json(json!({ "found": false, "prompt_id": a.prompt_id })),
        }
    }

    #[tool(
        description = "List the links from a story to its prompts (newest first). Each link \
         carries the `prompt_id` and any `notes`; fetch the prompt text with \
         get_prompt. Returns `found: false` if the story isn't one of your records.",
        annotations(read_only_hint = true)
    )]
    async fn list_prompts_for_story(
        &self,
        Parameters(a): Parameters<StoryIdArgs>,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let user_id = user_id(&ctx)?;
        match link::list_prompts_for_story(&self.pool, user_id, a.story_id)
            .await
            .map_err(internal)?
        {
            Some(links) => ok_json(serde_json::to_value(links).map_err(internal)?),
            None => ok_json(json!({ "found": false, "story_id": a.story_id })),
        }
    }
}

// Route through the cached `tool_router` field (the macro otherwise defaults to
// `Self::tool_router()`, which would rebuild the router — re-deriving every tool
// schema via schemars — on every call).
#[tool_handler(router = self.tool_router.clone())]
impl ServerHandler for McpServer {
    /// Replace the macro-generated `call_tool` with a thin wrapper that puts one
    /// span around every dispatch — `tool` name + the resolved `user` — plus
    /// start / finish / failure logging with elapsed time. The access log only
    /// ever sees `POST /mcp`, so this is where per-call context comes from.
    /// Routing is otherwise identical to the generated body (`ToolCallContext`
    /// over the cached router).
    ///
    /// It also refuses, as a tool error, a tool the credential's scopes don't
    /// cover (see [`allowed`]); [`list_tools`](Self::list_tools) doesn't offer
    /// those in the first place.
    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, McpError> {
        let tool = request.name.to_string();
        let caller = mcp_user(&context)?;
        let span = tracing::info_span!("mcp.tool", %tool, user = %caller.id);
        async move {
            if let Some(t) = self.tool_router.get(&tool)
                && !allowed(t, caller.scopes)
            {
                tracing::warn!(scopes = %caller.scopes, "tool call refused: scope not granted");
                return Ok(CallToolResult::error(vec![ContentBlock::text(format!(
                    "This connection wasn't granted the `{}` permission, so `{tool}` isn't \
                     available. Reconnect the app and allow it to use this tool.",
                    required_scope(t)
                ))])
                .into());
            }
            tracing::info!("tool call started");
            let started = std::time::Instant::now();
            let tcc = ToolCallContext::new(self, request, context);
            let result = self.tool_router.clone().call(tcc).await;
            let elapsed_ms = started.elapsed().as_millis() as u64;
            match &result {
                Ok(CallToolResponse::Complete(r)) if r.is_error.unwrap_or(false) => {
                    tracing::warn!(elapsed_ms, "tool call returned an error result")
                }
                Ok(_) => tracing::info!(elapsed_ms, "tool call finished"),
                Err(e) => tracing::warn!(elapsed_ms, error = %e.message, "tool call failed"),
            }
            result
        }
        .instrument(span)
        .await
    }

    /// Only the tools the credential's scopes allow.
    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, McpError> {
        let scopes = mcp_user(&context)?.scopes;
        Ok(ListToolsResult::with_all_items(visible_tools(
            self.tool_router.list_all(),
            scopes,
        )))
    }

    fn get_info(&self) -> ServerConfig {
        // `Implementation` / `ServerConfig` are `#[non_exhaustive]`, so build via
        // the SDK constructors rather than struct literals.
        // `from_build_env()` would read rmcp's own crate name/version (it
        // expands `env!` in the SDK), so set both to this server's identity.
        let mut server_info = Implementation::from_build_env();
        server_info.name = "heptapedal".to_string();
        server_info.version = env!("CARGO_PKG_VERSION").to_string();
        // No protocol version pinned: rmcp serves every revision it knows —
        // 2026-07-28's session-less `server/discover` (ChatGPT, issue #110) as
        // well as the older `initialize` handshake (Claude Code).
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(server_info)
            .with_instructions(
                "Heptapedal: your prepared interview / speaking-test material. Stories are \
                 tellings of an answer; prompts are questions you might be asked; they link \
                 many-to-many. Use `search` for similarity / paraphrase search across both.",
            )
    }
}

/// The owning `user_id` for this call, resolved upstream by the token middleware
/// ([`super::token_gate`]) and stashed in the request extensions, which rmcp
/// surfaces here through the request's [`axum::http::request::Parts`]. Absent
/// only if the middleware was bypassed — an internal error, not a client one.
fn user_id(ctx: &RequestContext<RoleServer>) -> Result<Uuid, McpError> {
    mcp_user(ctx).map(|u| u.id)
}

/// The authenticated caller: user and scopes (see [`user_id`]).
fn mcp_user(ctx: &RequestContext<RoleServer>) -> Result<McpUser, McpError> {
    ctx.extensions
        .get::<axum::http::request::Parts>()
        .and_then(|parts| parts.extensions.get::<McpUser>())
        .copied()
        .ok_or_else(|| McpError::internal_error("missing authenticated user", None))
}

/// The scope a tool needs. A tool's own `readOnlyHint` annotation decides:
/// `read` when it's annotated read-only, `write` otherwise — so a tool added
/// without annotations needs `write` (fails closed). The same annotation tells
/// clients which tools change data.
fn required_scope(tool: &Tool) -> &'static str {
    let read_only = tool.annotations.as_ref().and_then(|a| a.read_only_hint) == Some(true);
    if read_only { "read" } else { "write" }
}

fn allowed(tool: &Tool, scopes: Scopes) -> bool {
    match required_scope(tool) {
        "read" => scopes.read,
        _ => scopes.write,
    }
}

fn visible_tools(tools: Vec<Tool>, scopes: Scopes) -> Vec<Tool> {
    tools.into_iter().filter(|t| allowed(t, scopes)).collect()
}

/// Wrap a JSON value as an MCP tool result: a single text-content block holding
/// pretty-printed JSON, universally consumable by clients (the response shape is
/// unchanged from the hand-rolled transport).
fn ok_json(value: Value) -> Result<CallToolResult, McpError> {
    let text = serde_json::to_string_pretty(&value).unwrap_or_else(|_| value.to_string());
    Ok(CallToolResult::success(vec![ContentBlock::text(text)]))
}

/// The error result for a failed `hepta_core` call. A value over one of
/// [`hepta_core::limits`]' limits is the caller's to fix, so it becomes a tool error the
/// agent can read and act on; anything else is an internal error.
fn failed(e: anyhow::Error) -> Result<CallToolResult, McpError> {
    if let Some(limit) = e.downcast_ref::<LimitError>() {
        return Ok(CallToolResult::error(vec![ContentBlock::text(
            limit.to_string(),
        )]));
    }
    Err(internal(e))
}

fn internal(e: impl std::fmt::Display) -> McpError {
    McpError::internal_error(e.to_string(), None)
}

fn default_language() -> String {
    "en".to_string()
}

/// Arguments naming a single record by id — shared by the `get_*` / `delete_*`
/// tools across both kinds.
#[derive(Deserialize, JsonSchema)]
struct IdArgs {
    /// The record's UUID.
    id: Uuid,
}

#[derive(Deserialize, JsonSchema)]
struct ListEntriesByTagsArgs {
    /// The exact tag(s) to list entries for (e.g. ["job-interview"]). Multiple
    /// tags narrow to entries carrying every one of them. At least one required.
    tags: Vec<String>,
    /// Restrict to these entry kinds: "story" and/or "prompt". Omit for both.
    #[serde(default)]
    kinds: Vec<String>,
    /// Max entries to return (default 50).
    #[serde(default)]
    limit: Option<i64>,
    /// Skip this many of the newest entries before taking `limit` — the page
    /// cursor for paging through a large tag (default 0).
    #[serde(default)]
    offset: Option<i64>,
}

#[derive(Deserialize, JsonSchema)]
struct SearchArgs {
    /// Natural-language text to find similar entries to.
    query: String,
    /// Max hits to return (default 10).
    #[serde(default)]
    limit: Option<i64>,
    /// Only entries carrying all of these tags.
    #[serde(default)]
    tags: Vec<String>,
    /// Restrict to this language code (e.g. "en", "ja").
    #[serde(default)]
    language: Option<String>,
    /// Drop hits below this cosine similarity in [0,1].
    #[serde(default)]
    min_score: Option<f32>,
    /// Restrict to these entry kinds: "story" and/or "prompt". Omit for both.
    #[serde(default)]
    kinds: Vec<String>,
}

#[derive(Deserialize, JsonSchema)]
struct AddStoryArgs {
    /// The full telling, as the user would say it.
    text: String,
    /// Language code of the text (default "en").
    #[serde(default = "default_language")]
    language: String,
    /// Free-form tags, e.g. "leadership", "ielts".
    #[serde(default)]
    tags: Vec<String>,
}

#[derive(Deserialize, JsonSchema)]
struct UpdateStoryArgs {
    /// The story's UUID.
    id: Uuid,
    /// New full text (re-embeds).
    #[serde(default)]
    text: Option<String>,
    /// New language code.
    #[serde(default)]
    language: Option<String>,
    /// Replacement tag set (use [] to clear).
    #[serde(default)]
    tags: Option<Vec<String>>,
}

#[derive(Deserialize, JsonSchema)]
struct AddPromptArgs {
    /// The full question or speaking-test instruction text.
    text: String,
    /// Language code of the text (default "en").
    #[serde(default = "default_language")]
    language: String,
    /// Free-form tags, e.g. "ielts", "behavioral".
    #[serde(default)]
    tags: Vec<String>,
}

#[derive(Deserialize, JsonSchema)]
struct UpdatePromptArgs {
    /// The prompt's UUID.
    id: Uuid,
    /// New full text (re-embeds).
    #[serde(default)]
    text: Option<String>,
    /// New language code.
    #[serde(default)]
    language: Option<String>,
    /// Replacement tag set (use [] to clear).
    #[serde(default)]
    tags: Option<Vec<String>>,
}

#[derive(Deserialize, JsonSchema)]
struct LinkArgs {
    /// The prompt's UUID.
    prompt_id: Uuid,
    /// The story's UUID.
    story_id: Uuid,
    /// Optional delivery hint for this pairing (e.g. "use the short version").
    #[serde(default)]
    notes: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
struct UnlinkArgs {
    /// The prompt's UUID.
    prompt_id: Uuid,
    /// The story's UUID.
    story_id: Uuid,
}

#[derive(Deserialize, JsonSchema)]
struct PromptIdArgs {
    /// The prompt's UUID.
    prompt_id: Uuid,
}

#[derive(Deserialize, JsonSchema)]
struct StoryIdArgs {
    /// The story's UUID.
    story_id: Uuid,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tools() -> Vec<Tool> {
        McpServer::tool_router().list_all()
    }

    /// A size limit is the caller's to fix: a tool error carrying the reason.
    /// Anything else stays an internal error.
    #[test]
    fn a_limit_breach_is_a_tool_error_and_other_failures_are_internal() {
        let breach =
            hepta_core::limits::check_text(&"x".repeat(hepta_core::limits::MAX_TEXT_CHARS + 1))
                .unwrap_err();
        let result = failed(breach.into()).expect("a tool result, not a protocol error");
        assert_eq!(result.is_error, Some(true));
        let text = serde_json::to_string(&result.content).unwrap();
        assert!(text.contains("text is too long"), "{text}");

        assert!(failed(anyhow::anyhow!("database is down")).is_err());
    }

    fn names(tools: &[Tool]) -> Vec<String> {
        let mut names: Vec<_> = tools.iter().map(|t| t.name.to_string()).collect();
        names.sort();
        names
    }

    /// The `read` tools are exactly the scope table's in issue #84 (plus the
    /// tag tools added since); everything else needs `write`.
    #[test]
    fn read_only_tools_match_the_scope_table() {
        let read = Scopes {
            read: true,
            write: false,
        };
        assert_eq!(
            names(&visible_tools(tools(), read)),
            [
                "get_prompt",
                "get_story",
                "list_entries_by_tags",
                "list_prompts_for_story",
                "list_stories_for_prompt",
                "list_tags",
                "search",
            ]
        );
        let write = Scopes {
            read: false,
            write: true,
        };
        assert_eq!(
            names(&visible_tools(tools(), write)),
            [
                "add_prompt",
                "add_story",
                "delete_prompt",
                "delete_story",
                "link_prompt_story",
                "unlink_prompt_story",
                "update_prompt",
                "update_story",
            ]
        );
        assert_eq!(visible_tools(tools(), Scopes::ALL).len(), tools().len());
        assert!(visible_tools(tools(), Scopes::parse("offline_access")).is_empty());
    }

    /// A tool someone forgets to annotate needs `write`.
    #[test]
    fn unannotated_tools_need_write() {
        let mut tool = tools().into_iter().find(|t| t.name == "search").unwrap();
        assert_eq!(required_scope(&tool), "read");
        tool.annotations = None;
        assert_eq!(required_scope(&tool), "write");
    }
}
