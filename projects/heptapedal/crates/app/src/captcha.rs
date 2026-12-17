//! The Cloudflare Turnstile widget for the public auth forms (sign up, password
//! reset, login). The server checks the token it produces; see the server's
//! `auth::captcha` module.
//!
//! [`Captcha`] renders only a placeholder `<div class="cf-turnstile">`, and only
//! when bot protection is configured. The inline `TURNSTILE_JS` loader in
//! [`crate::shell`] loads Cloudflare's script the first time such a div shows up
//! and renders the widget into it, so pages without a form never load it.

use leptos::prelude::*;

/// The Turnstile **site key** (public), provided into Leptos context by the
/// server when bot protection is on; absent otherwise. (Not `CaptchaSiteKey`:
/// the `#[server]` macro takes that name for [`captcha_site_key`].)
#[cfg(feature = "ssr")]
#[derive(Clone)]
pub struct TurnstileSiteKey(pub String);

/// The site key, or `None` when bot protection is off.
#[server]
pub async fn captcha_site_key() -> Result<Option<String>, ServerFnError> {
    Ok(use_context::<TurnstileSiteKey>().map(|k| k.0))
}

/// The widget placeholder; put it inside the `<form>`. Turnstile adds a hidden
/// `cf-turnstile-response` input to it, which the form then submits. The form's
/// submit button stays disabled until the check passes (see [`TURNSTILE_JS`]).
#[component]
pub fn Captcha() -> impl IntoView {
    // Blocking, so the server renders the div before sending the page: the
    // form then works without the wasm bundle, like the rest of the auth pages.
    let key = Resource::new_blocking(|| (), |_| captcha_site_key());
    view! {
        <Suspense>
            {move || {
                key.get().and_then(Result::ok).flatten().map(|k| view! {
                    <div class="cf-turnstile flex justify-center py-2" data-sitekey=k></div>
                })
            }}
        </Suspense>
    }
}

/// Loader for Turnstile (plain JS, like `THEME_JS`, so it works before
/// hydration and across client-side navigation). A `MutationObserver` watches
/// for `.cf-turnstile` divs not yet rendered (marked with `data-tsr` once they
/// are). Each one disables its form's submit button right away; the first one
/// injects Cloudflare's script in explicit-render mode, whose `onload` (and
/// every later div) renders each widget. The widget's callbacks then enable the
/// button when the check passes and disable it again if the token expires or
/// the check errors, so the form can't be sent without a token.
pub(crate) const TURNSTILE_JS: &str = "\
(function(){var l=0,q='.cf-turnstile:not([data-tsr])';\
function b(e,on){var f=e.closest('form'),x=f&&f.querySelector('[type=submit]');\
if(x)x.disabled=!on;}\
function r(){if(!window.turnstile)return;\
document.querySelectorAll(q).forEach(function(e){e.setAttribute('data-tsr','');\
turnstile.render(e,{sitekey:e.dataset.sitekey,\
callback:function(){b(e,1);},\
'expired-callback':function(){b(e,0);},\
'error-callback':function(){b(e,0);}});});}\
window.heptaTurnstile=r;\
function s(){var n=document.querySelectorAll(q);if(!n.length)return;\
n.forEach(function(e){b(e,0);});\
if(!l){l=1;var t=document.createElement('script');\
t.src='https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit&onload=heptaTurnstile';\
t.async=true;document.head.appendChild(t);}else r();}\
new MutationObserver(s).observe(document.documentElement,{childList:true,subtree:true});})();";
