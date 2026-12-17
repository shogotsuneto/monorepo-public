use leptos::prelude::*;
use leptos_router::hooks::use_query_map;

use crate::captcha::Captcha;
use crate::ui::{Button, CARD, Field, INPUT, MUTED, Notice, NoticeKind};

/// Sign-up page: **email-first** (issue #35). A bare email-only form POSTs to
/// the server's `/auth/signup` route, which asks Supabase to email a magic link
/// (no password yet). Like [`crate::login`], a plain HTML form so it works
/// without the wasm bundle.
///
/// Query states: `?sent=1` (the link was emailed — shown whether or not the
/// address was already registered, so there's no account-existence oracle)
/// replaces the form with a "check your email" notice; `?error=1` (the request
/// genuinely failed) or `?error=captcha` (the bot check failed) shows an error
/// above the form. The emailed link lands on
/// [`crate::set_password`], where the account is confirmed and a password chosen.
#[component]
pub fn Signup() -> impl IntoView {
    let query = use_query_map();
    let error = move || query.with(|q| q.get("error"));
    let sent = move || query.with(|q| q.get("sent").is_some());

    view! {
        <div class="mx-auto max-w-sm">
            <h1>"Create your account"</h1>
            {move || {
                if sent() {
                    view! {
                        <Notice kind=NoticeKind::Ok class="mt-4">
                            <p><strong>"Check your email."</strong></p>
                            <p class="mt-1">
                                "We sent you a link to finish creating your account. Open it to \
                                 confirm your address and set a password."
                            </p>
                        </Notice>
                    }
                    .into_any()
                } else {
                    view! {
                        {move || {
                            error().map(|e| view! {
                                <Notice kind=NoticeKind::Error class="mt-4">
                                    {if e == "captcha" {
                                        "We couldn't confirm you're not a bot. Please try again."
                                    } else {
                                        "Could not send the email. Please check the address and try again."
                                    }}
                                </Notice>
                            })
                        }}
                        <form method="post" action="/auth/signup" class=format!("{CARD} mt-4 space-y-3")>
                            <Field label="Email">
                                <input class=INPUT type="email" name="email" autocomplete="email" required/>
                            </Field>
                            <span class=format!("{MUTED} block")>
                                "We'll email you a link to confirm your address; you'll pick a \
                                 password on the next step."
                            </span>
                            <Captcha/>
                            <Button primary=true attr:r#type="submit" class="w-full justify-center">
                                "Send confirmation link"
                            </Button>
                        </form>
                        <p class=format!("{MUTED} mt-4")>
                            "Already have an account? " <a href="/login">"Sign in"</a>
                        </p>
                    }
                    .into_any()
                }
            }}
        </div>
    }
}
