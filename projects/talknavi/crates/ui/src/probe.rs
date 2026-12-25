//! The probe's view: a button, and for each source its level and state while the probe runs
//! (specs/014-talknavi-transcript/contracts/parts.md).

use leptos::prelude::*;
use talknavi_view::{AppView, PROBE_COMMAND, PROBE_EVENT, ProbeView, SourceStatus, SourceView};

use crate::{invoke, on};

/// The state in words.
fn words(source: &SourceView) -> String {
    let state = match source.state {
        SourceStatus::Capturing => "sound received",
        SourceStatus::Waiting => "no sound received yet",
        SourceStatus::NotPermitted => "not permitted",
        SourceStatus::Failed => "failed",
        SourceStatus::Off => "off",
    };
    match &source.reason {
        Some(reason) => format!("{state}: {reason}"),
        None => state.to_string(),
    }
}

/// A level for the eye: quiet speech is a few hundredths of full scale.
pub(crate) fn shown(level: f32) -> f64 {
    f64::from(level.clamp(0.0, 1.0).sqrt())
}

#[component]
pub fn Probe(state: RwSignal<AppView>) -> impl IntoView {
    let (probe, set_probe) = signal(None::<ProbeView>);
    let (problem, set_problem) = signal(None::<String>);

    leptos::task::spawn_local(async move {
        if let Err(problem) = on(PROBE_EVENT, move |view: ProbeView| {
            set_probe.set(Some(view))
        })
        .await
        {
            set_problem.set(Some(problem));
        }
    });
    let start = move |_| {
        leptos::task::spawn_local(async move {
            if let Err(error) = invoke(PROBE_COMMAND).await {
                set_problem.set(Some(format!("Cannot start the probe: {error:?}")));
            }
        });
    };
    // The app knows whether the devices are free; the probe's own events say how long is left.
    let running = move || probe.get().is_some_and(|p| p.left > 0);
    let refused = move || running() || !state.with(AppView::can_probe);

    view! {
        <section class="probe">
            <button on:click=start disabled=refused>
                {move || match probe.get() {
                    Some(p) if p.left > 0 => format!("Probing: {} s left", p.left),
                    _ => "Probe the microphone and the computer's audio (10 s)".to_string(),
                }}
            </button>
            <Show when=move || problem.get().is_some()>
                <p class="problem">{move || problem.get()}</p>
            </Show>
            <ul class="sources">
                <For
                    each=move || probe.get().map(|p| p.sources).unwrap_or_default()
                    // The whole row is drawn again when anything in it changes.
                    key=|source| format!("{source:?}")
                    let:source
                >
                    <li class=format!("source {}", source.state.name())>
                        <span class="name">{source.source.name()}</span>
                        <meter min="0" max="1" value=shown(source.level)></meter>
                        <span class="peak">{format!("loudest {:.3}", source.peak)}</span>
                        <span class="state">{words(&source)}</span>
                    </li>
                </For>
            </ul>
        </section>
    }
}
