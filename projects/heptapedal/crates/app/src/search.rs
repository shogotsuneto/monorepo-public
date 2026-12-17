//! Search domain: the similarity-search page and the server function behind it.
//!
//! Co-located like [`crate::pat`] — the `Search` component, the [`HitView`] it
//! renders, and the [`search_entries`] server function are one feature. The
//! query is embedded and matched server-side ([`hepta_core::search`]); the
//! browser only submits text and renders hits.
//!
//! This is the web counterpart to the MCP `search` tool: meaning-based
//! similarity / paraphrase search across both stories and prompts, not keyword
//! match. The page issues it as a server *action* (an `<ActionForm>`), so a
//! search is a normal form submit that works with or without hydration.

use leptos::form::ActionForm;
use leptos::prelude::*;
use uuid::Uuid;

#[cfg(feature = "ssr")]
use crate::session::{internal_error, require_user};
use crate::ui::{Button, CARD, GENERIC_ERROR, INPUT, MUTED, Notice, NoticeKind};

/// One search hit for the UI. Mirrors [`hepta_core::search::SearchHit`] but is
/// defined here so the type is nameable on both targets (server-fn returns must
/// be); the `kind` enum and timestamp are flattened to strings the wasm client
/// can render without depending on `hepta-core` / `time`.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct HitView {
    pub id: Uuid,
    pub kind: String,
    pub score: f32,
    pub text: String,
    pub tags: Vec<String>,
    pub language: String,
    pub updated: String,
}

/// Similarity-search page. The query is a server *action* (`<ActionForm>`);
/// its result — a `Vec<HitView>` — is rendered from `action.value()`. Empty
/// `kinds` means "both stories and prompts" (see [`hepta_core::search::search`]).
#[component]
pub fn Search() -> impl IntoView {
    let action = ServerAction::<SearchEntries>::new();

    view! {
        <h1>"Search"</h1>
        <p class=format!("{MUTED} mt-1")>"Similarity / paraphrase search across your stories and \
            prompts — meaning-based, not keyword match."</p>

        <ActionForm action=action attr:class="mt-4 flex gap-2">
            <input
                class=INPUT
                name="query"
                placeholder="e.g. a time I led a team through a hard problem"
                required
                autofocus
            />
            <Button primary=true attr:r#type="submit" class="shrink-0">"Search"</Button>
        </ActionForm>

        {move || action.value().get().map(|res| match res {
            Ok(hits) if hits.is_empty() => {
                view! { <p class=format!("{MUTED} mt-4")>"No matches."</p> }.into_any()
            }
            Ok(hits) => view! {
                <ul class="mt-4 space-y-3">
                    {hits.into_iter().map(|h| {
                        let score = format!("{:.3}", h.score);
                        let tags = if h.tags.is_empty() {
                            String::new()
                        } else {
                            format!(" · {}", h.tags.join(", "))
                        };
                        view! {
                            <li class=CARD>
                                <div class=MUTED>
                                    <code>{h.kind}</code>" · score "{score}
                                    " · "{h.language}" · updated "{h.updated}{tags}
                                </div>
                                <p class="mt-1">{h.text}</p>
                            </li>
                        }
                    }).collect_view()}
                </ul>
            }
            .into_any(),
            Err(_) => view! { <Notice kind=NoticeKind::Error class="mt-4">{GENERIC_ERROR}</Notice> }.into_any(),
        })}
    }
}

/// Run a similarity search over the signed-in user's stories and prompts.
///
/// A thin adapter over [`hepta_core::search::search`] — the same call the MCP
/// `search` tool makes — scoped to the authenticated user. Defaults: both
/// kinds, up to 20 hits, no tag / language / score filters.
#[server]
pub async fn search_entries(query: String) -> Result<Vec<HitView>, ServerFnError> {
    use std::sync::Arc;

    let user = require_user().await?;
    let pool = expect_context::<hepta_core::PgPool>();
    let embedder = expect_context::<Arc<hepta_core::embedder::TeiEmbedder>>();

    let result = hepta_core::search::search(
        &pool,
        embedder.as_ref(),
        user.id,
        &query,
        20,
        &[],
        None,
        None,
        &[],
    )
    .await
    .map_err(
        |e| match e.downcast_ref::<hepta_core::limits::LimitError>() {
            // The user's to fix, so say what was wrong.
            Some(limit) => ServerFnError::new(limit.to_string()),
            None => internal_error("search: embed + query", e),
        },
    )?;

    Ok(result
        .results
        .into_iter()
        .map(|h| HitView {
            id: h.id,
            kind: h.kind.as_str().to_string(),
            score: h.score,
            text: h.text,
            tags: h.tags,
            language: h.language,
            updated: h.updated_at.date().to_string(),
        })
        .collect())
}
