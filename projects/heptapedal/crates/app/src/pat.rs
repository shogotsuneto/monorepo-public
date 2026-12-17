//! Personal access token (PAT) domain: the management page and the server
//! functions behind it.
//!
//! Co-located on purpose — the `Pats` component, the `PatView` it renders, and
//! the `list` / `create` / `revoke` server functions are one feature. That the
//! latter run on the server (with an RPC stub on the client) is incidental;
//! `#[server]` lets us organise by domain, not by where the code executes.
//!
//! A PAT is a surface-agnostic credential; MCP is currently the only surface
//! that consumes one (see [`hepta_core::pat`]).

use leptos::form::ActionForm;
use leptos::prelude::*;
use uuid::Uuid;

#[cfg(feature = "ssr")]
use crate::session::{internal_error, require_user};
use crate::ui::{Button, CARD, GENERIC_ERROR, INPUT, MUTED, Notice, NoticeKind};

/// A PAT row for the management UI (timestamps pre-formatted to dates so the
/// wasm client needn't depend on `time`).
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct PatView {
    pub id: Uuid,
    pub name: String,
    pub prefix: String,
    pub created: String,
    pub last_used: Option<String>,
}

/// Personal access token management page. The list comes from [`list_pats`] via
/// a `Resource`; create / revoke are server *actions* (`<ActionForm>`), and the
/// list `Resource` re-runs when either action's version bumps. A freshly created
/// token's plaintext is shown once from the create action's result.
#[component]
pub fn Pats() -> impl IntoView {
    let create = ServerAction::<CreatePat>::new();
    let revoke = ServerAction::<RevokePat>::new();
    let pats = Resource::new(
        move || (create.version().get(), revoke.version().get()),
        |_| async move { list_pats().await },
    );
    // The base URL this page is served from, to fill the mcp.json endpoint with
    // the actual host (see [`mcp_base_url`]). Resolved once during SSR and reused
    // on hydration, so no client refetch and no host is hardcoded in the UI.
    let base_url = Resource::new(|| (), |_| async move { mcp_base_url().await });

    view! {
        <h1>"Personal access tokens"</h1>
        <p class=format!("{MUTED} mt-1")>
            "Bearer tokens for MCP clients you configure with a header (e.g. Claude Code, "
            "Claude Desktop). Apps that sign in through OAuth, such as ChatGPT, are on "
            <a href="/connections">"Connected apps"</a>" instead."
        </p>

        {move || create.value().get().map(|res| match res {
            Ok(token) => {
                let for_copy = token.clone();
                view! {
                    <Notice kind=NoticeKind::Ok class="mt-4">
                        <p><strong>"Copy it now — it won't be shown again:"</strong></p>
                        <div class="mt-2 flex items-center gap-2">
                            <pre class="grow overflow-x-auto rounded bg-zinc-900 p-2 text-xs text-zinc-100"><code>{token}</code></pre>
                            <Button attr:r#type="button" attr:data-copy=for_copy class="shrink-0">"Copy"</Button>
                        </div>
                        <p class="mt-2">"Send it as " <code>"Authorization: Bearer <token>"</code></p>
                    </Notice>
                }
                .into_any()
            }
            Err(_) => view! { <Notice kind=NoticeKind::Error class="mt-4">{GENERIC_ERROR}</Notice> }.into_any(),
        })}

        <Suspense fallback=move || view! { <p class=format!("{MUTED} mt-4")>"Loading…"</p> }>
            {move || Suspend::new(async move {
                match pats.await {
                    Ok(list) if list.is_empty() => {
                        view! { <p class=format!("{MUTED} mt-4")>"No tokens yet."</p> }.into_any()
                    }
                    Ok(list) => view! {
                        <ul class="mt-4 space-y-2">
                            {list.into_iter().map(|t| {
                                let id = t.id.to_string();
                                let last = t.last_used.unwrap_or_else(|| "never".to_string());
                                view! {
                                    <li class=format!("{CARD} flex items-center justify-between gap-3")>
                                        <div>
                                            <div>
                                                <code>{t.prefix}"…"</code>" "
                                                <strong>{t.name}</strong>
                                            </div>
                                            <div class=MUTED>
                                                "created "{t.created}" · last used "{last}
                                            </div>
                                        </div>
                                        <ActionForm action=revoke>
                                            <input type="hidden" name="id" value=id/>
                                            <Button attr:r#type="submit" class="shrink-0">"Revoke"</Button>
                                        </ActionForm>
                                    </li>
                                }
                            }).collect_view()}
                        </ul>
                    }
                    .into_any(),
                    Err(_) => view! { <Notice kind=NoticeKind::Error class="mt-4">{GENERIC_ERROR}</Notice> }.into_any(),
                }
            })}
        </Suspense>

        <h2>"New token"</h2>
        <ActionForm action=create attr:class="flex gap-2">
            <input class=INPUT name="name" placeholder="e.g. Claude Desktop" required/>
            <Button primary=true attr:r#type="submit" class="shrink-0">"Create"</Button>
        </ActionForm>

        <h2>"Registering with an MCP agent"</h2>
        <p class=format!("{MUTED} mt-1")>
            "The MCP server speaks HTTP transport at the " <code>"/mcp"</code>
            " endpoint. Point your agent at it with the token above as a Bearer"
            " header. For a Claude Code / Claude Desktop style "
            <code>"mcp.json"</code>" (the URL is filled in from where this page is"
            " served):"
        </p>
        <Suspense fallback=move || view! {
            <pre class="mt-2 overflow-x-auto rounded bg-zinc-900 p-3 text-xs text-zinc-100"><code>"Loading…"</code></pre>
        }>
            {move || Suspend::new(async move {
                let base = base_url.await.unwrap_or_else(|_| "https://<your-host>".to_string());
                let json = MCP_JSON_TEMPLATE.replace("__MCP_URL__", &base);
                view! {
                    <div class="mt-2 flex items-start gap-2">
                        <pre class="grow overflow-x-auto rounded bg-zinc-900 p-3 text-xs text-zinc-100"><code>{json.clone()}</code></pre>
                        <Button attr:r#type="button" attr:data-copy=json class="shrink-0">"Copy"</Button>
                    </div>
                }
            })}
        </Suspense>
        <p class=format!("{MUTED} mt-2")>
            "Replace " <code>"hep_pat_…"</code>" with a token you created here — and"
            " prefer an env var (e.g. " <code>{r#""Bearer ${HEPTA_PAT}""#}</code>
            ") over pasting the token inline."
        </p>
    }
}

/// A copy-pasteable `mcp.json` skeleton for the registration guidance — the same
/// HTTP-transport shape the server's `/mcp` surface expects (Bearer PAT). The
/// `__MCP_URL__` marker is replaced at render time with this deployment's base
/// URL (see [`mcp_base_url`]), so the rendered `<pre>` and the copy button share
/// one source of truth and no host is hardcoded.
const MCP_JSON_TEMPLATE: &str = r#"{
  "mcpServers": {
    "heptapedal": {
      "type": "http",
      "url": "__MCP_URL__/mcp",
      "headers": {
        "Authorization": "Bearer hep_pat_…"
      }
    }
  }
}"#;

/// This deployment's public base URL (`scheme://host`), used to fill the
/// mcp.json endpoint in the guidance so it always matches where the app is
/// served — no env var, no hardcoded host. Derived from the request: the scheme
/// honours `X-Forwarded-Proto` (set by a TLS-terminating proxy in production)
/// and otherwise defaults to http for localhost, https elsewhere.
#[server]
pub async fn mcp_base_url() -> Result<String, ServerFnError> {
    use axum::http::HeaderMap;
    let headers: HeaderMap = leptos_axum::extract()
        .await
        .map_err(|e| internal_error("tokens: read request headers", e))?;
    let host = headers
        .get("host")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("<your-host>");
    let scheme = headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        // A proxy may send a comma-separated list; the first hop is the client's.
        .map(|v| v.split(',').next().unwrap_or(v).trim())
        .unwrap_or_else(|| {
            let hostname = host.split(':').next().unwrap_or(host);
            if hostname == "localhost" || hostname == "127.0.0.1" || hostname.ends_with(".local") {
                "http"
            } else {
                "https"
            }
        });
    Ok(format!("{scheme}://{host}"))
}

/// The signed-in user's active personal access tokens.
#[server]
pub async fn list_pats() -> Result<Vec<PatView>, ServerFnError> {
    let user = require_user().await?;
    let pool = expect_context::<hepta_core::PgPool>();
    let pats = hepta_core::pat::list(&pool, user.id)
        .await
        .map_err(|e| internal_error("tokens: list PATs", e))?;
    Ok(pats
        .into_iter()
        .map(|t| PatView {
            id: t.id,
            name: t.name,
            prefix: t.prefix,
            created: t.created_at.date().to_string(),
            last_used: t.last_used_at.map(|d| d.date().to_string()),
        })
        .collect())
}

/// Mint a PAT; returns the plaintext (shown once).
#[server]
pub async fn create_pat(name: String) -> Result<String, ServerFnError> {
    let user = require_user().await?;
    let pool = expect_context::<hepta_core::PgPool>();
    hepta_core::pat::issue(&pool, user.id, &name)
        .await
        .map_err(|e| internal_error("tokens: issue PAT", e))
}

/// Revoke one of the signed-in user's PATs.
#[server]
pub async fn revoke_pat(id: Uuid) -> Result<(), ServerFnError> {
    let user = require_user().await?;
    let pool = expect_context::<hepta_core::PgPool>();
    hepta_core::pat::revoke(&pool, user.id, id)
        .await
        .map_err(|e| internal_error("tokens: revoke PAT", e))?;
    Ok(())
}
