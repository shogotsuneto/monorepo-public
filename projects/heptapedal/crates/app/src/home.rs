use leptos::prelude::*;

use crate::browse::browse_all;
use crate::session::current_user;
use crate::ui::{CARD, GENERIC_ERROR, MUTED, Notice, NoticeKind};

/// Authenticated landing page — a small dashboard. Only reachable with a valid
/// session (the router's `ProtectedRoute` redirects otherwise). It shows who's
/// signed in, the size of their corpus (stories / prompts / links), quick links
/// into the sections, and how to add material. Both the identity and the counts
/// come from `#[server]` functions loaded into `Resource`s: the values are
/// serialized into the SSR payload, so the client hydrates the same text.
#[component]
pub fn Home() -> impl IntoView {
    let user = Resource::new(|| (), |_| async move { current_user().await });
    let data = Resource::new(|| (), |_| async move { browse_all().await });

    view! {
        <h1>"Dashboard"</h1>

        <Suspense fallback=move || view! { <p class=format!("{MUTED} mt-1")>"Loading…"</p> }>
            {move || Suspend::new(async move {
                let email = user.await.ok().flatten().map(|u| u.email);
                match data.await {
                    Err(_) => view! {
                        <Notice kind=NoticeKind::Error class="mt-2">{GENERIC_ERROR}</Notice>
                    }.into_any(),
                    Ok(d) => {
                        let greeting = match email {
                            Some(e) => format!("Signed in as {e}"),
                            None => "Signed in.".to_string(),
                        };
                        view! {
                            <p class=format!("{MUTED} mt-1")>{greeting}</p>
                            <div class="mt-4 grid grid-cols-1 gap-3 sm:grid-cols-3">
                                {stat(d.stories.len(), "Stories")}
                                {stat(d.prompts.len(), "Prompts")}
                                {stat(d.links.len(), "Links")}
                            </div>
                        }.into_any()
                    }
                }
            })}
        </Suspense>

        <h2 class="mt-8">"Jump in"</h2>
        <nav class="mt-3 grid gap-3 sm:grid-cols-2">
            {card("/browse", "Browse", "Everything you've saved, with its links")}
            {card("/practice", "Practice", "Rehearse answers to your prompts")}
            {card("/search", "Search", "Find your material by meaning")}
            {card("/tokens", "Tokens", "Access tokens to connect your AI assistant over MCP")}
        </nav>

        <p class=format!("{MUTED} mt-6")>
            "Add stories and prompts — and link them — with an AI assistant over MCP (see "
            <a href="/tokens">"Tokens"</a>"); they show up here to browse, search, and practice."
        </p>
    }
}

/// One dashboard stat tile: a big count over its label.
fn stat(n: usize, label: &str) -> impl IntoView {
    let label = label.to_string();
    view! {
        <div class=format!("{CARD} text-center")>
            <div class="text-2xl font-semibold tabular-nums">{n}</div>
            <div class=MUTED>{label}</div>
        </div>
    }
}

/// One quick-link card into a section.
fn card(href: &str, title: &str, desc: &str) -> impl IntoView {
    let (href, title, desc) = (href.to_string(), title.to_string(), desc.to_string());
    view! {
        <a href=href class=format!("{CARD} no-underline transition-colors hover:border-sky-400")>
            <div class="font-medium">{title}</div>
            <div class=MUTED>{desc}</div>
        </a>
    }
}
