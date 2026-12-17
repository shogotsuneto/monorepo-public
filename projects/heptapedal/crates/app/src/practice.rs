//! Practice domain: the practice page and the server function behind it.
//!
//! Co-located like [`crate::browse`] / [`crate::search`] — the `Practice`
//! component, the [`PracticeItem`] it renders, and the [`practice_items`] server
//! function are one feature.
//!
//! A **practice item is one prompt↔story link**: the prompt is the question, the
//! story is one prepared telling of the answer, and the link's `notes` ride along
//! as a delivery hint. A prompt or story with no links yields no item — you can
//! only rehearse a question that has a prepared answer. Item identity is the link
//! pair `(prompt_id, story_id)`, kept stable so a future review-scheduling table
//! (spaced repetition) can key off it without reshaping this.
//!
//! **Tag filtering is client-side.** [`practice_items`] fetches the whole set
//! once (the same three reads [`crate::browse`] makes, assembled into pairs
//! server-side), and the page filters it reactively in the browser as tag chips
//! toggle — no round trip per filter, which keeps drilling through items instant.
//! That fits Heptapedal's per-user scale (a small corpus; see the scan note in
//! `CLAUDE.md`): the full fetch is cheap, and an item's tag set is the union of
//! *both* endpoints' tags, which is trivial to build in Rust but awkward in SQL.
//! If a corpus ever outgrows this, the seam to push the filter into SQL is
//! [`practice_items`] — the UI stays put.
//!
//! Reveal uses the native `<details>`/`<summary>` element, so the answer opens
//! with zero JS (it works before hydration); only the tag filter needs hydration.

use leptos::prelude::*;
use uuid::Uuid;

#[cfg(feature = "ssr")]
use crate::session::{internal_error, require_user};
use crate::ui::{CARD, GENERIC_ERROR, MUTED, Notice, NoticeKind};

/// Upper bound on entities pulled per kind when assembling the set. A personal
/// corpus is small (see the per-user scale note in `CLAUDE.md`); a guard rail,
/// not a paging boundary — mirrors [`crate::browse`].
#[cfg(feature = "ssr")]
const LIST_LIMIT: i64 = 1000;

/// One practice item: a prompt↔story link resolved to its texts. The `*_id` pair
/// is the item's identity (and a future review-scheduling key); `tags` is the
/// union of the prompt's and story's tags (deduped, sorted) — what the page
/// filters on. Defined here so the type is nameable on both targets (a server-fn
/// return).
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct PracticeItem {
    pub prompt_id: Uuid,
    pub story_id: Uuid,
    /// The prompt text — the question to rehearse.
    pub question: String,
    /// The story text — the prepared telling of the answer (revealed on demand).
    pub answer: String,
    /// The link's delivery note, shown with the answer.
    pub note: Option<String>,
    /// Prompt tags ∪ story tags, deduped and sorted.
    pub tags: Vec<String>,
}

/// Practice page: every linked prompt→story pair the user owns as a question to
/// rehearse — read it, answer, then reveal the prepared telling — filterable by
/// tag. The set loads once via a `Resource`; the tag filter is a client-side
/// signal so toggling a chip re-renders instantly without a round trip.
#[component]
pub fn Practice() -> impl IntoView {
    let items = Resource::new(|| (), |_| async move { practice_items().await });
    // Selected tags — the client-side filter. Empty means "show every item".
    // `RwSignal` is `Copy`, so it threads into the chip and list closures freely.
    let selected = RwSignal::new(Vec::<String>::new());

    view! {
        <h1>"Practice"</h1>
        <p class=format!("{MUTED} mt-1")>"Rehearse answering your prompts: the question is up \
            front — answer it, then reveal your prepared telling. Filter by tag to drill a topic."</p>

        <Suspense fallback=move || view! { <p class=format!("{MUTED} mt-4")>"Loading…"</p> }>
            {move || Suspend::new(async move {
                match items.await {
                    Err(_) => view! {
                        <Notice kind=NoticeKind::Error class="mt-4">{GENERIC_ERROR}</Notice>
                    }.into_any(),
                    Ok(items) if items.is_empty() => view! {
                        <p class=format!("{MUTED} mt-4")>"Nothing to practice yet — link a story to \
                            a prompt with an AI assistant over MCP and it shows up here."</p>
                    }.into_any(),
                    Ok(items) => {
                        // The set's distinct tags, for the filter chips.
                        let mut universe: Vec<String> =
                            items.iter().flat_map(|i| i.tags.clone()).collect();
                        universe.sort();
                        universe.dedup();
                        // Stash the set so the reactive filter closure can read it
                        // without moving it out of this one-shot async block.
                        let items = StoredValue::new(items);

                        let chips = universe.into_iter().map(|tag| {
                            let on = {
                                let tag = tag.clone();
                                move || selected.get().contains(&tag)
                            };
                            let toggle = {
                                let tag = tag.clone();
                                move |_| selected.update(|sel| match sel.iter().position(|s| *s == tag) {
                                    Some(i) => { sel.remove(i); }
                                    None => sel.push(tag.clone()),
                                })
                            };
                            view! {
                                <button class=move || chip_class(on()) on:click=toggle>{tag}</button>
                            }
                        }).collect_view();

                        let list = move || {
                            let sel = selected.get();
                            let filtered: Vec<PracticeItem> = items.with_value(|is| {
                                is.iter()
                                    .filter(|i| sel.iter().all(|t| i.tags.contains(t)))
                                    .cloned()
                                    .collect()
                            });
                            if filtered.is_empty() {
                                view! { <p class=format!("{MUTED} mt-4")>"Nothing matches."</p> }
                                    .into_any()
                            } else {
                                view! {
                                    <p class=format!("{MUTED} mt-4")>{filtered.len()}" to practice"</p>
                                    <ul class="mt-3 space-y-3">
                                        {filtered.into_iter().map(item_li).collect_view()}
                                    </ul>
                                }.into_any()
                            }
                        };

                        view! {
                            <div class="mt-4 flex flex-wrap gap-2">{chips}</div>
                            {list}
                        }.into_any()
                    }
                }
            })}
        </Suspense>
    }
}

/// One filter chip's classes, accented when its tag is selected.
fn chip_class(on: bool) -> String {
    let base = "rounded-full border px-3 py-1 text-xs transition-colors";
    let variant = if on {
        "border-transparent bg-sky-600 text-white dark:bg-sky-500"
    } else {
        "border-zinc-300 bg-white text-zinc-700 hover:bg-zinc-100 \
            dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-300 dark:hover:bg-zinc-800"
    };
    format!("{base} {variant}")
}

/// One item `<li>`: a `<details>` whose summary is the question and whose body is
/// the prepared answer plus the delivery note, then the tag line. The `<details>`
/// reveal is native HTML, so the answer opens without JS.
fn item_li(i: PracticeItem) -> impl IntoView {
    let note_view = match i.note {
        Some(n) => view! { <p class=format!("{MUTED} mt-2")>"note: "{n}</p> }.into_any(),
        None => ().into_any(),
    };
    let tags_view = if i.tags.is_empty() {
        ().into_any()
    } else {
        view! { <div class=format!("{MUTED} mt-2")>{i.tags.join(", ")}</div> }.into_any()
    };
    view! {
        <li class=CARD>
            <details>
                <summary class="cursor-pointer font-medium">{i.question}</summary>
                <p class="mt-2 border-t border-zinc-200 pt-2 dark:border-zinc-700">{i.answer}</p>
                {note_view}
            </details>
            {tags_view}
        </li>
    }
}

/// Assemble the signed-in user's practice set: every prompt→story link resolved
/// to a [`PracticeItem`], newest link first.
///
/// The same three reads [`crate::browse::browse_all`] makes (stories, prompts,
/// links — all from `hepta_core`), paired here into items. No new core logic:
/// this is view-shaping (joining ids to text), like browse does, just into pairs
/// instead of inline annotations.
#[server]
pub async fn practice_items() -> Result<Vec<PracticeItem>, ServerFnError> {
    use std::collections::HashMap;

    let user = require_user().await?;
    let pool = expect_context::<hepta_core::PgPool>();

    let stories = hepta_core::story::list_stories(&pool, user.id, LIST_LIMIT)
        .await
        .map_err(|e| internal_error("practice: list stories", e))?;
    let prompts = hepta_core::prompt::list_prompts(&pool, user.id, LIST_LIMIT)
        .await
        .map_err(|e| internal_error("practice: list prompts", e))?;
    let links = hepta_core::link::list_links(&pool, user.id)
        .await
        .map_err(|e| internal_error("practice: list links", e))?;

    // Index both kinds by id so each link resolves in one lookup.
    let prompts: HashMap<Uuid, hepta_core::prompt::Prompt> =
        prompts.into_iter().map(|p| (p.id, p)).collect();
    let stories: HashMap<Uuid, hepta_core::story::Story> =
        stories.into_iter().map(|s| (s.id, s)).collect();

    let items = links
        .into_iter()
        .filter_map(|l| {
            let p = prompts.get(&l.prompt_id)?;
            let s = stories.get(&l.story_id)?;
            let mut tags: Vec<String> = p.tags.iter().chain(s.tags.iter()).cloned().collect();
            tags.sort();
            tags.dedup();
            Some(PracticeItem {
                prompt_id: l.prompt_id,
                story_id: l.story_id,
                question: p.text.clone(),
                answer: s.text.clone(),
                note: l.notes,
                tags,
            })
        })
        .collect();

    Ok(items)
}
