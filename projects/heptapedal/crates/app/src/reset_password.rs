use leptos::prelude::*;
use leptos_router::hooks::use_query_map;

use crate::ui::{Button, CARD, Field, INPUT, MUTED, Notice, NoticeKind};

/// Reset-password page: the destination of the link in the recovery email,
/// reached as `/reset-password?token_hash=…&type=recovery`. It shows a
/// new-password form that POSTs to the server's `/auth/reset` route, carrying
/// the single-use `token_hash` as a hidden field (the server exchanges it for a
/// session and sets the new password). Like [`crate::login`], a bare HTML form
/// so it works without the wasm bundle.
///
/// Query flags from the server (mirrors [`crate::set_password`]):
/// - `?error=1` — a spent / expired / invalid link; can't be retried, so we show
///   the error and a way to request a fresh link.
/// - `?token_hash=…&weak=1` — the new password failed the policy *before* the
///   link was spent (the server pre-checks so the token survives), so we re-show
///   the form (link still valid) with a notice to pick a compliant password.
/// - `?weak=1` alone — a weak password rejected *after* the link was spent (only
///   if the app policy drifts below Supabase's); show the requirements + a
///   fresh-link path.
/// With neither a `token_hash` nor a flag in the query, the page was opened
/// directly rather than from the email link — point the user at the request page.
#[component]
pub fn ResetPassword() -> impl IntoView {
    let query = use_query_map();
    let has_error = move || query.with(|q| q.get("error").is_some());
    let has_weak = move || query.with(|q| q.get("weak").is_some());
    let token_hash = move || query.with(|q| q.get("token_hash").map(|s| s.to_string()));

    view! {
        <div class="mx-auto max-w-sm">
            <h1>"Set a new password"</h1>
            {move || {
                if has_error() {
                    view! {
                        <Notice kind=NoticeKind::Error class="mt-4">
                            "This reset link is invalid or has expired. "
                            <a href="/forgot-password">"Request a new one"</a> "."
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
                        <form
                            method="post"
                            action="/auth/reset"
                            class=format!("{CARD} mt-4 space-y-3")
                        >
                            <input type="hidden" name="token_hash" value=token/>
                            <Field label="New password">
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
                                "Update password"
                            </Button>
                        </form>
                    }
                    .into_any()
                } else if has_weak() {
                    view! {
                        <Notice kind=NoticeKind::Error class="mt-4">
                            "That password didn’t meet the requirements, and this reset link has now been used. "
                            <a href="/forgot-password">"Request a new one"</a> "."
                        </Notice>
                    }
                    .into_any()
                } else {
                    view! {
                        <Notice kind=NoticeKind::Error class="mt-4">
                            "Open this page from the link in your password-reset email. "
                            <a href="/forgot-password">"Request a link"</a> "."
                        </Notice>
                    }
                    .into_any()
                }
            }}
        </div>
    }
}
