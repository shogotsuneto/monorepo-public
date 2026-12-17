//! Configuration, read once from the environment at startup.

use std::net::SocketAddr;

use anyhow::{Context, bail};
use url::Url;

pub struct Config {
    /// The issuer identifier (RFC 8414 §2): the `iss` of every token and the
    /// `issuer` of the metadata. An origin with **no path** and no trailing
    /// slash (e.g. `https://agent-auth.heptapedal.com`), so the metadata sits at
    /// plain `{issuer}/.well-known/oauth-authorization-server`. Treat it as
    /// stable per environment: changing it invalidates every issued grant.
    pub issuer: String,
    /// Where to listen. Defaults to loopback; a container sets `0.0.0.0:…`.
    pub addr: SocketAddr,
    /// The ES256 signing key, as a PKCS#8 PEM (`-----BEGIN PRIVATE KEY-----`).
    pub signing_key_pem: String,
    /// This server's own database (not hepta's; see `docker/init.sql`).
    pub database_url: String,
    /// The one protected resource tokens are issued for: hepta's public `/mcp`
    /// URL. Must equal hepta's `HEPTA_MCP_RESOURCE` exactly — it becomes the
    /// tokens' `aud`, which `/mcp` checks.
    pub resource: String,
    /// hepta's consent page (`…/oauth/consent`). `/authorize` sends the browser
    /// here with an `authorization_id`.
    pub consent_url: Url,
    /// CIMD `client_id` hosts allowed to start a flow (see
    /// [`crate::cimd::ClientPolicy`]). Empty allows nobody.
    pub allowed_client_hosts: Vec<String>,
    /// Let CIMD fetches reach private / loopback addresses. Dev only.
    pub cimd_allow_private_networks: bool,
    /// The Supabase project URL (`https://<ref>.supabase.co`, no trailing
    /// slash) whose users may approve: the consent API verifies their access
    /// tokens against its JWKS and issuer. The same project hepta signs in to.
    pub supabase_url: String,
    /// `/authorize` requests allowed per client address per minute (also the
    /// burst). 0 turns the limit off. See [`crate::ratelimit`].
    pub authorize_per_minute: u32,
    /// How many reverse proxies in front of this server append the client
    /// address to `X-Forwarded-For`: 1 behind an Ingress or a Gateway, 0 when
    /// reached directly. Too high lets clients choose their own address; too
    /// low counts every client against the proxy's.
    pub trusted_proxy_hops: usize,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let issuer = std::env::var("AGENT_AUTH_ISSUER").context("AGENT_AUTH_ISSUER not set")?;
        Ok(Self {
            issuer: parse_issuer(&issuer)?,
            addr: std::env::var("AGENT_AUTH_ADDR")
                .unwrap_or_else(|_| "127.0.0.1:3100".to_string())
                .parse()
                .context("AGENT_AUTH_ADDR is not a socket address")?,
            signing_key_pem: std::env::var("AGENT_AUTH_SIGNING_KEY")
                .context("AGENT_AUTH_SIGNING_KEY not set")?,
            database_url: std::env::var("AGENT_AUTH_DATABASE_URL")
                .context("AGENT_AUTH_DATABASE_URL not set")?,
            resource: parse_resource(
                &std::env::var("AGENT_AUTH_RESOURCE").context("AGENT_AUTH_RESOURCE not set")?,
            )?,
            consent_url: parse_consent_url(
                &std::env::var("AGENT_AUTH_CONSENT_URL")
                    .context("AGENT_AUTH_CONSENT_URL not set")?,
            )?,
            allowed_client_hosts: std::env::var("AGENT_AUTH_ALLOWED_CLIENT_HOSTS")
                .unwrap_or_default()
                .split(',')
                .map(str::trim)
                .filter(|h| !h.is_empty())
                .map(str::to_string)
                .collect(),
            cimd_allow_private_networks: std::env::var("AGENT_AUTH_CIMD_ALLOW_PRIVATE")
                .is_ok_and(|v| matches!(v.as_str(), "true" | "1")),
            supabase_url: parse_supabase_url(
                &std::env::var("AGENT_AUTH_SUPABASE_URL")
                    .context("AGENT_AUTH_SUPABASE_URL not set")?,
            )?,
            authorize_per_minute: parse_or("AGENT_AUTH_AUTHORIZE_PER_MINUTE", 30)?,
            trusted_proxy_hops: parse_or("AGENT_AUTH_TRUSTED_PROXY_HOPS", 0)?,
        })
    }
}

/// Read a number from `var`, or `default` when it is unset or empty.
fn parse_or<T: std::str::FromStr>(var: &str, default: T) -> anyhow::Result<T> {
    match std::env::var(var) {
        Ok(v) if !v.trim().is_empty() => v
            .trim()
            .parse()
            .map_err(|_| anyhow::anyhow!("{var} must be a non-negative integer, got {v:?}")),
        _ => Ok(default),
    }
}

/// Validate the issuer and normalize it to `scheme://host[:port]` (no trailing
/// slash). RFC 8414 requires `https` with no query or fragment; we additionally
/// forbid a path (see [`Config::issuer`]). Plain `http` is allowed only for
/// loopback hosts, for local development.
fn parse_issuer(raw: &str) -> anyhow::Result<String> {
    let url = parse_secure_url(raw, "AGENT_AUTH_ISSUER")?;
    if url.path() != "/" || url.query().is_some() || url.fragment().is_some() {
        bail!("AGENT_AUTH_ISSUER must be a bare origin (no path, query, or fragment): {raw:?}");
    }
    if !url.username().is_empty() || url.password().is_some() {
        bail!("AGENT_AUTH_ISSUER must not carry credentials");
    }
    // `Url` always serializes an empty path as "/"; the issuer has none.
    Ok(url.as_str().trim_end_matches('/').to_string())
}

/// The resource is compared as an exact string with the request's `resource`
/// and with hepta's `HEPTA_MCP_RESOURCE`, so it's kept exactly as configured
/// (after checking it's a usable URL), not reserialized.
fn parse_resource(raw: &str) -> anyhow::Result<String> {
    let url = parse_secure_url(raw, "AGENT_AUTH_RESOURCE")?;
    if url.query().is_some() || url.fragment().is_some() {
        bail!("AGENT_AUTH_RESOURCE must not carry a query or fragment");
    }
    Ok(raw.to_string())
}

fn parse_consent_url(raw: &str) -> anyhow::Result<Url> {
    let url = parse_secure_url(raw, "AGENT_AUTH_CONSENT_URL")?;
    if url.query().is_some() || url.fragment().is_some() {
        bail!("AGENT_AUTH_CONSENT_URL must not carry a query or fragment");
    }
    Ok(url)
}

/// The project URL is a bare origin, normalized without a trailing slash
/// (tokens' `iss` is `{url}/auth/v1`, compared exactly).
fn parse_supabase_url(raw: &str) -> anyhow::Result<String> {
    let url = parse_secure_url(raw, "AGENT_AUTH_SUPABASE_URL")?;
    if url.path() != "/" || url.query().is_some() || url.fragment().is_some() {
        bail!("AGENT_AUTH_SUPABASE_URL must be the bare project URL: {raw:?}");
    }
    Ok(url.as_str().trim_end_matches('/').to_string())
}

/// Parse `raw` as an `https` URL — or `http` on a loopback host, for local
/// development.
fn parse_secure_url(raw: &str, var: &str) -> anyhow::Result<Url> {
    let url = Url::parse(raw).with_context(|| format!("{var} {raw:?} is not a URL"))?;
    let loopback = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    match url.scheme() {
        "https" => Ok(url),
        "http" if loopback => Ok(url),
        s => bail!("{var} must be https (http only for localhost), got {s}"),
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_consent_url, parse_issuer, parse_resource, parse_supabase_url};

    #[test]
    fn accepts_bare_https_origin_and_drops_trailing_slash() {
        assert_eq!(
            parse_issuer("https://agent-auth.heptapedal.com/").unwrap(),
            "https://agent-auth.heptapedal.com"
        );
        assert_eq!(
            parse_issuer("https://agent-auth.example.com:8443").unwrap(),
            "https://agent-auth.example.com:8443"
        );
    }

    #[test]
    fn allows_http_only_for_loopback() {
        assert_eq!(
            parse_issuer("http://localhost:3100").unwrap(),
            "http://localhost:3100"
        );
        assert!(parse_issuer("http://agent-auth.heptapedal.com").is_err());
    }

    #[test]
    fn resource_is_kept_verbatim_and_consent_url_must_be_clean() {
        assert_eq!(
            parse_resource("https://heptapedal.com/mcp").unwrap(),
            "https://heptapedal.com/mcp"
        );
        assert!(parse_resource("https://heptapedal.com/mcp?x").is_err());
        assert!(parse_resource("http://heptapedal.com/mcp").is_err());
        assert!(parse_consent_url("https://heptapedal.com/oauth/consent").is_ok());
        assert!(parse_consent_url("https://heptapedal.com/oauth/consent?a=b").is_err());
    }

    #[test]
    fn supabase_url_is_a_bare_origin() {
        assert_eq!(
            parse_supabase_url("https://abc.supabase.co/").unwrap(),
            "https://abc.supabase.co"
        );
        assert!(parse_supabase_url("https://abc.supabase.co/auth/v1").is_err());
        assert!(parse_supabase_url("http://abc.supabase.co").is_err());
    }

    #[test]
    fn rejects_path_query_fragment_and_credentials() {
        for bad in [
            "https://heptapedal.com/agent-auth",
            "https://agent-auth.heptapedal.com/?x=1",
            "https://agent-auth.heptapedal.com/#f",
            "https://user:pw@agent-auth.heptapedal.com",
            "agent-auth.heptapedal.com",
        ] {
            assert!(parse_issuer(bad).is_err(), "{bad} should be rejected");
        }
    }
}
