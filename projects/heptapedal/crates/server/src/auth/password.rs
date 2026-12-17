//! Email/password login method (sign in + sign up + password reset).
//!
//! Acquisition only, via GoTrue. [`login`] (password grant) exchanges
//! credentials for a Supabase session, provisions our `users` row, then hands
//! off to the shared [`session`] layer (set the cookie). Everything after the
//! cookie is method-agnostic ([`establish_session`]).
//!
//! Sign up is **email-first** (proof of email ownership before a password
//! exists — issue #35). [`signup`] takes an email only and calls GoTrue `/otp`
//! with `create_user: true`; for a new address GoTrue provisions the user and
//! emails a **signup confirmation** link (no session is returned). The link
//! lands on `/set-password` carrying a single-use `token_hash`, whose form POSTs
//! to [`signup_complete`]: verify the `token_hash` (`/verify`, `type=signup`) →
//! set the chosen password (`PUT /user`) → logged in. Password login then serves
//! return visits.
//!
//! Password reset is the same email-ownership-proof shape ([`recover`] emails a
//! link, [`reset`] completes it) with `type=recovery`. Signup-completion and
//! reset therefore share the verify→set-password machinery
//! ([`verify_and_set_password`]) and the session tail ([`establish_session`]) —
//! they differ only in the GoTrue verify `type` and where a failure redirects.

use axum::{
    Form,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Redirect, Response},
};
use axum_extra::extract::cookie::CookieJar;
use serde::Deserialize;
use time::Duration;

use crate::auth::{AuthState, session};

#[derive(Deserialize)]
pub struct LoginForm {
    email: String,
    password: String,
    /// Where to go after signing in (the page the gate redirected from); only a
    /// local path is honored (see [`super::safe_next`]).
    #[serde(default)]
    next: Option<String>,
    /// The Turnstile widget's token (absent when bot protection is off).
    #[serde(rename = "cf-turnstile-response", default)]
    captcha_token: String,
}

/// GoTrue password-grant / verify response (subset).
#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    expires_in: i64,
    user: GoTrueUser,
}

#[derive(Deserialize)]
struct GoTrueUser {
    id: uuid::Uuid,
    email: String,
}

/// `POST /auth/login` — exchange the form credentials for a Supabase session,
/// then go to `next` (or `/`). A failure keeps `next` for the retry.
///
/// Behind the same Turnstile check as sign up / reset, to keep credential-
/// stuffing bots off GoTrue's password grant; a failed check never reaches
/// GoTrue and shows `/login?error=captcha`.
pub async fn login(
    State(state): State<AuthState>,
    jar: CookieJar,
    Form(form): Form<LoginForm>,
) -> impl IntoResponse {
    let next = form.next.as_deref().and_then(super::safe_next);
    if let Err(e) = check_captcha(&state, &form.captcha_token).await {
        tracing::warn!("login blocked by captcha: {e:#}");
        return (jar, Redirect::to(&login_retry("captcha", next))).into_response();
    }
    match exchange(&state, &form).await {
        Ok(token) => establish_session(&state, jar, token, next.unwrap_or("/")).await,
        Err(e) => {
            tracing::warn!("login failed: {e:#}");
            (jar, Redirect::to(&login_retry("1", next))).into_response()
        }
    }
}

/// `/login?error=<error>`, keeping `next` so the retry still lands there.
fn login_retry(error: &str, next: Option<&str>) -> String {
    match next {
        Some(next) => {
            let next: String = url::form_urlencoded::byte_serialize(next.as_bytes()).collect();
            format!("/login?error={error}&next={next}")
        }
        None => format!("/login?error={error}"),
    }
}

#[derive(Deserialize)]
pub struct SignupForm {
    email: String,
    /// The Turnstile widget's token (absent when bot protection is off).
    #[serde(rename = "cf-turnstile-response", default)]
    captcha_token: String,
}

/// Run the Turnstile check when bot protection is on (see [`crate::auth::captcha`]). Called
/// before anything that makes GoTrue send an email.
async fn check_captcha(state: &AuthState, token: &str) -> anyhow::Result<()> {
    match &state.config.captcha {
        Some(captcha) => captcha.verify(&state.http, token).await,
        None => Ok(()),
    }
}

/// `POST /auth/signup` — start email-first sign up (issue #35).
///
/// Collects an email only: GoTrue `/otp` (`create_user: true`) provisions an
/// unconfirmed user and emails a signup-confirmation link — no password yet, no
/// session here — and any existing session cookie is cleared, so submitting a
/// sign up never leaves you logged in as a prior account. Always redirects to
/// `/signup?sent=1` regardless of whether the address was already registered (an
/// existing user just gets a login link), so there's no account-existence
/// oracle; a genuine failure (rate limit, malformed email) is logged and shown
/// as `/signup?error=1`. A failed bot check sends no email and shows
/// `/signup?error=captcha`. The link completes at [`signup_complete`].
pub async fn signup(
    State(state): State<AuthState>,
    jar: CookieJar,
    Form(form): Form<SignupForm>,
) -> impl IntoResponse {
    // Starting a sign up is an explicit "create a new account" action, so never
    // leave the visitor authenticated as a prior session (e.g. a stale login
    // cookie from earlier). Cleared up front so the *only* way to become logged
    // in is to complete confirmation + set-password ([`signup_complete`]).
    let jar = session::clear_session(jar, state.config.cookie_secure);
    if let Err(e) = check_captcha(&state, &form.captcha_token).await {
        tracing::warn!("signup blocked by captcha: {e:#}");
        return (jar, Redirect::to("/signup?error=captcha")).into_response();
    }
    match request_signup_otp(&state, &form).await {
        Ok(()) => (jar, Redirect::to("/signup?sent=1")).into_response(),
        Err(e) => {
            tracing::warn!("signup failed: {e:#}");
            (jar, Redirect::to("/signup?error=1")).into_response()
        }
    }
}

async fn request_signup_otp(state: &AuthState, form: &SignupForm) -> anyhow::Result<()> {
    let url = format!("{}/auth/v1/otp", state.config.supabase_url);
    let mut req = state
        .http
        .post(url)
        .header("apikey", &state.config.publishable_key)
        // `create_user: true` = sign this address up if it's new — GoTrue then
        // emails a signup-confirmation link (verified as type=signup at
        // /auth/signup-complete). No password grant here, and no existence oracle
        // (an already-registered address gets an email too, not an error).
        .json(&serde_json::json!({ "email": form.email, "create_user": true }));
    // Point the confirmation link at this app's origin when configured (local /
    // Kind); unset in production, where GoTrue falls back to the Site URL. We
    // send the origin only — the email template adds the /set-password path.
    // reqwest percent-encodes the value.
    if let Some(base) = &state.config.email_redirect_base {
        req = req.query(&[("redirect_to", base)]);
    }
    let resp = req.send().await?;
    let status = resp.status();
    if !status.is_success() {
        // GoTrue puts the reason (rate limit, invalid email, …) in the body;
        // capture it for the log even though the user just sees ?error=1.
        let body = resp.text().await.unwrap_or_default();
        anyhow::bail!("GoTrue otp endpoint returned {status}: {body}");
    }
    Ok(())
}

/// The new-password form shared by signup-completion and password reset — a
/// single-use `token_hash` (hidden field from the emailed link) plus the chosen
/// password. Which flow it is, and thus the GoTrue verify `type`, is fixed by
/// the route ([`signup_complete`] / [`reset`]), never trusted from the client.
#[derive(Deserialize)]
pub struct SetPasswordForm {
    token_hash: String,
    password: String,
}

/// `POST /auth/signup-complete` — finish email-first sign up.
///
/// Verifies the confirmation `token_hash` (`type=signup`) — which proves email
/// ownership and confirms the account — then sets the chosen password and logs
/// the user in (the same tail as [`login`], via [`establish_session`]). The
/// `token_hash` is single-use, so any failure can't be retried: send the user
/// back to request a fresh link via `/set-password?error=1`.
///
/// The type is `signup` (not `magiclink`): GoTrue's `/otp` with
/// `create_user: true` provisions a brand-new user by sending the **signup
/// confirmation** email, whose token verifies as `type=signup`. (`magiclink`
/// would be right for an OTP link to an *already-existing* user — not our path.)
///
/// The chosen password is checked against our own policy *before* the verify
/// (see [`password_meets_policy`]) so a too-weak password bounces back to the
/// form with the still-unspent link, instead of spending the single-use
/// `token_hash` on verify and only then hitting GoTrue's password rejection.
pub async fn signup_complete(
    State(state): State<AuthState>,
    jar: CookieJar,
    Form(form): Form<SetPasswordForm>,
) -> impl IntoResponse {
    if !password_meets_policy(&form.password) {
        return (jar, retry_weak("/set-password", &form.token_hash)).into_response();
    }
    match verify_and_set_password(&state, "signup", &form.token_hash, &form.password).await {
        Ok(token) => establish_session(&state, jar, token, "/").await,
        // Reachable only if the app policy has drifted below Supabase's (the
        // pre-check would otherwise have caught it) — the token is spent by now,
        // so show the requirements on a fresh-link path, not "invalid link".
        Err(SetPasswordError::WeakPassword) => {
            tracing::warn!("signup completion rejected: password failed GoTrue policy post-verify");
            (jar, Redirect::to("/set-password?weak=1")).into_response()
        }
        Err(SetPasswordError::Other(e)) => {
            tracing::warn!("signup completion failed: {e:#}");
            (jar, Redirect::to("/set-password?error=1")).into_response()
        }
    }
}

#[derive(Deserialize)]
pub struct RecoverForm {
    email: String,
    /// The Turnstile widget's token (absent when bot protection is off).
    #[serde(rename = "cf-turnstile-response", default)]
    captcha_token: String,
}

/// `POST /auth/recover` — ask Supabase to email a password-reset link.
///
/// Always redirects to `/forgot-password?sent=1` regardless of whether the
/// address is registered: branching on that would leak account existence. The
/// GoTrue failure reason (if any) is only logged. The reset link GoTrue emails
/// lands on our `/reset-password` page carrying a single-use `token_hash` (see
/// [`reset`]); shaping that link is a Supabase email-template setting, not
/// something we pass here.
///
/// A failed bot check sends no email and shows `/forgot-password?error=captcha`
/// instead; that says nothing about the address, so it's no oracle either.
pub async fn recover(
    State(state): State<AuthState>,
    jar: CookieJar,
    Form(form): Form<RecoverForm>,
) -> impl IntoResponse {
    if let Err(e) = check_captcha(&state, &form.captcha_token).await {
        tracing::warn!("recover blocked by captcha: {e:#}");
        return (jar, Redirect::to("/forgot-password?error=captcha")).into_response();
    }
    if let Err(e) = request_recover(&state, &form).await {
        tracing::warn!("recover request failed: {e:#}");
    }
    // Neutral outcome either way — no account-existence oracle.
    (jar, Redirect::to("/forgot-password?sent=1")).into_response()
}

async fn request_recover(state: &AuthState, form: &RecoverForm) -> anyhow::Result<()> {
    let url = format!("{}/auth/v1/recover", state.config.supabase_url);
    let mut req = state
        .http
        .post(url)
        .header("apikey", &state.config.publishable_key)
        .json(&serde_json::json!({ "email": form.email }));
    // Origin only (the template adds /reset-password); see request_signup_otp.
    if let Some(base) = &state.config.email_redirect_base {
        req = req.query(&[("redirect_to", base)]);
    }
    let resp = req.send().await?;
    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        anyhow::bail!("GoTrue recover endpoint returned {status}: {body}");
    }
    Ok(())
}

/// `POST /auth/reset` — complete a password reset.
///
/// The form carries the single-use `token_hash` from the recovery email (a
/// hidden field on `/reset-password`) plus the new password. Verifies it with
/// `type=recovery` and sets the new password, then logs the user in (same tail
/// as [`login`]). On failure the `token_hash` is single-use and already spent
/// (or expired), so it can't be retried: send the user back to request a fresh
/// link via `/reset-password?error=1`.
pub async fn reset(
    State(state): State<AuthState>,
    jar: CookieJar,
    Form(form): Form<SetPasswordForm>,
) -> impl IntoResponse {
    if !password_meets_policy(&form.password) {
        return (jar, retry_weak("/reset-password", &form.token_hash)).into_response();
    }
    match verify_and_set_password(&state, "recovery", &form.token_hash, &form.password).await {
        Ok(token) => establish_session(&state, jar, token, "/").await,
        // See [`signup_complete`]: post-verify weak_password means the token is
        // already spent, so route to the requirements copy + a fresh-link path.
        Err(SetPasswordError::WeakPassword) => {
            tracing::warn!("password reset rejected: password failed GoTrue policy post-verify");
            (jar, Redirect::to("/reset-password?weak=1")).into_response()
        }
        Err(SetPasswordError::Other(e)) => {
            tracing::warn!("password reset failed: {e:#}");
            (jar, Redirect::to("/reset-password?error=1")).into_response()
        }
    }
}

/// Our own password policy, enforced *before* the single-use `token_hash` is
/// spent on GoTrue `/verify` (see [`signup_complete`] / [`reset`]).
///
/// This must stay **at least as strict as** the Supabase project's password
/// policy: verify consumes the token, so if a password we let through were then
/// rejected by GoTrue's `PUT /user` (`422 weak_password`) the user would be
/// stranded on a spent link. Checking here first lets a too-weak password bounce
/// back to the form with the link still valid. Requirements (keep in sync with
/// the Supabase Auth settings): ≥ 8 chars, with a lower-case letter, an
/// upper-case letter, and a digit. (No symbol requirement — browser-suggested
/// passwords rarely include one; the Supabase policy is set to match.)
fn password_meets_policy(password: &str) -> bool {
    password.chars().count() >= 8
        && password.chars().any(|c| c.is_ascii_lowercase())
        && password.chars().any(|c| c.is_ascii_uppercase())
        && password.chars().any(|c| c.is_ascii_digit())
}

/// Redirect for a password that failed [`password_meets_policy`] *before* verify
/// ran, so the token is untouched: bounce back to `page` keeping the (Supabase
/// hex) `token_hash` so the same link can be retried with a compliant password,
/// flagged `weak=1` for the requirements notice. A malformed `token_hash` isn't
/// a real link — fall back to the invalid/expired path.
fn retry_weak(page: &str, token_hash: &str) -> Redirect {
    if !token_hash.is_empty() && token_hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        Redirect::to(&format!("{page}?token_hash={token_hash}&weak=1"))
    } else {
        Redirect::to(&format!("{page}?error=1"))
    }
}

/// Failure of [`verify_and_set_password`], split so the caller can tell a
/// GoTrue password rejection (show the requirements) from everything else (a
/// spent / expired / invalid link, or transport — "this link is invalid").
enum SetPasswordError {
    /// `PUT /user` returned `422 weak_password`. The pre-check should make this
    /// unreachable; kept for honesty if the app policy ever drifts below
    /// Supabase's.
    WeakPassword,
    Other(anyhow::Error),
}

/// Exchange a single-use `token_hash` for a session (GoTrue `/verify` with the
/// given `verify_type`) and set the account password on it (`PUT /user`). The
/// shared core of signup-completion (`type=signup`) and password reset
/// (`type=recovery`): both are "prove email ownership, then set a password".
async fn verify_and_set_password(
    state: &AuthState,
    verify_type: &str,
    token_hash: &str,
    password: &str,
) -> Result<TokenResponse, SetPasswordError> {
    // 1. Exchange the single-use token_hash for a session. A failure here is a
    //    spent / expired / invalid link (or transport) — never weak-password.
    let verify_url = format!("{}/auth/v1/verify", state.config.supabase_url);
    let resp = state
        .http
        .post(verify_url)
        .header("apikey", &state.config.publishable_key)
        .json(&serde_json::json!({ "type": verify_type, "token_hash": token_hash }))
        .send()
        .await
        .map_err(|e| SetPasswordError::Other(e.into()))?;
    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(SetPasswordError::Other(anyhow::anyhow!(
            "GoTrue verify endpoint returned {status}: {body}"
        )));
    }
    let token = resp
        .json::<TokenResponse>()
        .await
        .map_err(|e| SetPasswordError::Other(e.into()))?;

    // 2. Set the password on that freshly proven session.
    let user_url = format!("{}/auth/v1/user", state.config.supabase_url);
    let resp = state
        .http
        .put(user_url)
        .header("apikey", &state.config.publishable_key)
        .bearer_auth(&token.access_token)
        .json(&serde_json::json!({ "password": password }))
        .send()
        .await
        .map_err(|e| SetPasswordError::Other(e.into()))?;
    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        // GoTrue rejects a policy-violating password with 422 weak_password.
        if status == StatusCode::UNPROCESSABLE_ENTITY && body.contains("weak_password") {
            return Err(SetPasswordError::WeakPassword);
        }
        return Err(SetPasswordError::Other(anyhow::anyhow!(
            "GoTrue user-update endpoint returned {status}: {body}"
        )));
    }
    Ok(token)
}

async fn exchange(state: &AuthState, form: &LoginForm) -> anyhow::Result<TokenResponse> {
    let url = format!(
        "{}/auth/v1/token?grant_type=password",
        state.config.supabase_url
    );
    let resp = state
        .http
        .post(url)
        .header("apikey", &state.config.publishable_key)
        .json(&serde_json::json!({ "email": form.email, "password": form.password }))
        .send()
        .await?;
    let status = resp.status();
    if !status.is_success() {
        anyhow::bail!("GoTrue token endpoint returned {status}");
    }
    Ok(resp.json::<TokenResponse>().await?)
}

/// The method-agnostic tail once a Supabase session is in hand (from any
/// acquisition path — login, signup-completion, reset): provision/refresh the
/// `users` row (`users.id` is the Supabase UUID) and set the session cookie,
/// landing on `/`. On a provisioning failure, bail to `/login?error=1`.
async fn establish_session(
    state: &AuthState,
    jar: CookieJar,
    token: TokenResponse,
    to: &str,
) -> Response {
    if let Err(e) =
        hepta_core::user::ensure_user(&state.pool, token.user.id, &token.user.email).await
    {
        tracing::error!("ensure_user failed: {e:#}");
        return (jar, Redirect::to("/login?error=1")).into_response();
    }
    let jar = session::set_session(
        jar,
        token.access_token,
        Duration::seconds(token.expires_in),
        state.config.cookie_secure,
    );
    (jar, Redirect::to(to)).into_response()
}

/// `POST /auth/logout` — clear the session cookie.
pub async fn logout(State(state): State<AuthState>, jar: CookieJar) -> impl IntoResponse {
    let jar = session::clear_session(jar, state.config.cookie_secure);
    (jar, Redirect::to("/login")).into_response()
}
