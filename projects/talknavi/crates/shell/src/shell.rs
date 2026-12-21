//! The Tauri side: carries the window's commands to the app and the app's lines and states to the
//! window (specs/014-talknavi-transcript/contracts/parts.md). It decides nothing.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use talknavi_app::model_setup::{self, ModelSetup};
use talknavi_app::recorder::{self, Notice, Recorder};
use talknavi_view::state::STATE_EVENT;
use talknavi_view::{AppView, LINE_EVENT, PROBE_EVENT};
use tauri::{Emitter, Manager};

struct App {
    recorder: Recorder,
    model: ModelSetup,
    /// True while a probe runs: a second one would open the same devices again.
    probing: AtomicBool,
}

/// The window calls this once it listens (`talknavi_view::READY_COMMAND`).
#[tauri::command]
fn ready(app: tauri::AppHandle) -> AppView {
    // `open talknavi.app --args probe` (contracts/parts.md).
    if std::env::args().skip(1).any(|argument| argument == "probe") {
        probe(app.clone());
    }
    app.state::<App>().recorder.view()
}

#[tauri::command]
fn state(app: tauri::State<App>) -> AppView {
    app.recorder.view()
}

#[tauri::command]
fn start(app: tauri::State<App>) -> AppView {
    // The probe holds the devices while it runs.
    if app.probing.load(Ordering::SeqCst) {
        return app.recorder.view();
    }
    app.recorder.start()
}

#[tauri::command]
fn stop(app: tauri::State<App>) -> AppView {
    app.recorder.stop()
}

#[tauri::command]
fn agree_download(app: tauri::State<App>) -> AppView {
    app.model.agree();
    app.recorder.view()
}

/// Shows the transcript file in the Finder.
#[tauri::command]
fn reveal(app: tauri::State<App>) -> Result<(), String> {
    let Some(file) = app.recorder.view().file else {
        return Ok(());
    };
    std::process::Command::new("/usr/bin/open")
        .arg("-R")
        .arg(file)
        .status()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

/// Opens both sources for ten seconds and tells the window their levels and states
/// (`talknavi_view::PROBE_COMMAND`). Not during a session: the session holds the devices.
#[tauri::command]
fn probe(app: tauri::AppHandle) {
    let state = app.state::<App>();
    if state.recorder.view().session != "idle" || state.probing.swap(true, Ordering::SeqCst) {
        return;
    }
    // A thread of its own: the probe sleeps between its reports.
    std::thread::spawn(move || {
        talknavi_app::probe::run_on_devices(&mut |view| {
            let _ = app.emit(PROBE_EVENT, view);
        });
        app.state::<App>().probing.store(false, Ordering::SeqCst);
    });
}

pub fn run() {
    // Before any other thread exists (see `local_clock`).
    let clock = recorder::local_clock();
    tauri::Builder::default()
        .setup(move |app| {
            let handle = app.handle().clone();
            let notify = Arc::new(move |notice: Notice| {
                let _ = match notice {
                    Notice::Line(line) => handle.emit(LINE_EVENT, line),
                    Notice::State(view) => handle.emit(STATE_EVENT, view),
                };
            });
            // Without a home folder the file cannot be written, and the session says so.
            let transcripts = talknavi_app::paths::transcripts().unwrap_or_default();
            let recorder = Recorder::new(recorder::device_world(clock, transcripts, notify));
            let model = ModelSetup::new(recorder.clone(), model_setup::device_model_world());
            model.begin();

            // Levels, failures and the file reach the window a few times a second.
            let ticking = recorder.clone();
            std::thread::spawn(move || {
                loop {
                    std::thread::sleep(Duration::from_millis(200));
                    ticking.tick();
                }
            });
            app.manage(App {
                recorder,
                model,
                probing: AtomicBool::new(false),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            ready,
            state,
            start,
            stop,
            agree_download,
            reveal,
            probe
        ])
        .run(tauri::generate_context!())
        .expect("talknavi could not start");
}
