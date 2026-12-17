//! Bot protection for the public auth forms: sign up, password reset, login.
//!
//! The first two matter most. Every submit of `/auth/signup` or `/auth/recover` makes Supabase send an
//! email through our SMTP provider, so a bot that posts random addresses burns
//! the provider's quota (and mails strangers). Supabase's per-IP rate limits
//! don't help here: GoTrue only ever sees *this server's* IP.
//!
//! The check is a Cloudflare **Turnstile** challenge. The widget on the form
//! (see `hepta_app::captcha`) puts a single-use token in the
//! `cf-turnstile-response` field; we verify it with Cloudflare's `siteverify`
//! before calling GoTrue. Login gets the same check, to keep credential-stuffing
//! bots off GoTrue's password grant.
//!
//! Optional: with neither `TURNSTILE_SITE_KEY` nor `TURNSTILE_SECRET_KEY` set
//! there is no widget and no check (local dev). Setting only one is a startup
//! error, so a half-configured deployment can't silently run unprotected.

use anyhow::{Context, bail};
use serde::Deserialize;

const SITEVERIFY_URL: &str = "https://challenges.cloudflare.com/turnstile/v0/siteverify";

/// Turnstile keys. The site key is public (rendered into the page); the secret
/// key only ever goes to `siteverify`.
#[derive(Clone)]
pub struct Captcha {
    pub site_key: String,
    secret_key: String,
}

impl Captcha {
    /// `Some` when both keys are set, `None` when neither is; an error otherwise.
    pub fn from_env() -> anyhow::Result<Option<Self>> {
        let var = |name| std::env::var(name).ok().filter(|v: &String| !v.is_empty());
        match (var("TURNSTILE_SITE_KEY"), var("TURNSTILE_SECRET_KEY")) {
            (Some(site_key), Some(secret_key)) => Ok(Some(Self {
                site_key,
                secret_key,
            })),
            (None, None) => Ok(None),
            _ => bail!("set both TURNSTILE_SITE_KEY and TURNSTILE_SECRET_KEY, or neither"),
        }
    }

    /// Check a widget token with Cloudflare. Fails closed: a missing token, a
    /// rejected one, or Cloudflare being unreachable are all errors.
    pub async fn verify(&self, http: &reqwest::Client, token: &str) -> anyhow::Result<()> {
        if token.is_empty() {
            bail!("no captcha token in the form");
        }
        let resp: SiteVerify = http
            .post(SITEVERIFY_URL)
            .form(&[("secret", self.secret_key.as_str()), ("response", token)])
            .send()
            .await
            .context("siteverify request failed")?
            .error_for_status()
            .context("siteverify returned an error status")?
            .json()
            .await
            .context("siteverify returned an unexpected body")?;
        if !resp.success {
            bail!("captcha rejected: {:?}", resp.error_codes);
        }
        Ok(())
    }
}

#[derive(Deserialize)]
struct SiteVerify {
    success: bool,
    #[serde(rename = "error-codes", default)]
    error_codes: Vec<String>,
}
