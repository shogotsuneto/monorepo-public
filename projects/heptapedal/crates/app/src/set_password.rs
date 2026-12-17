use leptos::prelude::*;
use leptos_router::hooks::use_query_map;

use crate::ui::{Button, CARD, Field, INPUT, MUTED, Notice, NoticeKind};

/// Set-password page: the destination of the confirmation link in the sign-up
/// email (issue #35), reached as `/set-password?token_hash=…&type=signup`. It
/// shows a choose-password form that POSTs to the server's `/auth/signup-complete`
/// route, carrying the single-use `token_hash` as a hidden field (the server
/// verifies it — confirming the account — and sets the password). Like
/// [`crate::login`], a bare HTML form so it works without the wasm bundle.
///
/// This is the sign-up twin of [`crate::reset_password`]: same "verify a
/// token_hash, set a password, log in" machinery, different copy and verify
/// `type`. Query flags from the server:
/// - `?error=1` — a spent / expired / invalid link; can't be retried, so we show
///   the error and a way to request a fresh link.
/// - `?token_hash=…&weak=1` — the chosen password failed the policy *before* the
///   link was spent (the server pre-checks so the token survives), so we re-show
///   the form (link still valid) with a notice to pick a compliant password.
/// - `?weak=1` alone — a weak password rejected *after* the link was spent (only
///   if the app policy drifts below Supabase's); show the requirements + a
///   fresh-link path.
/// With neither a `token_hash` nor a flag, the page was opened directly rather
/// than from the email link — point the user back.
#[component]
pub fn SetPassword() -> impl IntoView {
    let query = use_query_map();
    let has_error = move || query.with(|q| q.get("error").is_some());
    let has_weak = move || query.with(|q| q.get("weak").is_some());
    let token_hash = move || query.with(|q| q.get("token_hash").map(|s| s.to_string()));

    view! {
        <div class="mx-auto max-w-sm">
            <h1>"Choose your password"</h1>
            {move || {
                if has_error() {
                    view! {
                        <Notice kind=NoticeKind::Error class="mt-4">
                            "This link is invalid or has expired. "
                            <a href="/signup">"Request a new one"</a> "."
                        </Notice>
                    }
                    .into_any()
                } else if let Some(token) = token_hash() {
                    let weak_notice = has_weak()
                        .then(|| {
                            view! {
                                <Notice kind=NoticeKind::Error class="mt-4">
                                    "That password didn’t meet the requirements below — please choose another."
                                </Notice>
                            }
                        });
                    view! {
                        {weak_notice}
                        <p class=format!("{MUTED} mt-1")>
                            "Your email is confirmed — set a password to finish creating your account."
                        </p>
                        <form
                            method="post"
                            action="/auth/signup-complete"
                            class=format!("{CARD} mt-4 space-y-3")
                        >
                            <input type="hidden" name="token_hash" value=token/>
                            <Field label="Password">
                                // `new-password` prompts the browser to offer a
                                // generated strong password (and to save it).
                                <input
                                    class=INPUT
                                    type="password"
                                    name="password"
                                    autocomplete="new-password"
                                    required
                                    minlength="8"
                                />
                                <span class=format!("{MUTED} mt-1 block")>
                                    "At least 8 characters, with lower- and upper-case letters and a digit."
                                </span>
                            </Field>
                            <Button primary=true attr:r#type="submit" class="w-full justify-center">
                                "Create account"
                            </Button>
                        </form>
                    }
                    .into_any()
                } else if has_weak() {
                    view! {
                        <Notice kind=NoticeKind::Error class="mt-4">
                            "That password didn’t meet the requirements, and this link has now been used. "
                            <a href="/signup">"Request a new one"</a> "."
                        </Notice>
                    }
                    .into_any()
                } else {
                    view! {
                        <Notice kind=NoticeKind::Error class="mt-4">
                            "Open this page from the link in your sign-up email. "
                            <a href="/signup">"Start sign up"</a> "."
                        </Notice>
                    }
                    .into_any()
                }
            }}
        </div>
    }
}
