//! Browse domain: the unfiltered list page and the server function behind it.
//!
//! Co-located like [`crate::pat`] / [`crate::search`] — the `Browse` component,
//! the view types it renders, and the [`browse_all`] server function are one
//! feature. This is the plain "show me everything" view: both kinds,
//! newest-edited first, each entry annotated with its linked counterparts (the
//! stories that answer a prompt, the prompts a story answers) and the per-link
//! delivery note. No tag / language / similarity filter (that's what
//! [`crate::search`] is for); the richer browse UI (filter, read/edit) grows
//! from here.
//!
//! Links are shown *inline* on each entry. The page fetches everything in one
//! round trip ([`browse_all`]: stories + prompts + links) and resolves each
//! link's counterpart text from the lists it already has — no per-row query,
//! and the link rows carry only ids + notes.

use leptos::prelude::*;
use uuid::Uuid;

#[cfg(feature = "ssr")]
use crate::session::{internal_error, require_user};
use crate::ui::{CARD, GENERIC_ERROR, MUTED, Notice, NoticeKind};

/// Upper bound on rows per kind. A personal corpus is small (see the per-user
/// scale note in `CLAUDE.md`); this is a guard rail, not a paging boundary.
#[cfg(feature = "ssr")]
const LIST_LIMIT: i64 = 1000;

/// One prompt or story row for the list UI. Shared by both kinds (they carry
/// the same display fields); defined here so the type is nameable on both
/// targets, with the timestamp flattened to a date string the wasm client can
/// render without `hepta-core` / `time`.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct EntryView {
    pub id: Uuid,
    pub text: String,
    pub tags: Vec<String>,
    pub language: String,
    pub updated: String,
}

/// One prompt↔story link: just the endpoints + note. The page resolves each id
/// to its text from the entry lists, so no entity text travels here.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct LinkRow {
    pub prompt_id: Uuid,
    pub story_id: Uuid,
    pub notes: Option<String>,
}

/// Everything the browse page needs, fetched together so the inline link
/// annotations can be resolved client-side in one pass.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct BrowseData {
    pub stories: Vec<EntryView>,
    pub prompts: Vec<EntryView>,
    pub links: Vec<LinkRow>,
}

/// Unfiltered browse page: every story and every prompt the signed-in user
/// owns, newest-edited first, each annotated with its linked counterparts.
#[component]
pub fn Browse() -> impl IntoView {
    let data = Resource::new(|| (), |_| async move { browse_all().await });

    view! {
        <h1>"Browse"</h1>
        <p class=format!("{MUTED} mt-1")>"Everything you've saved, newest edit first, with its links. Use "
            <a href="/search">"search"</a>" to find by meaning."</p>

        <Suspense fallback=move || view! { <p class=format!("{MUTED} mt-4")>"Loading…"</p> }>
            {move || Suspend::new(async move {
                match data.await {
                    Err(_) => view! { <Notice kind=NoticeKind::Error class="mt-4">{GENERIC_ERROR}</Notice> }.into_any(),
                    Ok(d) => view! {
                        <h2>"Stories"</h2>
                        {section(&d.stories, &d.links, &d.prompts, true)}
                        <h2>"Prompts"</h2>
                        {section(&d.prompts, &d.links, &d.stories, false)}
                    }
                    .into_any(),
                }
            })}
        </Suspense>
    }
}

/// Render one kind's section: a count, then each entry with its linked
/// counterparts inline. `is_story` selects which end of each link to match on
/// (and which list holds the counterpart text).
fn section(
    entries: &[EntryView],
    links: &[LinkRow],
    counterparts: &[EntryView],
    is_story: bool,
) -> AnyView {
    let noun = if is_story { "stories" } else { "prompts" };
    if entries.is_empty() {
        return view! { <p class=MUTED>"No "{noun}" yet."</p> }.into_any();
    }
    let count = entries.len();
    let rows = entries
        .iter()
        .map(|e| {
            // Counterparts of this entry: the links touching it, each resolved
            // to the counterpart's text via the list we already loaded.
            let cps: Vec<(String, Option<String>)> = links
                .iter()
                .filter(|l| {
                    if is_story {
                        l.story_id == e.id
                    } else {
                        l.prompt_id == e.id
                    }
                })
                .filter_map(|l| {
                    let cp_id = if is_story { l.prompt_id } else { l.story_id };
                    counterparts
                        .iter()
                        .find(|c| c.id == cp_id)
                        .map(|c| (c.text.clone(), l.notes.clone()))
                })
                .collect();
            let label = link_label(cps.len(), is_story);
            entry_li(e, label, cps)
        })
        .collect_view();

    view! {
        <p class=MUTED>{count}" "{noun}</p>
        <ul class="mt-3 space-y-3">{rows}</ul>
    }
    .into_any()
}

/// The "↳ answers N prompts" / "↳ N stories available" line, or empty when the
/// entry has no links.
fn link_label(n: usize, is_story: bool) -> String {
    if n == 0 {
        String::new()
    } else if is_story {
        format!("↳ answers {n} prompt{}", if n == 1 { "" } else { "s" })
    } else {
        format!("↳ {n} stor{} available", if n == 1 { "y" } else { "ies" })
    }
}

/// One entry `<li>`: its meta line, full text, and (if any) the linked
/// counterparts as a sublist with their delivery notes.
fn entry_li(e: &EntryView, label: String, counterparts: Vec<(String, Option<String>)>) -> AnyView {
    let tags = if e.tags.is_empty() {
        String::new()
    } else {
        format!(" [{}]", e.tags.join(", "))
    };
    let (lang, updated, text) = (e.language.clone(), e.updated.clone(), e.text.clone());

    let links_view = if counterparts.is_empty() {
        ().into_any()
    } else {
        let items = counterparts
            .into_iter()
            .map(|(t, notes)| {
                let note_view = match notes {
                    Some(n) => {
                        view! { <span class=format!("{MUTED} block")>"note: "{n}</span> }.into_any()
                    }
                    None => ().into_any(),
                };
                view! { <li>{truncate(&t, 100)}{note_view}</li> }
            })
            .collect_view();
        view! {
            <div class="mt-2 border-l-2 border-zinc-200 pl-3 dark:border-zinc-700">
                <span class=MUTED>{label}</span>
                <ul class="mt-1 space-y-1 text-sm">{items}</ul>
            </div>
        }
        .into_any()
    };

    view! {
        <li class=CARD>
            <div class=MUTED><code>{lang}</code>" · updated "{updated}{tags}</div>
            <p class="mt-1">{text}</p>
            {links_view}
        </li>
    }
    .into_any()
}

/// Shorten a counterpart's text for the inline sublist (the full text is shown
/// in its own section). Char-aware so it never splits a UTF-8 boundary.
fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let head: String = s.chars().take(max).collect();
        format!("{head}…")
    }
}

/// Everything the browse page needs in one call: the signed-in user's stories,
/// prompts, and links (all newest-first).
#[server]
pub async fn browse_all() -> Result<BrowseData, ServerFnError> {
    let user = require_user().await?;
    let pool = expect_context::<hepta_core::PgPool>();

    let stories = hepta_core::story::list_stories(&pool, user.id, LIST_LIMIT)
        .await
        .map_err(|e| internal_error("browse: list stories", e))?;
    let prompts = hepta_core::prompt::list_prompts(&pool, user.id, LIST_LIMIT)
        .await
        .map_err(|e| internal_error("browse: list prompts", e))?;
    let links = hepta_core::link::list_links(&pool, user.id)
        .await
        .map_err(|e| internal_error("browse: list links", e))?;

    Ok(BrowseData {
        stories: stories.into_iter().map(story_view).collect(),
        prompts: prompts.into_iter().map(prompt_view).collect(),
        links: links
            .into_iter()
            .map(|l| LinkRow {
                prompt_id: l.prompt_id,
                story_id: l.story_id,
                notes: l.notes,
            })
            .collect(),
    })
}

#[cfg(feature = "ssr")]
fn story_view(s: hepta_core::story::Story) -> EntryView {
    EntryView {
        id: s.id,
        text: s.text,
        tags: s.tags,
        language: s.language,
        updated: s.updated_at.date().to_string(),
    }
}

#[cfg(feature = "ssr")]
fn prompt_view(p: hepta_core::prompt::Prompt) -> EntryView {
    EntryView {
        id: p.id,
        text: p.text,
        tags: p.tags,
        language: p.language,
        updated: p.updated_at.date().to_string(),
    }
}
