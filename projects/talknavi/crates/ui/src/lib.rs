//! talknavi's window content: a Leptos app compiled to wasm and loaded by the shell's web view
//! (specs/014-talknavi-transcript/research.md, R2). It has no logic of its own: it sends commands
//! and shows what the app tells it (contracts/parts.md). What it keeps, which lines it holds and
//! whether it follows the newest, is `talknavi_view::Lines`, tested off the browser.
//!
//! Empty off wasm: the workspace's native builds and tools compile nothing here.

#![cfg(target_arch = "wasm32")]

mod model_setup;
mod probe;

use leptos::prelude::*;
use talknavi_view::state::{
    RETRY_FILE_COMMAND, REVEAL_COMMAND, START_COMMAND, STATE_EVENT, STOP_COMMAND,
};
use talknavi_view::{
    AppView, LINE_EVENT, LineView, Lines, Phase, READY_COMMAND, SourceStatus, status_text,
};
use wasm_bindgen::prelude::*;

// Tauri's script API, present in the page because the shell sets `withGlobalTauri`.
#[wasm_bindgen]
extern "C" {
    /// Calls `handler` with `{ event, id, payload }` for each event of this name.
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "event"], catch)]
    async fn listen(event: &str, handler: &Closure<dyn FnMut(JsValue)>)
    -> Result<JsValue, JsValue>;

    /// Calls a command of the shell.
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], catch)]
    async fn invoke(command: &str) -> Result<JsValue, JsValue>;
}

/// A value from the shell, as the type both sides share.
fn read<T: serde::de::DeserializeOwned>(value: &JsValue) -> Option<T> {
    let json = js_sys::JSON::stringify(value).ok()?.as_string()?;
    serde_json::from_str(&json).ok()
}

/// Calls `handler` with each event of this name, for as long as the window exists.
async fn on<T: serde::de::DeserializeOwned + 'static>(
    event: &str,
    mut handler: impl FnMut(T) + 'static,
) -> Result<(), String> {
    let closure = Closure::<dyn FnMut(JsValue)>::new(move |event: JsValue| {
        let payload = js_sys::Reflect::get(&event, &"payload".into()).ok();
        if let Some(value) = payload.as_ref().and_then(read::<T>) {
            handler(value);
        }
    });
    match listen(event, &closure).await {
        Ok(_) => {
            closure.forget();
            Ok(())
        }
        Err(error) => Err(format!("Cannot listen to the app: {error:?}")),
    }
}

/// Calls a command and reads its reply.
async fn call<T: serde::de::DeserializeOwned>(command: &str) -> Result<T, String> {
    let reply = invoke(command)
        .await
        .map_err(|error| format!("The app did not answer \"{command}\": {error:?}"))?;
    read(&reply).ok_or_else(|| format!("The app's answer to \"{command}\" was not understood."))
}

/// How close to the end counts as "at the newest line", in pixels.
const NEAR: i32 = 12;

#[component]
fn App() -> impl IntoView {
    let state = RwSignal::new(AppView::default());
    let lines = RwSignal::new(Lines::default());
    let problem = RwSignal::new(None::<String>);
    let list = NodeRef::<leptos::html::Ol>::new();

    let take = move |view: AppView| {
        lines.update(|lines| lines.phase(view.phase));
        state.set(view);
    };
    // A command's reply is the new state; a failure to reach the app is shown.
    let send = move |command: &'static str| {
        leptos::task::spawn_local(async move {
            match call::<AppView>(command).await {
                Ok(view) => take(view),
                Err(error) => problem.set(Some(error)),
            }
        });
    };

    leptos::task::spawn_local(async move {
        let listening = async {
            on(LINE_EVENT, move |line: LineView| {
                lines.update(|lines| lines.add(line));
            })
            .await?;
            on(STATE_EVENT, take).await
        };
        if let Err(error) = listening.await {
            return problem.set(Some(error));
        }
        send(READY_COMMAND);
    });

    // The newest line stays visible while the window follows. `lines` is one signal: this runs
    // again on any change to it (a line added, following switched on), not only when `following`
    // changes. That is what brings each new line into view.
    Effect::new(move |_| {
        let following = lines.with(|lines| lines.following);
        if following && let Some(list) = list.get() {
            request_animation_frame(move || list.set_scroll_top(list.scroll_height()));
        }
    });
    let scrolled = move |_| {
        if let Some(list) = list.get() {
            let at_newest = list.scroll_top() + list.client_height() >= list.scroll_height() - NEAR;
            if lines.with_untracked(|lines| lines.following) != at_newest {
                lines.update(|lines| lines.scrolled(at_newest));
            }
        }
    };

    let idle = move || state.with(|s| s.phase == Phase::Idle);
    let notes = move || {
        state.with(|s| {
            if s.phase == Phase::Idle {
                // Before Start only what is already known is said: a refused microphone.
                s.sources
                    .iter()
                    .filter(|source| source.state == SourceStatus::NotPermitted)
                    .filter_map(status_text)
                    .collect::<Vec<_>>()
            } else {
                s.sources.iter().filter_map(status_text).collect()
            }
        })
    };

    view! {
        <header>
            <Show
                when=move || state.with(AppView::can_stop)
                fallback=move || {
                    view! {
                        <button
                            class="start"
                            disabled=move || !state.with(AppView::can_start)
                            on:click=move |_| send(START_COMMAND)
                        >
                            {move || {
                                match state.with(|s| s.phase) {
                                    Phase::Starting => "Starting…",
                                    Phase::Finishing => "Finishing…",
                                    _ => "Start",
                                }
                            }}
                        </button>
                    }
                }
            >
                <button class="stop" on:click=move |_| send(STOP_COMMAND)>
                    "Stop"
                </button>
            </Show>
            <ul class="meters">
                <For
                    each=move || state.with(|s| s.sources.clone())
                    key=|source| format!("{source:?}")
                    let:source
                >
                    <li class=format!("meter {}", source.state.name())>
                        <span>{source.speaker.clone()}</span>
                        <meter min="0" max="1" value=probe::shown(source.level)></meter>
                    </li>
                </For>
            </ul>
        </header>

        <Show when=move || problem.get().is_some()>
            <p class="problem">{move || problem.get()}</p>
        </Show>
        <Show when=move || state.with(|s| s.failure.is_some())>
            <p class="problem">{move || state.with(|s| s.failure.clone())}</p>
        </Show>
        <Show when=move || state.with(|s| s.file_failure.is_some())>
            <p class="problem">
                {move || state.with(|s| s.file_failure.clone())}
                <Show when=move || state.with(|s| s.unsaved > 0)>
                    " " <button on:click=move |_| send(RETRY_FILE_COMMAND)>"Try again"</button>
                </Show>
            </p>
        </Show>
        <model_setup::ModelSetup state=state take=take problem=problem />
        <For each=notes key=|note| note.clone() let:note>
            <p class="note">{note}</p>
        </For>

        <ol class="lines" node_ref=list on:scroll=scrolled>
            <For each=move || lines.with(|l| l.lines.clone()) key=|line| line.sequence let:line>
                <li class=format!("line {}", line.speaker)>
                    <span class="time">{line.time.clone()}</span>
                    <span class="speaker">{line.speaker.clone()}</span>
                    <span class="text">{line.text.clone()}</span>
                </li>
            </For>
        </ol>
        <Show when=move || !lines.with(|l| l.following)>
            <button class="jump" on:click=move |_| lines.update(Lines::jump)>
                "Jump to newest"
            </button>
        </Show>

        <footer>
            <Show when=move || state.with(|s| s.file.is_some())>
                <p class="file">
                    <span>
                        {move || {
                            if idle() { "Saved: " } else { "Saving to: " }
                        }} {move || state.with(|s| s.file.clone())}
                    </span>
                    <button on:click=move |_| {
                        leptos::task::spawn_local(async move {
                            if let Err(error) = invoke(REVEAL_COMMAND).await {
                                problem.set(Some(format!("Cannot show the file: {error:?}")));
                            }
                        });
                    }>"Show in Finder"</button>
                </p>
            </Show>
            <Show when=idle>
                <details class="tools">
                    <summary>"Check the sound"</summary>
                    <probe::Probe state=state />
                </details>
            </Show>
        </footer>
    }
}

/// Called by `boot.js` when the page has loaded the wasm.
#[wasm_bindgen]
pub fn start() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(App);
}
