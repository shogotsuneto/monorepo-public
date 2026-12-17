use leptos::prelude::*;
use leptos_router::hooks::use_query_map;

use crate::captcha::Captcha;
use crate::ui::{Button, CARD, Field, INPUT, MUTED, Notice, NoticeKind};

/// Forgot-password page: a plain email form that POSTs to the server's
/// `/auth/recover` route (which asks Supabase to email a reset link). Like
/// [`crate::login`], a bare HTML form so it works without the wasm bundle.
/// After submitting, the server always redirects back with `?sent=1` — whether
/// or not the address is registered (not leaking account existence) — which
/// shows a neutral "check your email" notice; `?error=captcha` means the bot
/// check failed and nothing was sent.
#[component]
pub fn ForgotPassword() -> impl IntoView {
    let query = use_query_map();
    let sent = move || query.with(|q| q.get("sent").is_some());
    let captcha_failed = move || query.with(|q| q.get("error").as_deref() == Some("captcha"));

    view! {
        <div class="mx-auto max-w-sm">
            <h1>"Reset your password"</h1>
            {move || {
                sent().then(|| view! {
                    <Notice kind=NoticeKind::Ok class="mt-4">
                        "If that email has an account, a password-reset link is on its way. \
                         Check your inbox."
                    </Notice>
                })
            }}
            {move || {
                captcha_failed().then(|| view! {
                    <Notice kind=NoticeKind::Error class="mt-4">
                        "We couldn't confirm you're not a bot. Please try again."
                    </Notice>
                })
            }}
            <form method="post" action="/auth/recover" class=format!("{CARD} mt-4 space-y-3")>
                <Field label="Email">
                    <input class=INPUT type="email" name="email" autocomplete="email" required/>
                </Field>
                <Captcha/>
                <Button primary=true attr:r#type="submit" class="w-full justify-center">
                    "Send reset link"
                </Button>
            </form>
            <p class=format!("{MUTED} mt-4")>"Remembered it? " <a href="/login">"Sign in"</a></p>
        </div>
    }
}
