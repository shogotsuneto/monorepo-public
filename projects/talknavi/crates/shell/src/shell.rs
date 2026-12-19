//! The Tauri side. For now the smallest thing that proves the window and the sound: it opens, stays
//! on top, shows a line the program sends, and runs the probe.

use std::sync::atomic::{AtomicBool, Ordering};

use talknavi_view::{LINE_EVENT, LineView, PROBE_EVENT};
use tauri::{Emitter, Manager};

/// True while a probe runs: a second one would open the same devices again.
struct Probing(AtomicBool);

/// The window calls this once it listens (`talknavi_view::READY_COMMAND`).
#[tauri::command]
fn ready(app: tauri::AppHandle) -> Result<(), String> {
    let line = LineView {
        sequence: 1,
        time: "00:00:00".into(),
        speaker: "me".into(),
        text: "The window works: this line came from the program. 日本語も表示できます。".into(),
    };
    app.emit(LINE_EVENT, line)
        .map_err(|error| error.to_string())?;
    // `open talknavi.app --args probe` (contracts/parts.md).
    if std::env::args().skip(1).any(|argument| argument == "probe") {
        probe(app);
    }
    Ok(())
}

/// Opens both sources for ten seconds and tells the window their levels and states
/// (`talknavi_view::PROBE_COMMAND`).
#[tauri::command]
fn probe(app: tauri::AppHandle) {
    if app.state::<Probing>().0.swap(true, Ordering::SeqCst) {
        return;
    }
    // A thread of its own: the probe sleeps between its reports.
    std::thread::spawn(move || {
        talknavi_app::probe::run_on_devices(&mut |view| {
            let _ = app.emit(PROBE_EVENT, view);
        });
        app.state::<Probing>().0.store(false, Ordering::SeqCst);
    });
}

pub fn run() {
    tauri::Builder::default()
        .manage(Probing(AtomicBool::new(false)))
        .invoke_handler(tauri::generate_handler![ready, probe])
        .run(tauri::generate_context!())
        .expect("talknavi could not start");
}
