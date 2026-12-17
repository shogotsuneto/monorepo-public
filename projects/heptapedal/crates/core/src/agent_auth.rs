//! Client for the agent authorization server's user-facing APIs (issue #84).
//!
//! Two hepta pages act on state that lives on the agent authorization server
//! (`hepta-agent-auth`), server-to-server, authenticating as the user with
//! their Supabase access token ([`SessionToken`]):
//!
//! - `/oauth/consent`, where a user approves or denies an MCP client (ChatGPT)
//!   connecting to their account: [`AgentAuthClient::get`] /
//!   [`AgentAuthClient::decide`];
//! - `/connections`, the user's connected apps: [`AgentAuthClient::grants`] /
//!   [`AgentAuthClient::revoke_grant`].
//!
//! See `docs/agent-oauth.md` for the whole flow.
//!
//! The `authorization_id` is a bearer secret (unguessable, 10-minute, single
//! use): don't log it.

use std::time::Duration;

use anyhow::{Context, bail};
use reqwest::{StatusCode, Url};
use serde::Deserialize;
use uuid::Uuid;

use crate::auth::SessionToken;

const TIMEOUT: Duration = Duration::from_secs(10);

/// A pending authorization request, as the consent page shows it.
#[derive(Debug, Clone, Deserialize)]
pub struct AuthorizationRequest {
    /// The client's CIMD `client_id`: the HTTPS URL of its metadata document.
    /// Its host is who the client really is.
    pub client_id: String,
    /// The name the client's metadata document gives itself. Self-asserted:
    /// show it next to [`client_host`](Self::client_host), never instead of it.
    pub client_name: Option<String>,
    /// Where the browser goes after the decision.
    pub redirect_uri: String,
    /// Canonical order (`read`, `write`, `offline_access`).
    pub scopes: Vec<String>,
}

impl AuthorizationRequest {
    pub fn client_host(&self) -> String {
        host_of(&self.client_id)
    }

    pub fn redirect_host(&self) -> String {
        host_of(&self.redirect_uri)
    }
}

fn host_of(url: &str) -> String {
    Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_string))
        .unwrap_or_else(|| url.to_string())
}

/// A connected app: a grant the user approved, with a live refresh token.
#[derive(Debug, Clone, Deserialize)]
pub struct Grant {
    pub id: Uuid,
    /// As on [`AuthorizationRequest::client_id`].
    pub client_id: String,
    /// Self-asserted, as on [`AuthorizationRequest::client_name`].
    pub client_name: Option<String>,
    /// Space-separated, canonical order.
    pub scope: String,
    /// Unix seconds.
    pub created_at: i64,
    /// The app's last refresh, Unix seconds.
    pub last_used_at: i64,
}

impl Grant {
    pub fn client_host(&self) -> String {
        host_of(&self.client_id)
    }

    /// `created_at` as a UTC date (`2026-10-19`).
    pub fn created_date(&self) -> String {
        utc_date(self.created_at)
    }

    /// `last_used_at` as a UTC date.
    pub fn last_used_date(&self) -> String {
        utc_date(self.last_used_at)
    }
}

fn utc_date(unix_seconds: i64) -> String {
    time::OffsetDateTime::from_unix_timestamp(unix_seconds)
        .map(|t| t.date().to_string())
        .unwrap_or_default()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Approve,
    Deny,
}

pub struct AgentAuthClient {
    http: reqwest::Client,
    base: Url,
}

impl AgentAuthClient {
    /// `base_url` is the agent authorization server's origin (its issuer).
    pub fn new(http: reqwest::Client, base_url: &str) -> anyhow::Result<Self> {
        let base =
            Url::parse(base_url).with_context(|| format!("bad agent-auth URL {base_url:?}"))?;
        Ok(Self { http, base })
    }

    /// The pending request `authorization_id`, or `None` when it doesn't exist,
    /// expired, or was already decided.
    pub async fn get(
        &self,
        authorization_id: &str,
        token: &SessionToken,
    ) -> anyhow::Result<Option<AuthorizationRequest>> {
        let Some(url) = self.url(authorization_id, None) else {
            return Ok(None);
        };
        let resp = self
            .http
            .get(url)
            .bearer_auth(&token.0)
            .timeout(TIMEOUT)
            .send()
            .await?;
        match resp.status() {
            StatusCode::NOT_FOUND => Ok(None),
            s if s.is_success() => Ok(Some(resp.json().await.context("parsing authorization")?)),
            s => bail!("agent-auth GET authorization returned {s}"),
        }
    }

    /// Record the user's decision and return the URL to send the browser to
    /// (the client's redirect URI with `code` or `error`), or `None` when the
    /// request no longer exists. Only ever redirect to what this returns.
    pub async fn decide(
        &self,
        authorization_id: &str,
        token: &SessionToken,
        decision: Decision,
    ) -> anyhow::Result<Option<Url>> {
        let action = match decision {
            Decision::Approve => "approve",
            Decision::Deny => "deny",
        };
        let Some(url) = self.url(authorization_id, Some(action)) else {
            return Ok(None);
        };
        let resp = self
            .http
            .post(url)
            .bearer_auth(&token.0)
            .timeout(TIMEOUT)
            .send()
            .await?;
        match resp.status() {
            StatusCode::NOT_FOUND => return Ok(None),
            s if s.is_success() => {}
            s => bail!("agent-auth {action} returned {s}"),
        }
        #[derive(Deserialize)]
        struct Body {
            redirect_to: String,
        }
        let body: Body = resp.json().await.context("parsing decision response")?;
        let to = Url::parse(&body.redirect_to).context("redirect_to is not a URL")?;
        if !matches!(to.scheme(), "https" | "http") {
            bail!("redirect_to has scheme {:?}", to.scheme());
        }
        Ok(Some(to))
    }

    /// The user's connected apps, most recently used first.
    pub async fn grants(&self, token: &SessionToken) -> anyhow::Result<Vec<Grant>> {
        let resp = self
            .http
            .get(self.grants_url(None))
            .bearer_auth(&token.0)
            .timeout(TIMEOUT)
            .send()
            .await?;
        if !resp.status().is_success() {
            bail!("agent-auth GET grants returned {}", resp.status());
        }
        #[derive(Deserialize)]
        struct Body {
            grants: Vec<Grant>,
        }
        Ok(resp.json::<Body>().await.context("parsing grants")?.grants)
    }

    /// Disconnect one of the user's apps. `false` when it isn't theirs (or is
    /// already gone).
    pub async fn revoke_grant(&self, token: &SessionToken, id: Uuid) -> anyhow::Result<bool> {
        let resp = self
            .http
            .delete(self.grants_url(Some(id)))
            .bearer_auth(&token.0)
            .timeout(TIMEOUT)
            .send()
            .await?;
        match resp.status() {
            StatusCode::NOT_FOUND => Ok(false),
            s if s.is_success() => Ok(true),
            s => bail!("agent-auth DELETE grant returned {s}"),
        }
    }

    /// `{base}/grants[/{id}]`.
    fn grants_url(&self, id: Option<Uuid>) -> Url {
        let mut url = self.base.clone();
        {
            let mut path = url
                .path_segments_mut()
                .expect("an http(s) base URL has path segments");
            path.pop_if_empty().push("grants");
            if let Some(id) = id {
                path.push(&id.to_string());
            }
        }
        url
    }

    /// `{base}/authorizations/{id}[/{action}]`, or `None` for an id that can't
    /// be one (agent-auth ids are 43 base64url characters) — no request needed,
    /// and the id is safe as a path segment.
    fn url(&self, authorization_id: &str, action: Option<&str>) -> Option<Url> {
        if !is_authorization_id(authorization_id) {
            return None;
        }
        let mut url = self.base.clone();
        {
            let mut path = url.path_segments_mut().ok()?;
            path.pop_if_empty()
                .push("authorizations")
                .push(authorization_id);
            if let Some(action) = action {
                path.push(action);
            }
        }
        Some(url)
    }
}

/// Whether `s` has the shape of an agent-auth authorization id.
pub fn is_authorization_id(s: &str) -> bool {
    s.len() == 43
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "Ab-_0123456789abcdefghijklmnopqrstuvwxyzABC";

    #[test]
    fn builds_urls_and_refuses_malformed_ids() {
        let c =
            AgentAuthClient::new(reqwest::Client::new(), "https://agent-auth.example.com").unwrap();
        assert_eq!(
            c.url(ID, None).unwrap().as_str(),
            format!("https://agent-auth.example.com/authorizations/{ID}")
        );
        assert_eq!(
            c.url(ID, Some("approve")).unwrap().as_str(),
            format!("https://agent-auth.example.com/authorizations/{ID}/approve")
        );
        for bad in ["", "short", &format!("{}/", &ID[..42]), &format!("{ID}x")] {
            assert!(c.url(bad, None).is_none(), "{bad:?}");
        }
        let id = Uuid::nil();
        assert_eq!(
            c.grants_url(None).as_str(),
            "https://agent-auth.example.com/grants"
        );
        assert_eq!(
            c.grants_url(Some(id)).as_str(),
            format!("https://agent-auth.example.com/grants/{id}")
        );
    }

    #[test]
    fn hosts_for_display() {
        let r = AuthorizationRequest {
            client_id: "https://chatgpt.com/oauth/client.json".into(),
            client_name: Some("ChatGPT".into()),
            redirect_uri: "https://chatgpt.com/connector/oauth/cb".into(),
            scopes: vec!["read".into()],
        };
        assert_eq!(r.client_host(), "chatgpt.com");
        assert_eq!(r.redirect_host(), "chatgpt.com");
    }
}
