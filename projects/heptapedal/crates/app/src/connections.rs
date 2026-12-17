//! Connected apps (`/connections`, issue #84): the MCP clients the user has
//! let in through OAuth (e.g. ChatGPT), and a way to disconnect each.
//!
//! The grants live on the agent authorization server; [`load_connections`]
//! and [`disconnect`] reach them through `hepta_core::agent_auth` with the
//! user's own session token. The counterpart for header-based clients is
//! `/tokens` (personal access tokens): two independent ways to give an agent
//! access, so each page links to the other, and revoking on one doesn't touch
//! the other.

use leptos::form::ActionForm;
use leptos::prelude::*;
use uuid::Uuid;

use crate::consent::describe_scope;
use crate::ui::{Button, CARD, GENERIC_ERROR, MUTED, Notice, NoticeKind};

/// A connected app as the page shows it.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct ConnectionView {
    pub id: Uuid,
    /// Self-asserted by the client; shown next to `client_host`.
    pub client_name: Option<String>,
    pub client_host: String,
    pub client_id: String,
    pub scopes: Vec<String>,
    pub connected: String,
    pub last_used: String,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub enum ConnectionsState {
    Ready(Vec<ConnectionView>),
    /// OAuth for `/mcp` isn't configured on this deployment.
    Unavailable,
}

/// The signed-in user's connected apps.
#[server]
pub async fn load_connections() -> Result<ConnectionsState, ServerFnError> {
    use std::sync::Arc;

    use hepta_core::agent_auth::AgentAuthClient;

    use crate::session::{internal_error, session_token};

    let Some(client) = use_context::<Arc<AgentAuthClient>>() else {
        return Ok(ConnectionsState::Unavailable);
    };
    let token = session_token().await?;
    let grants = client
        .grants(&token)
        .await
        .map_err(|e| internal_error("connections: listing grants", format!("{e:#}")))?;
    Ok(ConnectionsState::Ready(
        grants
            .into_iter()
            .map(|g| ConnectionView {
                id: g.id,
                client_host: g.client_host(),
                connected: g.created_date(),
                last_used: g.last_used_date(),
                client_name: g.client_name,
                client_id: g.client_id,
                scopes: g.scope.split(' ').map(str::to_string).collect(),
            })
            .collect(),
    ))
}

/// Disconnect one of the signed-in user's apps.
#[server]
pub async fn disconnect(id: Uuid) -> Result<(), ServerFnError> {
    use std::sync::Arc;

    use hepta_core::agent_auth::AgentAuthClient;

    use crate::session::{internal_error, session_token};

    let client = use_context::<Arc<AgentAuthClient>>()
        .ok_or_else(|| internal_error("connections: disconnect", "OAuth is off"))?;
    let token = session_token().await?;
    // Already gone counts as done: the page just refreshes.
    client
        .revoke_grant(&token, id)
        .await
        .map_err(|e| internal_error("connections: revoking a grant", format!("{e:#}")))?;
    Ok(())
}

#[component]
pub fn Connections() -> impl IntoView {
    let disconnect = ServerAction::<Disconnect>::new();
    let state = Resource::new(
        move || disconnect.version().get(),
        |_| async move { load_connections().await },
    );

    view! {
        <h1>"Connected apps"</h1>
        <p class=format!("{MUTED} mt-1")>
            "Apps that signed in to your account through OAuth, such as ChatGPT. "
            "Clients you give a token to, such as Claude Code, are on "
            <a href="/tokens">"Personal access tokens"</a>" instead."
        </p>

        {move || disconnect.value().get().and_then(|r| r.err()).map(|_| view! {
            <Notice kind=NoticeKind::Error class="mt-4">{GENERIC_ERROR}</Notice>
        })}

        <Suspense fallback=move || view! { <p class=format!("{MUTED} mt-4")>"Loading…"</p> }>
            {move || Suspend::new(async move {
                match state.await {
                    Ok(ConnectionsState::Ready(list)) if list.is_empty() => view! {
                        <p class=format!("{MUTED} mt-4")>"No connected apps."</p>
                    }.into_any(),
                    Ok(ConnectionsState::Ready(list)) => view! {
                        <ul class="mt-4 space-y-2">
                            {list.into_iter().map(|c| connection_view(c, disconnect)).collect_view()}
                        </ul>
                        <p class=format!("{MUTED} mt-4")>
                            "Disconnecting stops the app at once from getting new access. Access "
                            "it already holds runs out within 10 minutes."
                        </p>
                    }.into_any(),
                    Ok(ConnectionsState::Unavailable) => view! {
                        <p class="mt-4">"Connecting apps isn't available on this server."</p>
                    }.into_any(),
                    Err(_) => view! {
                        <Notice kind=NoticeKind::Error class="mt-4">{GENERIC_ERROR}</Notice>
                    }.into_any(),
                }
            })}
        </Suspense>
    }
}

fn connection_view(c: ConnectionView, disconnect: ServerAction<Disconnect>) -> impl IntoView {
    // The name is the client's own claim; the host is what's verified, so it
    // goes next to a name, or is the title when there is none.
    let (title, host) = match c.client_name {
        Some(name) => (name, Some(c.client_host)),
        None => (c.client_host, None),
    };
    let id = c.id.to_string();
    view! {
        <li class=format!("{CARD} flex items-start justify-between gap-3")>
            <div class="min-w-0 space-y-1">
                <div>
                    <strong>{title}</strong>
                    {host.map(|h| view! { " " <span class=MUTED>{h}</span> })}
                </div>
                <ul class="list-disc pl-5 text-sm">
                    {c.scopes.iter().map(|s| view! { <li>{describe_scope(s)}</li> }).collect_view()}
                </ul>
                <div class=format!("{MUTED} text-sm")>
                    "connected "{c.connected}" · last used "{c.last_used}
                </div>
                <div class=format!("{MUTED} break-all text-xs")>{c.client_id}</div>
            </div>
            <ActionForm action=disconnect>
                <input type="hidden" name="id" value=id/>
                <Button attr:r#type="submit" class="shrink-0">"Disconnect"</Button>
            </ActionForm>
        </li>
    }
}
