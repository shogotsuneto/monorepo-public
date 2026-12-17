//! Reusable UI primitives: the styled building blocks every page composes from.
//!
//! Tailwind's own guidance is to reuse repeated utility runs through framework
//! components rather than `@apply` "semantic classes" in CSS — so the utilities
//! live here, and `style/input.css` keeps only `@import`, the dark-mode variant,
//! and a few classless element defaults (`@layer base`).
//!
//! Two shapes, split by what the thing *is*:
//! - **Components** ([`Page`], [`Field`], [`Notice`], [`Button`]) wrap a fixed
//!   element that carries structure, a variant, or behavior. [`Button`] forwards
//!   caller `attr:` / `on:` onto its root `<button>` (the same forwarding
//!   `<ActionForm attr:class>` relies on), so `<Button attr:type="submit"/>`
//!   acts like a bare button.
//! - **Class constants** ([`CARD`], [`INPUT`], [`MUTED`]) are utility runs that
//!   decorate *whichever* element reads best — a card is a `<div>`, `<li>`,
//!   `<form>`, or `<a>`; `MUTED` lands on `<p>`/`<span>`/`<div>`. A component
//!   would fix the element and fight that, so these stay strings applied
//!   in-markup (`class=CARD` / `class=format!("{CARD} mt-4")`). Still utilities
//!   in markup, just DRY'd in Rust — not a CSS `@apply` class.

use leptos::prelude::*;
use leptos_router::hooks::use_location;

/// A bordered surface for grouping content (list rows, forms, link cards).
pub const CARD: &str = "rounded-lg border border-zinc-200 bg-white p-4 shadow-sm \
    dark:border-zinc-800 dark:bg-zinc-900";

/// A full-width text input.
pub const INPUT: &str = "w-full rounded-md border border-zinc-300 bg-white px-3 py-1.5 \
    text-sm shadow-sm focus:border-sky-500 focus:ring-1 focus:ring-sky-500 focus:outline-none \
    dark:border-zinc-700 dark:bg-zinc-900";

/// Muted small print (timestamps, hints, counts).
pub const MUTED: &str = "text-xs text-zinc-500 dark:text-zinc-400";

/// The message shown when a server function fails. Deliberately generic — the
/// real cause (a DB / infrastructure error) is logged server-side, not surfaced
/// in the UI. Reused by the server helper so both ends say the same thing.
pub const GENERIC_ERROR: &str = "Something went wrong. Please try again.";

/// Page shell: centers the content column and sets the outer padding. Wraps the
/// header + routed page in `App`.
#[component]
pub fn Page(children: Children) -> impl IntoView {
    view! { <div class="mx-auto max-w-3xl px-4 py-8">{children()}</div> }
}

/// A labelled form field: the `<label>` wrapper + its caption, with the control
/// (and any hint) passed as children.
#[component]
pub fn Field(#[prop(into)] label: String, children: Children) -> impl IntoView {
    view! {
        <label class="mb-3 block">
            <span class="mb-1 block text-sm font-medium text-zinc-700 dark:text-zinc-300">
                {label}
            </span>
            {children()}
        </label>
    }
}

/// Which tone a [`Notice`] carries.
#[derive(Clone, Copy)]
pub enum NoticeKind {
    /// A failure / error (red).
    Error,
    /// A success / informational confirmation (green).
    Ok,
}

impl NoticeKind {
    fn classes(self) -> &'static str {
        match self {
            NoticeKind::Error => {
                "border-red-300 bg-red-50 text-red-700 \
                dark:border-red-900 dark:bg-red-950 dark:text-red-300"
            }
            NoticeKind::Ok => {
                "border-green-300 bg-green-50 text-green-700 \
                dark:border-green-900 dark:bg-green-950 dark:text-green-300"
            }
        }
    }
}

/// A short status banner (validation errors, confirmations). `class` adds
/// spacing/layout utilities (e.g. `"mt-4"`).
#[component]
pub fn Notice(
    kind: NoticeKind,
    #[prop(optional, into)] class: String,
    children: Children,
) -> impl IntoView {
    let base = "rounded-md border px-3 py-2 text-sm";
    view! { <div class=format!("{base} {} {class}", kind.classes())>{children()}</div> }
}

/// A top-nav link that highlights when it's the current route. Compares the
/// live `pathname` to `href` (exact match — the nav targets are leaf routes), so
/// the active section reads as accented while the rest stay muted. Client-side
/// navigation like any in-app `<a>`.
#[component]
pub fn NavLink(#[prop(into)] href: String, children: Children) -> impl IntoView {
    let location = use_location();
    let target = href.clone();
    let active = move || location.pathname.get() == target;
    view! {
        <a
            href=href
            class=move || {
                let base = "text-sm font-medium no-underline transition-colors";
                if active() {
                    format!("{base} text-sky-600 dark:text-sky-400")
                } else {
                    format!(
                        "{base} text-zinc-600 hover:text-zinc-900 \
                         dark:text-zinc-400 dark:hover:text-zinc-100",
                    )
                }
            }
        >
            {children()}
        </a>
    }
}

/// A button. `primary` is the accented call-to-action variant; `class` adds
/// extra utilities (width, flex). Native attributes (`type`, `title`, …) and
/// events (`on:click`) are forwarded onto the `<button>` via `attr:` / `on:`.
///
/// Base holds only structural utilities; each variant supplies the *full* color
/// set, so the two never set the same property — avoiding the order-dependent
/// override the old `.btn` + `.btn-primary` pair relied on.
#[component]
pub fn Button(
    #[prop(optional)] primary: bool,
    #[prop(optional, into)] class: String,
    children: Children,
) -> impl IntoView {
    let base = "inline-flex items-center gap-1.5 rounded-md border px-3 py-1.5 \
        text-sm font-medium transition-colors \
        disabled:cursor-not-allowed disabled:opacity-50";
    let variant = if primary {
        "border-transparent bg-sky-600 text-white hover:bg-sky-500 \
            dark:bg-sky-500 dark:text-white dark:hover:bg-sky-400"
    } else {
        "border-zinc-300 bg-white text-zinc-800 hover:bg-zinc-100 \
            dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-100 dark:hover:bg-zinc-800"
    };
    view! { <button class=format!("{base} {variant} {class}")>{children()}</button> }
}
