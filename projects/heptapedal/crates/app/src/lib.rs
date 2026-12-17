//! Heptapedal web UI (the `web` surface).
//!
//! A dual-target Leptos crate: compiled to wasm for the browser (the `hydrate`
//! feature, driven by the `hepta-frontend` cdylib) and to native for
//! server-side rendering (the `ssr` feature, linked into `hepta-server`).
//!
//! ## Layout — organised by domain, not by mechanism
//!
//! - [`shell`] / [`App`] — the HTML document shell and the root router (here).
//! - [`landing`] — the public front page at `/` for logged-out visitors; once
//!   signed in, `/` renders [`home`] (the dashboard) instead.
//! - [`home`] / [`login`] / [`signup`] — page components for those routes.
//! - [`set_password`] — the sign-up completion page: the magic link from the
//!   sign-up email lands here to confirm the address and choose a password.
//! - [`forgot_password`] / [`reset_password`] — the two-step password-reset
//!   pages (request a link / set a new password from the email link).
//! - [`browse`] — the unfiltered list page (every story + prompt) **and** its
//!   `#[server]` functions + view type, co-located.
//! - [`search`] — the similarity-search page **and** its `#[server]` function +
//!   view type, co-located (the web counterpart to the MCP `search` tool).
//! - [`pat`] — the personal-access-token feature: its page **and** the
//!   `#[server]` functions + view type behind it, co-located.
//! - [`connections`] — connected apps (OAuth MCP clients) and disconnecting them
//! - [`consent`] — the OAuth consent page (an MCP client asking to connect)
//!   **and** its `#[server]` function, co-located.
//! - [`session`] — the signed-in identity (a `current_user` server fn + shared
//!   ssr helpers), used across pages.
//! - [`ui`] — the styled building blocks every page composes from (components +
//!   class constants), so the Tailwind utility runs live in Rust, not `@apply`.
//!
//! `#[server]` functions live with the domain they serve, not in a "server
//! functions" bucket: their bodies run only under `cfg(feature = "ssr")` and
//! call into [`hepta_core`], while the same signatures compile to wasm as typed
//! RPC stubs — that's why `hepta-core` is an `ssr`-only dependency.

mod browse;
mod captcha;
mod connections;
mod consent;
mod forgot_password;
mod home;
mod landing;
mod login;
mod pat;
mod practice;
mod reset_password;
mod search;
mod session;
mod set_password;
mod signup;
mod ui;

use leptos::prelude::*;
use leptos_meta::{HashedStylesheet, Link, Meta, MetaTags, Title, provide_meta_context};
use leptos_router::{
    StaticSegment,
    components::{ProtectedRoute, Route, Router, Routes},
};

use browse::Browse;
#[cfg(feature = "ssr")]
pub use captcha::TurnstileSiteKey;
use connections::Connections;
use consent::Consent;
use forgot_password::ForgotPassword;
use home::Home;
use landing::Landing;
use login::Login;
use pat::Pats;
use practice::Practice;
use reset_password::ResetPassword;
use search::Search;
use set_password::SetPassword;
use signup::Signup;
use ui::{Button, NavLink, Page};

/// The HTML document shell. The server renders this once per request; the
/// `HydrationScripts` it emits bootstrap the wasm bundle that then hydrates
/// `App` in place.
///
/// The stylesheet link lives here (not in [`App`]) via `HashedStylesheet`,
/// which reads the css content hash from cargo-leptos's `hash.txt` and emits
/// `/pkg/hepta.<hash>.css`. Plain `leptos_meta::Stylesheet` can't do that and
/// would 404 against the hashed filename under the `hash-files` build.
pub fn shell(options: LeptosOptions) -> impl IntoView {
    view! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <meta charset="utf-8"/>
                <meta name="viewport" content="width=device-width, initial-scale=1"/>
                // Apply the color scheme before first paint (no flash). Early in
                // <head>, ahead of the stylesheet.
                <script inner_html=THEME_JS></script>
                // Copy-to-clipboard delegate for any `[data-copy]` button.
                <script inner_html=COPY_JS></script>
                // Turnstile loader for the sign-up / reset forms' bot check;
                // loads Cloudflare's script only on a page with a widget.
                <script inner_html=captcha::TURNSTILE_JS></script>
                <AutoReload options=options.clone()/>
                <HashedStylesheet options=options.clone() id="leptos"/>
                <HydrationScripts options/>
                <MetaTags/>
            </head>
            <body>
                <App/>
            </body>
        </html>
    }
}

/// Inline theme bootstrap (plain JS, no wasm — runs pre-hydration and survives
/// it). Two jobs: (1) on load, apply the persisted theme, or the OS preference
/// if none, by toggling a `dark` class on <html> before the body paints (so no
/// flash of the wrong scheme); (2) a document-level click handler so any
/// `[data-theme-toggle]` button flips the class and persists the choice. Using
/// event delegation on `document` means it keeps working regardless of how
/// Leptos hydrates the button.
const THEME_JS: &str = "\
(function(){try{var t=localStorage.getItem('theme');\
var d=t?t==='dark':matchMedia('(prefers-color-scheme: dark)').matches;\
document.documentElement.classList.toggle('dark',d);}catch(e){}})();\
document.addEventListener('click',function(e){\
var b=e.target.closest('[data-theme-toggle]');if(!b)return;\
var d=document.documentElement.classList.toggle('dark');\
try{localStorage.setItem('theme',d?'dark':'light');}catch(e){}});";

/// Inline copy-to-clipboard delegate (plain JS, same rationale as [`THEME_JS`]:
/// event delegation on `document`, so it works regardless of how Leptos hydrates
/// the button). Any `[data-copy]` button writes its `data-copy` value to the
/// clipboard on click and briefly flips its label to confirm. `navigator.clipboard`
/// needs a secure context — https or `localhost` (which covers local dev).
const COPY_JS: &str = "\
document.addEventListener('click',function(e){\
var b=e.target.closest('[data-copy]');if(!b||!navigator.clipboard)return;\
navigator.clipboard.writeText(b.getAttribute('data-copy')).then(function(){\
var o=b.dataset.copyLabel||b.textContent;b.dataset.copyLabel=o;\
b.textContent='Copied!';\
setTimeout(function(){b.textContent=o;},1500);});});";

/// One-line description for SEO and link previews (`<meta name="description">`
/// and the Open Graph / Twitter cards). Kept short — search engines truncate
/// past ~160 characters.
const DESCRIPTION: &str = "Interview and speaking-test prep, designed to be used through an AI agent over MCP — \
     with meaning-based search and a practice mode.";

/// Document metadata: favicon, title, and SEO / link-preview tags (Open Graph +
/// Twitter). `leptos_meta` registers these into context and `<MetaTags/>` (in
/// `shell`) hoists them into `<head>`. The block is `.into_any()`-erased so its
/// deeply-nested view type doesn't lengthen [`App`]'s already-huge monomorphized
/// symbol past the macOS linker's limit — the tags still register regardless of
/// the erased view type. Static for now — a custom preview image (`og:image`)
/// would need an absolute URL and a raster asset.
#[component]
fn SiteMeta() -> impl IntoView {
    view! {
        // Favicon (SVG, scalable) — served from `public/` at a fixed path — and
        // the address-bar tint.
        <Link rel="icon" href="/favicon.svg" type_="image/svg+xml"/>
        <Meta name="theme-color" content="#0284c7"/>
        <Title text="Heptapedal"/>
        <Meta name="description" content=DESCRIPTION/>
        <Meta property="og:type" content="website"/>
        <Meta property="og:site_name" content="Heptapedal"/>
        <Meta property="og:title" content="Heptapedal — interview prep driven by your AI agent"/>
        <Meta property="og:description" content=DESCRIPTION/>
        <Meta name="twitter:card" content="summary"/>
    }
    .into_any()
}

/// Root component: meta context, title, and the router that dispatches to the
/// page components ([`Landing`] / [`Home`], [`Login`], [`Signup`],
/// [`SetPassword`], [`Browse`], [`Practice`], [`Search`], [`Pats`]).
#[component]
pub fn App() -> impl IntoView {
    provide_meta_context();

    // Whether the request is signed in — drives both the client-side auth guard
    // and the header/landing split. The server `gate` only runs on full HTTP
    // loads; once the wasm SPA is live, in-app navigation (Leptos Router
    // intercepting `<a>` clicks) never hits the server, so protected routes would
    // otherwise render their shell for an unauthenticated visitor (the per-user
    // `#[server]` fns still reject, so no data leaks — but the frame shouldn't
    // show). This resource mirrors the gate on the client: `ProtectedRoute`
    // redirects to `/login` when it resolves to "not signed in", and `/` shows
    // the public landing vs the dashboard. Blocking so SSR resolves it before the
    // first paint — no wrong-state flash — and it's reused on hydration.
    let auth = Resource::new_blocking(|| (), |_| async move { session::current_user().await });
    // Two shapes of the same answer, for two kinds of consumer:
    // - `auth_state` keeps the three states `ProtectedRoute` needs — `Some(true)`
    //   allow, `Some(false)` redirect, `None` still loading. The `None` is
    //   load-bearing: while pending it must *wait* (ProtectedRoute shows its
    //   fallback), not redirect, or a signed-in user hitting a protected URL
    //   directly would bounce through `/login`.
    // - `signed_in` is the resolved yes/no, for the header and `/` split below.
    //   Those render inside a `<Transition>`, so "still loading" is handled there
    //   — only the answer matters, and pending never actually renders as `false`.
    let auth_state = move || auth.get().map(|res| matches!(res, Ok(Some(_))));
    let signed_in = move || auth_state() == Some(true);

    view! {
        // Page metadata (the stylesheet <link> is emitted by `HashedStylesheet`
        // in `shell`). In its own component so its tags don't inflate `App`'s
        // (already large) view type — a monomorphized symbol name that grows too
        // long trips the macOS linker.
        <SiteMeta/>

        <Router>
            <Page>
                <header class="mb-8 flex items-center justify-between gap-4">
                    <div class="flex items-center gap-6">
                        <a href="/" class="text-lg font-semibold tracking-tight no-underline">
                            "Heptapedal"
                        </a>
                        // Primary nav — only for signed-in users; the public
                        // auth pages have nothing to navigate to. Read the auth
                        // resource inside a Transition to avoid a hydration
                        // mismatch (same reason as the `/` route below).
                        <Transition>
                            {move || signed_in().then(|| view! {
                                <nav class="flex items-center gap-4">
                                    <NavLink href="/browse">"Browse"</NavLink>
                                    <NavLink href="/practice">"Practice"</NavLink>
                                    <NavLink href="/search">"Search"</NavLink>
                                </nav>
                            })}
                        </Transition>
                    </div>
                    <div class="flex items-center gap-3">
                        <Transition>
                            {move || signed_in().then(|| view! {
                                <NavLink href="/tokens">"Tokens"</NavLink>
                                <form method="post" action="/auth/logout">
                                    <Button attr:r#type="submit">"Log out"</Button>
                                </form>
                            })}
                        </Transition>
                        <Button
                            attr:data-theme-toggle=""
                            attr:title="Toggle dark mode"
                            attr:aria-label="Toggle dark mode"
                        >
                            "◐"
                        </Button>
                    </div>
                </header>
                <main>
                    <Routes fallback=|| "Page not found.".into_view()>
                        // Public routes (also allowed by the server gate).
                        <Route path=StaticSegment("login") view=Login/>
                        <Route path=StaticSegment("signup") view=Signup/>
                        <Route path=StaticSegment("set-password") view=SetPassword/>
                        <Route path=StaticSegment("forgot-password") view=ForgotPassword/>
                        <Route path=StaticSegment("reset-password") view=ResetPassword/>
                        // `/` is public: the landing page for logged-out
                        // visitors, the dashboard once signed in.
                        <Route path=StaticSegment("") view=move || view! {
                            // Read the auth resource inside a Transition — reading
                            // it bare would hydrate-mismatch on the Show markers.
                            <Transition>
                                <Show when=signed_in fallback=|| view! { <Landing/> }>
                                    <Home/>
                                </Show>
                            </Transition>
                        }/>
                        // Protected routes: redirect to /login when not signed in
                        // (guards in-app navigation, which the server gate can't see).
                        <ProtectedRoute path=StaticSegment("browse") view=Browse condition=auth_state redirect_path=|| "/login"/>
                        <ProtectedRoute path=StaticSegment("practice") view=Practice condition=auth_state redirect_path=|| "/login"/>
                        <ProtectedRoute path=StaticSegment("search") view=Search condition=auth_state redirect_path=|| "/login"/>
                        <ProtectedRoute path=StaticSegment("tokens") view=Pats condition=auth_state redirect_path=|| "/login"/>
                        <ProtectedRoute path=StaticSegment("connections") view=Connections condition=auth_state redirect_path=|| "/login"/>
                        // Reached by a full page load (a redirect from the agent
                        // authorization server), so the server gate handles the
                        // signed-out case — with `?next=` back here.
                        <ProtectedRoute
                            path=(StaticSegment("oauth"), StaticSegment("consent"))
                            view=Consent
                            condition=auth_state
                            redirect_path=|| "/login"
                        />
                    </Routes>
                </main>
            </Page>
        </Router>
    }
}
