use leptos::prelude::*;
use leptos_router::hooks::use_query_map;

use crate::captcha::Captcha;
use crate::ui::{Button, CARD, Field, INPUT, MUTED, Notice, NoticeKind};

/// Login page: a plain email/password form that POSTs to the server's
/// `/auth/login` route (which exchanges the credentials for a Supabase session
/// and sets the session cookie). A bare HTML form on purpose — it works without
/// the wasm bundle. `?error=1` (a failed attempt) or `?error=captcha` (the bot
/// check failed) shows an error line. `?next=`
/// (set by the server gate when it redirected here) is passed through as a
/// hidden field; the server only honors a local path. (New
/// accounts are confirmed via the email-first sign-up flow on `/signup` →
/// `/set-password`, not here.)
#[component]
pub fn Login() -> impl IntoView {
    let query = use_query_map();
    let error = move || query.with(|q| q.get("error"));
    let next = move || query.with(|q| q.get("next"));

    view! {
        <div class="mx-auto max-w-sm">
            <h1>"Sign in"</h1>
            {move || {
                error().map(|e| view! {
                    <Notice kind=NoticeKind::Error class="mt-4">
                        {if e == "captcha" {
                            "We couldn't confirm you're not a bot. Please try again."
                        } else {
                            "Invalid email or password."
                        }}
                    </Notice>
                })
            }}
            <form method="post" action="/auth/login" class=format!("{CARD} mt-4 space-y-3")>
                {move || next().map(|next| view! { <input type="hidden" name="next" value=next/> })}
                <Field label="Email">
                    <input class=INPUT type="email" name="email" autocomplete="email" required/>
                </Field>
                <Field label="Password">
                    <input
                        class=INPUT
                        type="password"
                        name="password"
                        autocomplete="current-password"
                        required
                    />
                </Field>
                <Captcha/>
                <Button primary=true attr:r#type="submit" class="w-full justify-center">
                    "Sign in"
                </Button>
            </form>
            <p class=format!("{MUTED} mt-4")>
                <a href="/forgot-password">"Forgot your password?"</a>
            </p>
            <p class=format!("{MUTED} mt-1")>"No account yet? " <a href="/signup">"Create one"</a></p>
        </div>
    }
}
