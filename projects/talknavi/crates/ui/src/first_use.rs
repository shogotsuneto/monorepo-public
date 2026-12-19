//! What stands between the person and Start the first time: the model's download, said before it
//! happens (specs/014-talknavi-transcript/spec.md, FR-019).

use leptos::prelude::*;
use talknavi_view::SessionView;
use talknavi_view::state::AGREE_DOWNLOAD_COMMAND;

use crate::call;

#[component]
pub fn FirstUse(
    session: RwSignal<SessionView>,
    take: impl Fn(SessionView) + Copy + Send + Sync + 'static,
    problem: RwSignal<Option<String>>,
) -> impl IntoView {
    let first = move || session.with(|s| s.first_use.clone());
    let step = move || session.with(|s| s.first_use.step.clone());
    let agree = move |_| {
        leptos::task::spawn_local(async move {
            match call::<SessionView>(AGREE_DOWNLOAD_COMMAND).await {
                Ok(view) => take(view),
                Err(error) => problem.set(Some(error)),
            }
        });
    };
    let what = move || {
        let f = first();
        format!(
            "talknavi turns speech into text on this Mac, with a speech model it downloads once: \
             {} ({} MB) from {}. Nothing you say is sent anywhere, and no account is needed.",
            f.model, f.megabytes, f.from
        )
    };
    let already = move || {
        let f = first();
        (f.done_megabytes > 0).then(|| {
            format!(
                "{} MB are already here; the download continues from there.",
                f.done_megabytes
            )
        })
    };

    view! {
        <Show when=move || matches!(step().as_str(), "needs_model" | "download_failed")>
            <section class="first-use">
                <p>{what}</p>
                <Show when=move || step() == "download_failed">
                    <p class="problem">
                        "The download did not finish: "
                        {move || first().reason}
                        ". What was received is kept."
                    </p>
                </Show>
                <p>{already}</p>
                <button on:click=agree>
                    {move || {
                        if step() == "download_failed" { "Try again" } else { "Download" }
                    }}
                </button>
            </section>
        </Show>
        <Show when=move || step() == "downloading">
            <section class="first-use">
                <p>
                    {move || {
                        let f = first();
                        format!(
                            "Downloading {}: {} of {} MB",
                            f.model, f.done_megabytes, f.megabytes
                        )
                    }}
                </p>
                <progress
                    max=move || first().megabytes.to_string()
                    value=move || first().done_megabytes.to_string()
                ></progress>
            </section>
        </Show>
        <Show when=move || step() == "loading">
            <p class="note">"Loading the speech model…"</p>
        </Show>
        <Show when=move || step() == "load_failed">
            <p class="problem">
                "The speech model could not be loaded: " {move || first().reason}
            </p>
        </Show>
    }
}
