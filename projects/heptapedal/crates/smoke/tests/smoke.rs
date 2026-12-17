//! Smoke tests against a running Heptapedal deployment.
//!
//! Point them at a deployment — after a release, after a config change — to
//! learn whether it works from the outside. Every test is `#[ignore]`d, since
//! they need a target:
//!
//! ```sh
//! HEPTA_TEST_URL=http://localhost:8088 \
//! HEPTA_TEST_PAT=hep_pat_… \
//!   cargo test -p hepta-smoke -- --ignored
//! ```
//!
//! | Variable | Needed by | |
//! |---|---|---|
//! | `HEPTA_TEST_URL` | all | The deployment's origin, no trailing slash. |
//! | `HEPTA_TEST_PAT` | `mcp_*` | A personal access token (issue one at `/tokens`). |
//! | `HEPTA_TEST_EMAIL`, `HEPTA_TEST_PASSWORD` | `login_*` | An account on that deployment. |
//!
//! A test whose variables are missing fails and says which one. Pick a group
//! by name instead: `-- --ignored public_`, `mcp_`, `login_`.
//!
//! # Smoke tests and e2e tests
//!
//! Two suites test a deployment from the outside. They share the
//! `HEPTA_TEST_*` variables and differ in what stands in for the user:
//!
//! - **smoke** (this crate): an HTTP client. It checks what the *server*
//!   promises — status codes, headers, redirects, cookies, `/mcp`, the OAuth
//!   documents. Anything that can be checked without rendering a page belongs
//!   here.
//! - **e2e** (not written yet; it will live with the web frontend): a real
//!   browser. It checks what a *person* can do — fill in the forms, pass the
//!   bot check, issue a token on `/tokens`, approve on the consent page.
//!   Anything that needs a DOM or JavaScript belongs there.
//!
//! So this file never reads page markup and never calls the web UI's own data
//! endpoints (`/api/…`): those belong to the frontend and change with it. A
//! flow that crosses the line is split — signing in is checked here as a form
//! POST and its cookie, and there as a person using the login page.
//!
//! # Before pointing this at production
//!
//! - `mcp_story_round_trip` **writes**: it adds one story to the PAT's
//!   account, then deletes it. A failure in between leaves that story behind
//!   (its text and tag start with `smoke-`).
//! - `login_*` posts the form without a Turnstile token, so it can only pass
//!   where bot protection is off.

use reqwest::{Client, Response, StatusCode, header};
use serde_json::{Value, json};

fn env(name: &str) -> String {
    std::env::var(name)
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| panic!("set {name} to run this test (see the top of tests/smoke.rs)"))
}

fn base() -> String {
    env("HEPTA_TEST_URL").trim_end_matches('/').to_string()
}

/// A client that reports redirects instead of following them: where a
/// response sends the browser is part of what is being tested.
fn client() -> Client {
    Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .unwrap()
}

fn header_str<'a>(resp: &'a Response, name: &str) -> &'a str {
    resp.headers()
        .get(name)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
}

// --- public surface: no credentials -------------------------------------

#[tokio::test]
#[ignore = "needs a running deployment (HEPTA_TEST_URL)"]
async fn public_login_page_is_served_with_security_headers() {
    let resp = client()
        .get(format!("{}/login", base()))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(header_str(&resp, "x-content-type-options"), "nosniff");
    assert_eq!(header_str(&resp, "x-frame-options"), "DENY");
    assert!(
        header_str(&resp, "content-security-policy").contains("frame-ancestors 'none'"),
        "no frame-ancestors in the CSP"
    );
    // HSTS belongs on https deployments only.
    if base().starts_with("https://") {
        assert!(
            header_str(&resp, "strict-transport-security").contains("max-age="),
            "an https deployment should send HSTS"
        );
    }
}

#[tokio::test]
#[ignore = "needs a running deployment (HEPTA_TEST_URL)"]
async fn public_gated_page_redirects_to_login_and_back() {
    let resp = client()
        .get(format!("{}/browse", base()))
        .send()
        .await
        .unwrap();
    assert!(resp.status().is_redirection(), "got {}", resp.status());
    let to = header_str(&resp, "location");
    assert!(
        to.ends_with("/login?next=%2Fbrowse"),
        "redirected to {to:?}"
    );
}

#[tokio::test]
#[ignore = "needs a running deployment (HEPTA_TEST_URL)"]
async fn public_mcp_refuses_missing_and_invalid_tokens() {
    let url = format!("{}/mcp", base());
    let missing = client().post(&url).send().await.unwrap();
    assert_eq!(missing.status(), StatusCode::UNAUTHORIZED);
    let challenge = header_str(&missing, "www-authenticate");
    assert!(challenge.starts_with("Bearer"), "challenge {challenge:?}");
    assert!(
        !challenge.contains("invalid_token"),
        "challenge {challenge:?}"
    );

    let invalid = client()
        .post(&url)
        .bearer_auth("hep_pat_not-a-real-token")
        .send()
        .await
        .unwrap();
    assert_eq!(invalid.status(), StatusCode::UNAUTHORIZED);
    assert!(
        header_str(&invalid, "www-authenticate").contains(r#"error="invalid_token""#),
        "a refused token should say invalid_token"
    );
}

/// With OAuth on, the `401` names the protected-resource metadata, and that
/// leads to a reachable authorization server. With OAuth off there is nothing
/// to check (the challenge is a bare `Bearer`).
#[tokio::test]
#[ignore = "needs a running deployment (HEPTA_TEST_URL)"]
async fn public_oauth_discovery_is_consistent() {
    let resp = client()
        .post(format!("{}/mcp", base()))
        .send()
        .await
        .unwrap();
    let challenge = header_str(&resp, "www-authenticate").to_string();
    let Some(metadata_url) = challenge
        .split_once(r#"resource_metadata=""#)
        .and_then(|(_, rest)| rest.split('"').next())
    else {
        eprintln!("OAuth is off on this deployment: nothing to discover");
        return;
    };
    let resource: Value = get_json(metadata_url).await;
    assert_eq!(resource["resource"], format!("{}/mcp", base()));
    assert_eq!(resource["scopes_supported"], json!(["read", "write"]));

    let issuer = resource["authorization_servers"][0]
        .as_str()
        .expect("an authorization server");
    let server: Value = get_json(&format!("{issuer}/.well-known/oauth-authorization-server")).await;
    assert_eq!(server["issuer"], issuer);
    for endpoint in ["authorization_endpoint", "token_endpoint", "jwks_uri"] {
        assert!(server[endpoint].is_string(), "no {endpoint} in {server}");
    }
    let jwks: Value = get_json(server["jwks_uri"].as_str().unwrap()).await;
    assert!(
        jwks["keys"].as_array().is_some_and(|k| !k.is_empty()),
        "the JWKS has no keys"
    );
}

async fn get_json(url: &str) -> Value {
    let resp = client().get(url).send().await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK, "GET {url}");
    resp.json()
        .await
        .unwrap_or_else(|e| panic!("GET {url}: not JSON: {e}"))
}

// --- /mcp with a personal access token -----------------------------------

/// A minimal MCP client over Streamable HTTP: JSON-RPC in, JSON or one SSE
/// stream out. Does the `initialize` handshake and keeps the session id.
struct Mcp {
    http: Client,
    url: String,
    pat: String,
    session: Option<String>,
    next_id: u64,
}

impl Mcp {
    async fn connect() -> (Self, Value) {
        let mut mcp = Mcp {
            http: client(),
            url: format!("{}/mcp", base()),
            pat: env("HEPTA_TEST_PAT"),
            session: None,
            next_id: 0,
        };
        let info = mcp
            .request(
                "initialize",
                json!({
                    "protocolVersion": "2025-06-18",
                    "capabilities": {},
                    "clientInfo": { "name": "hepta-smoke", "version": "0" },
                }),
            )
            .await;
        mcp.send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
            .await;
        (mcp, info)
    }

    async fn send(&mut self, body: Value) -> Response {
        let mut req = self
            .http
            .post(&self.url)
            .bearer_auth(&self.pat)
            .header(header::ACCEPT, "application/json, text/event-stream")
            .json(&body);
        if let Some(session) = &self.session {
            req = req.header("mcp-session-id", session);
        }
        let resp = req.send().await.unwrap();
        assert!(
            resp.status().is_success(),
            "{} answered {}",
            body["method"],
            resp.status()
        );
        if let Some(session) = resp.headers().get("mcp-session-id") {
            self.session = Some(session.to_str().unwrap().to_string());
        }
        resp
    }

    /// Send a request and return its `result` (panics on a JSON-RPC error).
    async fn request(&mut self, method: &str, params: Value) -> Value {
        self.next_id += 1;
        let id = self.next_id;
        let resp = self
            .send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))
            .await;
        let sse = header_str(&resp, "content-type").starts_with("text/event-stream");
        let body = resp.text().await.unwrap();
        let message: Value = if sse {
            // The answer is the `data:` event carrying our id.
            body.lines()
                .filter_map(|l| l.strip_prefix("data:"))
                .filter_map(|d| serde_json::from_str::<Value>(d.trim()).ok())
                .find(|m| m["id"] == id)
                .unwrap_or_else(|| panic!("{method}: no response in the stream: {body}"))
        } else {
            serde_json::from_str(&body).unwrap_or_else(|_| panic!("{method}: not JSON: {body}"))
        };
        assert!(
            message["error"].is_null(),
            "{method} failed: {}",
            message["error"]
        );
        message["result"].clone()
    }

    /// Call a tool and parse its JSON text result. `Err` is a tool-level error
    /// (`isError`), with its message.
    async fn call(&mut self, tool: &str, arguments: Value) -> Result<Value, String> {
        let result = self
            .request(
                "tools/call",
                json!({ "name": tool, "arguments": arguments }),
            )
            .await;
        let text = result["content"][0]["text"].as_str().unwrap_or_default();
        if result["isError"] == true {
            return Err(text.to_string());
        }
        Ok(serde_json::from_str(text).unwrap_or_else(|_| panic!("{tool}: not JSON: {text}")))
    }
}

#[tokio::test]
#[ignore = "needs a running deployment (HEPTA_TEST_URL) and a PAT (HEPTA_TEST_PAT)"]
async fn mcp_pat_lists_the_tools() {
    let (mut mcp, info) = Mcp::connect().await;
    assert_eq!(info["serverInfo"]["name"], "heptapedal");

    let tools = mcp.request("tools/list", json!({})).await;
    let names: Vec<&str> = tools["tools"]
        .as_array()
        .expect("a tool list")
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    // A PAT carries both scopes, so it sees read and write tools alike.
    for tool in [
        "search",
        "get_story",
        "add_story",
        "delete_story",
        "link_prompt_story",
    ] {
        assert!(names.contains(&tool), "{tool} missing from {names:?}");
    }
}

/// Add → get → search → delete → gone. Exercises the database, the embedder
/// (on write and on search) and per-user scoping in one pass.
#[tokio::test]
#[ignore = "needs a running deployment (HEPTA_TEST_URL) and a PAT (HEPTA_TEST_PAT); writes one story"]
async fn mcp_story_round_trip() {
    let (mut mcp, _) = Mcp::connect().await;
    let run = uuid::Uuid::new_v4().simple().to_string();
    let tag = format!("smoke-{run}");
    let text = format!("smoke-{run}: the time I repaired a lighthouse lamp during a storm.");

    let added = mcp
        .call("add_story", json!({ "text": text, "tags": [tag] }))
        .await
        .expect("add_story");
    let id = added["id"]
        .as_str()
        .expect("the new story's id")
        .to_string();

    // From here on, delete the story whatever the checks say.
    let checks = async {
        let got = mcp.call("get_story", json!({ "id": id })).await?;
        if got["text"] != text.as_str() {
            return Err(format!("get_story returned other text: {got}"));
        }
        let found = mcp
            .call(
                "search",
                json!({ "query": "fixing a lighthouse light in bad weather", "tags": [tag] }),
            )
            .await?;
        if !found.to_string().contains(&id) {
            return Err(format!("search did not find the story: {found}"));
        }
        Ok(())
    }
    .await;

    let deleted = mcp.call("delete_story", json!({ "id": id })).await;
    checks.unwrap();
    assert_eq!(deleted.expect("delete_story")["deleted"], true);

    let after = mcp
        .call("get_story", json!({ "id": id }))
        .await
        .expect("get_story");
    assert_eq!(after["found"], false, "the story is still there: {after}");
}

/// Text over the size limit is refused as a tool error the agent can read,
/// before anything is embedded or stored. Writes nothing.
#[tokio::test]
#[ignore = "needs a running deployment (HEPTA_TEST_URL) and a PAT (HEPTA_TEST_PAT)"]
async fn mcp_refuses_text_over_the_size_limit() {
    let (mut mcp, _) = Mcp::connect().await;
    // The limit is 10,000 characters; Japanese text makes sure they are
    // counted as characters, not bytes, on the way to that answer.
    let err = mcp
        .call("add_story", json!({ "text": "長".repeat(10_001) }))
        .await
        .expect_err("over-long text should be refused");
    assert!(err.contains("too long"), "unexpected refusal: {err}");

    let err = mcp
        .call("search", json!({ "query": "q".repeat(2_001) }))
        .await
        .expect_err("an over-long query should be refused");
    assert!(err.contains("too long"), "unexpected refusal: {err}");
}

// --- sign in with email and password -------------------------------------

#[tokio::test]
#[ignore = "needs a running deployment (HEPTA_TEST_URL) and an account (HEPTA_TEST_EMAIL / _PASSWORD)"]
async fn login_sets_a_session_that_opens_gated_pages() {
    let http = client();
    let resp = http
        .post(format!("{}/auth/login", base()))
        .form(&[
            ("email", env("HEPTA_TEST_EMAIL")),
            ("password", env("HEPTA_TEST_PASSWORD")),
            ("next", "/browse".to_string()),
        ])
        .send()
        .await
        .unwrap();
    assert!(resp.status().is_redirection(), "got {}", resp.status());
    let to = header_str(&resp, "location").to_string();
    assert!(
        to.ends_with("/browse"),
        "login went to {to:?} (error=captcha means bot protection is on here)"
    );

    // The session cookie: HttpOnly, and `__Host-` + Secure wherever it's https.
    let set_cookie = resp
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find(|c| c.contains("hepta_session=") && !c.contains("Max-Age=0"))
        .expect("a session cookie")
        .to_string();
    assert!(set_cookie.contains("HttpOnly"), "{set_cookie}");
    if base().starts_with("https://") {
        assert!(
            set_cookie.starts_with("__Host-hepta_session=") && set_cookie.contains("Secure"),
            "an https deployment should set the __Host- cookie"
        );
    }
    let cookie = set_cookie.split(';').next().unwrap().to_string();

    let page = http
        .get(format!("{}/browse", base()))
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(page.status(), StatusCode::OK, "a signed-in /browse");

    let out = http
        .post(format!("{}/auth/logout", base()))
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap();
    assert!(
        out.status().is_redirection(),
        "logout answered {}",
        out.status()
    );
}

#[tokio::test]
#[ignore = "needs a running deployment (HEPTA_TEST_URL)"]
async fn login_with_a_wrong_password_returns_to_the_form() {
    let resp = client()
        .post(format!("{}/auth/login", base()))
        .form(&[
            ("email", "nobody@example.com"),
            ("password", "wrong-password"),
        ])
        .send()
        .await
        .unwrap();
    assert!(resp.status().is_redirection(), "got {}", resp.status());
    let to = header_str(&resp, "location");
    assert!(to.contains("/login?error="), "went to {to:?}");
    assert!(
        resp.headers().get(header::SET_COOKIE).is_none(),
        "no cookie on a failed login"
    );
}
