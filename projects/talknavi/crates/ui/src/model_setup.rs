//! The speech model: on the first use its download, said before it happens; then its loading (specs/014-talknavi-transcript/spec.md, FR-019).

use leptos::prelude::*;
use talknavi_view::state::AGREE_DOWNLOAD_COMMAND;
use talknavi_view::{AppView, ModelStatus};

use crate::call;

#[component]
pub fn ModelSetup(
    state: RwSignal<AppView>,
    take: impl Fn(AppView) + Copy + Send + Sync + 'static,
    problem: RwSignal<Option<String>>,
) -> impl IntoView {
    let first = move || state.with(|s| s.model.clone());
    let status = move || state.with(|s| s.model.state);
    let agree = move |_| {
        leptos::task::spawn_local(async move {
            match call::<AppView>(AGREE_DOWNLOAD_COMMAND).await {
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
            f.name, f.megabytes, f.from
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
        <Show when=move || {
            matches!(status(), ModelStatus::NeedsModel | ModelStatus::DownloadFailed)
        }>
            <section class="first-use">
                <p>{what}</p>
                <Show when=move || status() == ModelStatus::DownloadFailed>
                    <p class="problem">
                        "The download did not finish: "
                        {move || first().reason}
                        ". What was received is kept."
                    </p>
                </Show>
                <p>{already}</p>
                <button on:click=agree>
                    {move || {
                        if status() == ModelStatus::DownloadFailed { "Try again" } else { "Download" }
                    }}
                </button>
            </section>
        </Show>
        <Show when=move || status() == ModelStatus::Downloading>
            <section class="first-use">
                <p>
                    {move || {
                        let f = first();
                        format!(
                            "Downloading {}: {} of {} MB",
                            f.name, f.done_megabytes, f.megabytes
                        )
                    }}
                </p>
                <progress
                    max=move || first().megabytes.to_string()
                    value=move || first().done_megabytes.to_string()
                ></progress>
            </section>
        </Show>
        <Show when=move || status() == ModelStatus::Loading>
            <p class="note">"Loading the speech model…"</p>
        </Show>
        <Show when=move || first().note.is_some()>
            <p class="note">{move || first().note}</p>
        </Show>
        <Show when=move || status() == ModelStatus::LoadFailed>
            <p class="problem">
                "The speech model could not be loaded: " {move || first().reason}
            </p>
        </Show>
    }
}
