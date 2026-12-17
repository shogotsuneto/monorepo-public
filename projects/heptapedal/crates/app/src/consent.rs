//! The OAuth consent page (`/oauth/consent`, issue #84): where a user approves
//! or denies an MCP client (e.g. ChatGPT) connecting to their account.
//!
//! The agent authorization server sends the browser here with
//! `?authorization_id=…`. The page shows the request it holds, fetched by
//! [`load_consent`] with the user's own session token, and posts the decision
//! to the server's `/oauth/consent/decision` route, a plain form whose answer
//! is a redirect back to the client. The flow as a whole: `docs/agent-oauth.md`.
//!
//! What the page must make clear, since one click grants access: **who** the
//! client is (its `client_id` host, not just the name it gives itself),
//! **where** the browser goes next, **which** account is signed in, and
//! **what** it may do.

use leptos::prelude::*;
use leptos_router::hooks::use_query_map;

use crate::ui::{Button, CARD, GENERIC_ERROR, MUTED, Notice, NoticeKind};

/// The request as the page shows it.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct ConsentRequest {
    pub authorization_id: String,
    /// Self-asserted by the client's metadata document.
    pub client_name: Option<String>,
    pub client_id: String,
    pub client_host: String,
    pub redirect_host: String,
    pub scopes: Vec<String>,
    /// The signed-in account the grant would be for.
    pub email: String,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub enum ConsentState {
    Ready(ConsentRequest),
    /// No such request: missing, expired, or already decided.
    Gone,
    /// OAuth for `/mcp` isn't configured on this deployment.
    Unavailable,
}

/// Fetch the pending request from the agent authorization server.
#[server]
pub async fn load_consent(authorization_id: String) -> Result<ConsentState, ServerFnError> {
    use std::sync::Arc;

    use hepta_core::agent_auth::AgentAuthClient;

    use crate::session::{internal_error, require_user, session_token};

    let user = require_user().await?;
    let Some(client) = use_context::<Arc<AgentAuthClient>>() else {
        return Ok(ConsentState::Unavailable);
    };
    let token = session_token().await?;
    let request = client
        .get(&authorization_id, &token)
        .await
        .map_err(|e| internal_error("consent: reading the authorization", format!("{e:#}")))?;
    Ok(match request {
        Some(r) => ConsentState::Ready(ConsentRequest {
            authorization_id,
            client_host: r.client_host(),
            redirect_host: r.redirect_host(),
            client_name: r.client_name,
            client_id: r.client_id,
            scopes: r.scopes,
            email: user.email,
        }),
        None => ConsentState::Gone,
    })
}

/// What each scope lets the client do, in the user's terms. Also used by the
/// connected-apps page.
pub(crate) fn describe_scope(scope: &str) -> &'static str {
    match scope {
        "read" => "Read and search your stories and prompts",
        "write" => "Create, edit, link, and delete your stories and prompts",
        "offline_access" => "Stay connected without asking again, until you disconnect it",
        _ => "An unrecognized permission",
    }
}

#[component]
pub fn Consent() -> impl IntoView {
    let query = use_query_map();
    let id = move || query.with(|q| q.get("authorization_id").unwrap_or_default());
    let had_error = move || query.with(|q| q.get("error").is_some());
    let state = Resource::new(id, |id| async move {
        if id.is_empty() {
            Ok(ConsentState::Gone)
        } else {
            load_consent(id).await
        }
    });

    view! {
        <div class="mx-auto max-w-md">
            <h1>"Connect an app"</h1>
            {move || had_error().then(|| view! {
                <Notice kind=NoticeKind::Error class="mt-4">{GENERIC_ERROR}</Notice>
            })}
            <Suspense fallback=move || view! { <p class=format!("{MUTED} mt-4")>"Loading…"</p> }>
                {move || Suspend::new(async move {
                    match state.await {
                        Ok(ConsentState::Ready(r)) => request_view(r).into_any(),
                        Ok(ConsentState::Gone) => view! {
                            <p class="mt-4">
                                "This connection request has expired or was already answered. "
                                "Go back to the app and start connecting again."
                            </p>
                        }.into_any(),
                        Ok(ConsentState::Unavailable) => view! {
                            <p class="mt-4">"Connecting apps isn't available on this server."</p>
                        }.into_any(),
                        Err(_) => view! {
                            <Notice kind=NoticeKind::Error class="mt-4">{GENERIC_ERROR}</Notice>
                        }.into_any(),
                    }
                })}
            </Suspense>
        </div>
    }
}

fn request_view(r: ConsentRequest) -> impl IntoView {
    // The name is the client's own claim; the host is what's verified.
    let title = r
        .client_name
        .clone()
        .unwrap_or_else(|| r.client_host.clone());
    view! {
        <div class=format!("{CARD} mt-4 space-y-4")>
            <p>
                <strong>{title}</strong>
                " wants to access your Heptapedal account."
            </p>
            <dl class="space-y-2 text-sm">
                <div>
                    <dt class=MUTED>"App (verified by its address)"</dt>
                    <dd><strong>{r.client_host}</strong></dd>
                    <dd class=format!("{MUTED} break-all")>{r.client_id}</dd>
                </div>
                <div>
                    <dt class=MUTED>"After you decide, you'll return to"</dt>
                    <dd><strong>{r.redirect_host}</strong></dd>
                </div>
                <div>
                    <dt class=MUTED>"Account"</dt>
                    <dd>{r.email}</dd>
                </div>
            </dl>
            <div>
                <p class="text-sm font-medium">"It will be able to:"</p>
                <ul class="mt-1 list-disc pl-5 text-sm">
                    {r.scopes.iter().map(|s| view! { <li>{describe_scope(s)}</li> }).collect_view()}
                </ul>
            </div>
            <p class=MUTED>
                "Only allow this if you just started connecting this app yourself."
            </p>
            // A plain form: the answer is a redirect to the app's site, which
            // the browser follows natively (see the server's `auth::consent`).
            <form method="post" action="/oauth/consent/decision" class="flex justify-end gap-2">
                <input type="hidden" name="authorization_id" value=r.authorization_id/>
                <Button attr:r#type="submit" attr:name="decision" attr:value="deny">"Deny"</Button>
                <Button primary=true attr:r#type="submit" attr:name="decision" attr:value="approve">
                    "Allow"
                </Button>
            </form>
        </div>
    }
}
