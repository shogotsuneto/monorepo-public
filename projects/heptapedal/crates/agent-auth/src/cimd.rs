//! Client ID Metadata Documents (CIMD) — how this server learns who a client is.
//!
//! There is no client registration. A client's `client_id` **is** an HTTPS URL,
//! and the JSON document served there describes the client (name, redirect
//! URIs). [`Resolver::resolve`] turns a `client_id` from an authorization
//! request into a validated [`ClientMetadata`], or refuses it.
//!
//! Fetching a URL that arrives in a request is an SSRF surface, so every step
//! is defensive:
//!
//! 1. **The `client_id` is strict** ([`parse_client_id`]): https, a real path,
//!    no query / fragment / credentials / IP literal, and it must already be in
//!    canonical form (so dot segments and other normalizations are refused,
//!    not silently rewritten).
//! 2. **Its host must be allowlisted** ([`ClientPolicy`]). For a personal
//!    deployment this is the main defence against consent phishing as well:
//!    only clients from known hosts (ChatGPT's, Claude's) can even start a flow.
//! 3. **Every resolved address must be public**, and the request is pinned to
//!    those vetted addresses, so a second DNS answer can't swap in an internal
//!    one (DNS rebinding).
//! 4. **No redirects, a short timeout, a small size cap.**
//! 5. **The document is validated** ([`validate_document`]): it must name the
//!    same `client_id`, list usable redirect URIs, and be usable as a public
//!    client.
//!
//! Documents aren't cached: authorization requests are rare (one per connect),
//! so a fresh fetch each time is cheap and never serves a stale redirect list.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;

use anyhow::{Context, bail, ensure};
use serde::Deserialize;
use url::{Host, Url};

/// Upper bound on a metadata document. The documents are a handful of fields;
/// anything larger is not one.
const MAX_DOCUMENT_BYTES: usize = 16 * 1024;
const FETCH_TIMEOUT: Duration = Duration::from_secs(5);
/// Longest `client_name` shown on the consent page; longer is truncated.
const MAX_CLIENT_NAME_CHARS: usize = 100;

/// What the consent page and the authorization endpoint need to know about a
/// client, after validation.
#[derive(Debug, Clone, PartialEq)]
pub struct ClientMetadata {
    pub client_id: String,
    /// Self-asserted display name. Shown on the consent page, but never as the
    /// only identification: the `client_id` host is what can be trusted.
    pub client_name: Option<String>,
    pub redirect_uris: Vec<String>,
    /// The document lists `refresh_token` in `grant_types`: the client keeps a
    /// connection, so `/authorize` asks consent for `offline_access` whether or
    /// not the request named it.
    pub refreshes: bool,
}

/// Which clients may use this server.
pub struct ClientPolicy {
    /// `client_id` hosts allowed to start a flow. An entry is an exact host
    /// (`chatgpt.com`) or, with a leading dot, that domain's subdomains
    /// (`.openai.com` matches `x.openai.com`, not `openai.com`). Empty allows
    /// nobody.
    allowed_hosts: Vec<String>,
    /// Skip the public-address check. **Local development / tests only**: it
    /// lets a client id resolve to a loopback or private address.
    allow_private_networks: bool,
}

impl ClientPolicy {
    pub fn new(allowed_hosts: Vec<String>, allow_private_networks: bool) -> Self {
        Self {
            allowed_hosts: allowed_hosts
                .into_iter()
                .map(|h| h.trim().to_ascii_lowercase())
                .filter(|h| !h.is_empty())
                .collect(),
            allow_private_networks,
        }
    }

    fn allows_host(&self, host: &str) -> bool {
        self.allowed_hosts
            .iter()
            .any(|entry| match entry.strip_prefix('.') {
                Some(domain) => host.ends_with(&format!(".{domain}")),
                None => host == entry,
            })
    }
}

pub struct Resolver {
    policy: ClientPolicy,
}

impl Resolver {
    pub fn new(policy: ClientPolicy) -> Self {
        Self { policy }
    }

    /// Fetch and validate the metadata document for `client_id`.
    pub async fn resolve(&self, client_id: &str) -> anyhow::Result<ClientMetadata> {
        let url = parse_client_id(client_id)?;
        let host = url.host_str().expect("parse_client_id requires a host");
        ensure!(
            self.policy.allows_host(host),
            "client_id host {host:?} is not in the allowlist"
        );
        let body = self.fetch(&url).await?;
        validate_document(client_id, &body)
    }

    /// GET `url`, pinned to addresses that passed [`is_public`], without
    /// following redirects, within [`FETCH_TIMEOUT`] and [`MAX_DOCUMENT_BYTES`].
    async fn fetch(&self, url: &Url) -> anyhow::Result<Vec<u8>> {
        let host = url.host_str().context("URL has no host")?;
        let port = url.port_or_known_default().context("URL has no port")?;
        let addrs: Vec<SocketAddr> =
            tokio::time::timeout(FETCH_TIMEOUT, tokio::net::lookup_host((host, port)))
                .await
                .context("DNS lookup timed out")?
                .with_context(|| format!("DNS lookup failed for {host}"))?
                .collect();
        ensure!(!addrs.is_empty(), "{host} resolved to no addresses");
        if !self.policy.allow_private_networks {
            // All, not any: one internal answer is enough to refuse.
            if let Some(bad) = addrs.iter().find(|a| !is_public(a.ip())) {
                bail!("{host} resolves to a non-public address ({})", bad.ip());
            }
        }

        // A client per fetch, so the vetted addresses can be pinned for this
        // host only. Fetches are rare (one per authorization request).
        let client = reqwest::Client::builder()
            .resolve_to_addrs(host, &addrs)
            .redirect(reqwest::redirect::Policy::none())
            .timeout(FETCH_TIMEOUT)
            .build()
            .context("building the CIMD HTTP client")?;
        let mut resp = client
            .get(url.clone())
            .header(reqwest::header::ACCEPT, "application/json")
            .send()
            .await
            .with_context(|| format!("fetching {url}"))?;
        // Redirects aren't followed, so a 3xx lands here and is refused.
        ensure!(
            resp.status() == reqwest::StatusCode::OK,
            "{url} answered {}",
            resp.status()
        );
        if let Some(len) = resp.content_length() {
            ensure!(
                len as usize <= MAX_DOCUMENT_BYTES,
                "{url} is too large ({len} bytes)"
            );
        }
        let mut body = Vec::new();
        while let Some(chunk) = resp
            .chunk()
            .await
            .with_context(|| format!("reading {url}"))?
        {
            ensure!(
                body.len() + chunk.len() <= MAX_DOCUMENT_BYTES,
                "{url} is larger than {MAX_DOCUMENT_BYTES} bytes"
            );
            body.extend_from_slice(&chunk);
        }
        Ok(body)
    }
}

/// Check that `client_id` is a URL this server will fetch.
///
/// Requiring the input to equal its own parsed-and-reserialized form refuses
/// anything `Url` would normalize (`/a/../b`, `HTTPS://`, `:443`, …). The
/// `client_id` is compared as an exact string everywhere else, so it must not
/// have two spellings.
pub fn parse_client_id(client_id: &str) -> anyhow::Result<Url> {
    let url =
        Url::parse(client_id).with_context(|| format!("client_id {client_id:?} is not a URL"))?;
    ensure!(url.scheme() == "https", "client_id must be https");
    ensure!(
        matches!(url.host(), Some(Host::Domain(_))),
        "client_id must use a domain name, not an IP address"
    );
    ensure!(
        url.username().is_empty() && url.password().is_none(),
        "client_id must not carry credentials"
    );
    ensure!(
        url.query().is_none() && url.fragment().is_none(),
        "client_id must not carry a query or fragment"
    );
    ensure!(url.path() != "/", "client_id must have a path");
    ensure!(
        url.as_str() == client_id,
        "client_id is not in canonical form (expected {:?})",
        url.as_str()
    );
    Ok(url)
}

/// The fields of a metadata document we read. Unknown fields are ignored.
#[derive(Deserialize)]
struct Document {
    client_id: Option<String>,
    client_name: Option<String>,
    redirect_uris: Option<Vec<String>>,
    token_endpoint_auth_method: Option<String>,
    /// Not a registered field: ChatGPT's way of saying which methods it can
    /// use besides the preferred `token_endpoint_auth_method`.
    token_endpoint_auth_methods_supported: Option<Vec<String>>,
    grant_types: Option<Vec<String>>,
    client_secret: Option<serde_json::Value>,
    client_secret_expires_at: Option<serde_json::Value>,
}

/// Validate a fetched document for `client_id`.
pub fn validate_document(client_id: &str, body: &[u8]) -> anyhow::Result<ClientMetadata> {
    let doc: Document =
        serde_json::from_slice(body).context("client metadata is not a JSON object")?;
    ensure!(
        doc.client_id.as_deref() == Some(client_id),
        "client metadata names a different client_id ({:?})",
        doc.client_id
    );
    // This server only has public clients: a document asking for a client
    // secret (or another auth method) describes a client we can't serve.
    ensure!(
        doc.client_secret.is_none() && doc.client_secret_expires_at.is_none(),
        "client metadata must not contain a client secret"
    );
    // A client that prefers another method but also supports `none` is served
    // as a public client: AS metadata advertises only `none`, so that's what
    // it uses at `/token`. ChatGPT's document is this case (`private_key_jwt`,
    // with `none` listed as supported).
    match doc.token_endpoint_auth_method.as_deref() {
        None | Some("none") => {}
        Some(_)
            if doc
                .token_endpoint_auth_methods_supported
                .iter()
                .flatten()
                .any(|m| m == "none") => {}
        Some(m) => bail!("unsupported token_endpoint_auth_method {m:?} (only \"none\")"),
    }
    let redirect_uris = doc.redirect_uris.unwrap_or_default();
    ensure!(
        !redirect_uris.is_empty(),
        "client metadata lists no redirect_uris"
    );
    for uri in &redirect_uris {
        check_redirect_uri(uri)?;
    }
    let client_name = doc
        .client_name
        .map(|n| {
            n.trim()
                .chars()
                .take(MAX_CLIENT_NAME_CHARS)
                .collect::<String>()
        })
        .filter(|n| !n.is_empty());
    Ok(ClientMetadata {
        client_id: client_id.to_string(),
        client_name,
        redirect_uris,
        refreshes: doc
            .grant_types
            .iter()
            .flatten()
            .any(|g| g == "refresh_token"),
    })
}

/// A redirect URI must be absolute `https` (or `http` on loopback, for native
/// apps) with no fragment (RFC 6749 §3.1.2). Matching against the request is
/// exact-string, done by the authorization endpoint.
fn check_redirect_uri(uri: &str) -> anyhow::Result<()> {
    let url = Url::parse(uri).with_context(|| format!("redirect_uri {uri:?} is not a URL"))?;
    let loopback = match url.host() {
        Some(Host::Domain(d)) => d == "localhost",
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    };
    match url.scheme() {
        "https" => {}
        "http" if loopback => {}
        s => bail!("redirect_uri {uri:?} has unsupported scheme {s}"),
    }
    ensure!(
        url.fragment().is_none(),
        "redirect_uri {uri:?} has a fragment"
    );
    Ok(())
}

/// Whether `ip` is a publicly routable unicast address — i.e. not one of ours.
/// Conservative: anything special-purpose is treated as non-public.
fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_public_v4(v4),
        IpAddr::V6(v6) => {
            // IPv4 embedded in IPv6 (mapped `::ffff:0:0/96`, NAT64
            // `64:ff9b::/96`) reaches the IPv4 address, so judge that.
            if let Some(v4) = v6.to_ipv4_mapped() {
                return is_public_v4(v4);
            }
            let s = v6.segments();
            if s[0] == 0x64 && s[1] == 0xff9b && s[2..6] == [0, 0, 0, 0] {
                let [.., a, b, c, d] = v6.octets();
                return is_public_v4(Ipv4Addr::new(a, b, c, d));
            }
            !(v6.is_unspecified()
                || v6.is_loopback()
                || v6.is_multicast()
                || v6.is_unique_local()
                || v6.is_unicast_link_local()
                // Deprecated site-local fec0::/10.
                || (s[0] & 0xffc0) == 0xfec0
                // Documentation 2001:db8::/32.
                || (s[0] == 0x2001 && s[1] == 0x0db8)
                // IPv4-compatible (deprecated) ::/96 — already covers :: and ::1.
                || s[..6] == [0, 0, 0, 0, 0, 0])
        }
    }
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !(ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_documentation()
        || ip.is_multicast()
        || a == 0                                   // "this network" 0.0.0.0/8
        || (a == 100 && (b & 0xc0) == 64)           // shared / CGNAT 100.64.0.0/10
        || (a == 192 && b == 0 && c == 0)           // IETF protocol assignments 192.0.0.0/24
        || (a == 198 && (b & 0xfe) == 18)           // benchmarking 198.18.0.0/15
        || a >= 240) // reserved 240.0.0.0/4
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_id_must_be_strict_https_url_with_path() {
        assert!(parse_client_id("https://chatgpt.com/oauth/client.json").is_ok());
        for bad in [
            "http://chatgpt.com/client.json",
            "https://chatgpt.com",
            "https://chatgpt.com/",
            "https://chatgpt.com/client.json?x=1",
            "https://chatgpt.com/client.json#f",
            "https://u:p@chatgpt.com/client.json",
            "https://127.0.0.1/client.json",
            "https://[::1]/client.json",
            // Not canonical: would be normalized by the parser.
            "https://chatgpt.com/a/../client.json",
            "https://ChatGPT.com/client.json",
            "https://chatgpt.com:443/client.json",
            "not a url",
        ] {
            assert!(parse_client_id(bad).is_err(), "{bad} should be rejected");
        }
    }

    #[test]
    fn allowlist_matches_exact_hosts_and_dot_prefixed_subdomains() {
        let policy = ClientPolicy::new(vec![" ChatGPT.com ".into(), ".openai.com".into()], false);
        assert!(policy.allows_host("chatgpt.com"));
        assert!(policy.allows_host("auth.openai.com"));
        assert!(!policy.allows_host("openai.com"));
        assert!(!policy.allows_host("evilopenai.com"));
        assert!(!policy.allows_host("chatgpt.com.evil.example"));
        assert!(!ClientPolicy::new(vec![], false).allows_host("chatgpt.com"));
    }

    #[test]
    fn public_address_classification() {
        for ip in ["8.8.8.8", "1.1.1.1", "2606:4700:4700::1111"] {
            assert!(is_public(ip.parse().unwrap()), "{ip} is public");
        }
        for ip in [
            "127.0.0.1",
            "10.0.0.1",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254", // cloud metadata
            "100.64.0.1",
            "0.0.0.0",
            "255.255.255.255",
            "224.0.0.1",
            "198.18.0.1",
            "192.0.0.1",
            "240.0.0.1",
            "::",
            "::1",
            "fc00::1",
            "fd12::1",
            "fe80::1",
            "fec0::1",
            "ff02::1",
            "2001:db8::1",
            "::ffff:127.0.0.1",
            "::ffff:10.0.0.1",
            "64:ff9b::a00:1", // NAT64 → 10.0.0.1
            "::7f00:1",       // IPv4-compatible 127.0.0.1
        ] {
            assert!(!is_public(ip.parse().unwrap()), "{ip} is not public");
        }
        assert!(
            is_public("64:ff9b::808:808".parse().unwrap()),
            "NAT64 → 8.8.8.8"
        );
    }

    const ID: &str = "https://chatgpt.com/oauth/client.json";

    fn doc(v: serde_json::Value) -> Vec<u8> {
        serde_json::to_vec(&v).unwrap()
    }

    /// ChatGPT's published document (fetched 2026-10-24, issue #103).
    fn chatgpt() -> serde_json::Value {
        serde_json::json!({
            "client_id": ID,
            "client_uri": "https://chatgpt.com/",
            "redirect_uris": ["https://chatgpt.com/connector_platform_oauth_redirect"],
            "token_endpoint_auth_method": "private_key_jwt",
            "token_endpoint_auth_methods_supported": ["none", "private_key_jwt"],
            "grant_types": ["authorization_code", "refresh_token"],
            "response_types": ["code"],
            "client_name": "ChatGPT",
            "logo_uri": "https://persistent.oaistatic.com/sonic/misc/openai-logo.png",
            "token_endpoint_auth_signing_alg": "RS256",
            "jwks_uri": "https://chatgpt.com/oauth/jwks.json"
        })
    }

    #[test]
    fn accepts_chatgpts_document_as_a_public_client() {
        let m = validate_document(ID, &doc(chatgpt())).unwrap();
        assert_eq!(m.client_name.as_deref(), Some("ChatGPT"));
        assert_eq!(
            m.redirect_uris,
            ["https://chatgpt.com/connector_platform_oauth_redirect"]
        );
        assert!(m.refreshes);
    }

    #[test]
    fn accepts_a_minimal_public_client_document() {
        let m = validate_document(
            ID,
            &doc(serde_json::json!({
                "client_id": ID,
                "client_name": "  Agent  ",
                "redirect_uris": ["https://chatgpt.com/cb"],
                "token_endpoint_auth_method": "none"
            })),
        )
        .unwrap();
        assert_eq!(m.client_name.as_deref(), Some("Agent"));
        assert!(!m.refreshes, "no grant_types: no refresh token");
    }

    #[test]
    fn rejects_bad_documents() {
        let cb = "https://chatgpt.com/cb";
        for (why, v) in [
            (
                "other client_id",
                serde_json::json!({"client_id": "https://evil.example/c", "redirect_uris": [cb]}),
            ),
            (
                "missing client_id",
                serde_json::json!({"redirect_uris": [cb]}),
            ),
            ("no redirect_uris", serde_json::json!({"client_id": ID})),
            (
                "empty redirect_uris",
                serde_json::json!({"client_id": ID, "redirect_uris": []}),
            ),
            (
                "http redirect",
                serde_json::json!({"client_id": ID, "redirect_uris": ["http://chatgpt.com/cb"]}),
            ),
            (
                "custom scheme",
                serde_json::json!({"client_id": ID, "redirect_uris": ["myapp://cb"]}),
            ),
            (
                "fragment",
                serde_json::json!({"client_id": ID, "redirect_uris": ["https://chatgpt.com/cb#x"]}),
            ),
            (
                "secret",
                serde_json::json!({"client_id": ID, "redirect_uris": [cb], "client_secret": "s"}),
            ),
            (
                "confidential",
                serde_json::json!({"client_id": ID, "redirect_uris": [cb], "token_endpoint_auth_method": "private_key_jwt"}),
            ),
            (
                "confidential, none not supported",
                serde_json::json!({"client_id": ID, "redirect_uris": [cb], "token_endpoint_auth_method": "private_key_jwt",
                    "token_endpoint_auth_methods_supported": ["private_key_jwt"]}),
            ),
            ("not an object", serde_json::json!(["x"])),
        ] {
            assert!(
                validate_document(ID, &doc(v)).is_err(),
                "{why} should be rejected"
            );
        }
        assert!(validate_document(ID, b"not json").is_err());
        // Loopback http is allowed (native apps).
        assert!(
            validate_document(
                ID,
                &doc(serde_json::json!({"client_id": ID, "redirect_uris": ["http://127.0.0.1:7777/cb"]}))
            )
            .is_ok()
        );
    }

    /// Serve `router` on a loopback port; returns its base URL.
    async fn serve(router: axum::Router) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        format!("http://localhost:{}", addr.port())
    }

    fn resolver(allow_private: bool) -> Resolver {
        Resolver::new(ClientPolicy::new(vec!["localhost".into()], allow_private))
    }

    #[tokio::test]
    async fn fetch_refuses_private_addresses_unless_allowed() {
        use axum::routing::get;
        let base = serve(axum::Router::new().route("/c", get(|| async { "{}" }))).await;
        let url = Url::parse(&format!("{base}/c")).unwrap();

        let err = resolver(false).fetch(&url).await.unwrap_err();
        assert!(format!("{err:#}").contains("non-public"), "{err:#}");
        assert_eq!(resolver(true).fetch(&url).await.unwrap(), b"{}");
    }

    #[tokio::test]
    async fn fetch_does_not_follow_redirects_or_read_oversized_bodies() {
        use axum::response::Redirect;
        use axum::routing::get;
        let big = "x".repeat(MAX_DOCUMENT_BYTES + 1);
        let base = serve(
            axum::Router::new()
                .route("/redirect", get(|| async { Redirect::temporary("/c") }))
                .route("/big", get(move || async move { big }))
                .route("/c", get(|| async { "{}" })),
        )
        .await;
        let r = resolver(true);

        let err = r
            .fetch(&Url::parse(&format!("{base}/redirect")).unwrap())
            .await
            .unwrap_err();
        assert!(format!("{err:#}").contains("307"), "{err:#}");
        let err = r
            .fetch(&Url::parse(&format!("{base}/big")).unwrap())
            .await
            .unwrap_err();
        assert!(format!("{err:#}").contains("too large"), "{err:#}");
    }

    #[tokio::test]
    async fn resolve_refuses_unlisted_hosts_before_fetching() {
        let r = Resolver::new(ClientPolicy::new(vec!["chatgpt.com".into()], false));
        let err = r
            .resolve("https://evil.example/client.json")
            .await
            .unwrap_err();
        assert!(format!("{err:#}").contains("allowlist"), "{err:#}");
    }
}
