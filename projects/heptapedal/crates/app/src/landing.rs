use leptos::prelude::*;

use crate::ui::{CARD, MUTED};

/// Public landing page, shown at `/` for logged-out visitors (the dashboard
/// takes over once signed in — see the `/` route in [`crate::App`]). The
/// product's front door: what Heptapedal is, what you can do with it, and how it
/// fits an AI-assistant workflow, with sign-up / sign-in calls to action.
#[component]
pub fn Landing() -> impl IntoView {
    view! {
        <section class="py-6 sm:py-10">
            <h1 class="text-3xl font-semibold tracking-tight sm:text-4xl">
                "Interview prep, driven by your AI agent."
            </h1>
            <p class="mt-4 max-w-2xl text-lg text-zinc-600 dark:text-zinc-300">
                "Heptapedal is a personal store of your interview and speaking-test prep — the "
                "questions you might be asked and the answers you've prepared — built first to be "
                "used through an AI agent over MCP, not a web form. The web app is a companion: "
                "search by meaning and rehearse when you'd rather click than talk."
            </p>
            <div class="mt-6 flex flex-wrap gap-3">
                <a href="/signup" class=CTA_PRIMARY>"Create account"</a>
                <a href="/login" class=CTA_SECONDARY>"Sign in"</a>
            </div>
        </section>

        <section class="grid gap-3 sm:grid-cols-3">
            {feature(
                "Agent-first",
                "Add, link, search, and rehearse your material by talking to an AI agent like \
                 Claude — a built-in MCP server makes preparing a conversation.",
            )}
            {feature(
                "Search by meaning",
                "Similarity / paraphrase search across everything you've saved — find the story \
                 that fits a question even when the wording is different.",
            )}
            {feature(
                "Practice mode",
                "Read the question, answer it in your head, then reveal your prepared telling. \
                 Filter by tag to drill one topic at a time.",
            )}
        </section>

        <section class="mt-10">
            <h2>"How it works"</h2>
            <ol class="mt-3 space-y-2 text-zinc-600 dark:text-zinc-300">
                <li>"1. Connect your AI agent with a personal access token (MCP)."</li>
                <li>
                    "2. Ask it to save your "<strong>"prompts"</strong>" (questions) and "
                    <strong>"stories"</strong>" (prepared answers), and link each story to the "
                    "prompts it answers."
                </li>
                <li>
                    "3. Search by meaning and rehearse — by talking to your agent, or in the "
                    "companion web app."
                </li>
            </ol>
        </section>

        <footer class=format!("{MUTED} mt-12 border-t border-zinc-200 pt-4 dark:border-zinc-800")>
            "Built with Rust (Leptos SSR + axum) and Postgres + pgvector for semantic search, with a "
            "Model Context Protocol server. Deployed on Kubernetes with Helm and Argo CD."
        </footer>
    }
}

/// The hero call-to-action links. Styled like [`crate::ui::Button`]'s two
/// variants, but as `<a>` (real navigation to `/signup` / `/login`) — a
/// `<button>` inside an `<a>` would be invalid, so these decorate the anchor.
const CTA_PRIMARY: &str = "inline-flex items-center rounded-md border border-transparent \
    bg-sky-600 px-4 py-2 text-sm font-medium text-white no-underline transition-colors \
    hover:bg-sky-500 dark:bg-sky-500 dark:hover:bg-sky-400";
const CTA_SECONDARY: &str = "inline-flex items-center rounded-md border border-zinc-300 \
    bg-white px-4 py-2 text-sm font-medium text-zinc-800 no-underline transition-colors \
    hover:bg-zinc-100 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-100 \
    dark:hover:bg-zinc-800";

/// One feature card: a title over a short description.
fn feature(title: &str, desc: &str) -> impl IntoView {
    let (title, desc) = (title.to_string(), desc.to_string());
    view! {
        <div class=CARD>
            <div class="font-medium">{title}</div>
            <p class=format!("{MUTED} mt-1")>{desc}</p>
        </div>
    }
}
