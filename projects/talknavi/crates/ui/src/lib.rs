//! talknavi's window content: a Leptos app compiled to wasm and loaded by the shell's web view
//! (specs/014-talknavi-transcript/research.md, R2). It shows the lines the shell sends.
//!
//! Empty off wasm: the workspace's native builds and tools compile nothing here.

#![cfg(target_arch = "wasm32")]

mod probe;

use leptos::prelude::*;
use talknavi_view::{LINE_EVENT, LineView, READY_COMMAND};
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

/// The payload of an event, as the type both sides share.
fn payload<T: serde::de::DeserializeOwned>(event: &JsValue) -> Option<T> {
    let payload = js_sys::Reflect::get(event, &"payload".into()).ok()?;
    let json = js_sys::JSON::stringify(&payload).ok()?.as_string()?;
    serde_json::from_str(&json).ok()
}

/// Calls `handler` with each event of this name, for as long as the window exists.
async fn on<T: serde::de::DeserializeOwned + 'static>(
    event: &str,
    mut handler: impl FnMut(T) + 'static,
) -> Result<(), String> {
    let closure = Closure::<dyn FnMut(JsValue)>::new(move |event: JsValue| {
        if let Some(value) = payload::<T>(&event) {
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

#[component]
fn App() -> impl IntoView {
    let (lines, set_lines) = signal(Vec::<LineView>::new());
    let (problem, set_problem) = signal(None::<String>);

    leptos::task::spawn_local(async move {
        if let Err(problem) = on(LINE_EVENT, move |line: LineView| {
            set_lines.update(|lines| lines.push(line));
        })
        .await
        {
            return set_problem.set(Some(problem));
        }
        if let Err(error) = invoke(READY_COMMAND).await {
            set_problem.set(Some(format!("Cannot reach the app: {error:?}")));
        }
    });

    view! {
        <main>
            <Show when=move || problem.get().is_some()>
                <p class="problem">{move || problem.get()}</p>
            </Show>
            <probe::Probe />
            <ol class="lines">
                <For each=move || lines.get() key=|line| line.sequence let:line>
                    <li class=format!("line {}", line.speaker)>
                        <span class="time">{line.time.clone()}</span>
                        <span class="speaker">{line.speaker.clone()}</span>
                        <span class="text">{line.text.clone()}</span>
                    </li>
                </For>
            </ol>
        </main>
    }
}

/// Called by `boot.js` when the page has loaded the wasm.
#[wasm_bindgen]
pub fn start() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(App);
}
