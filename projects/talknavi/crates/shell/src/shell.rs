//! The Tauri side. For now the smallest thing that proves the window: it opens, stays on top, and
//! shows a line the program sends.

use talknavi_view::{LINE_EVENT, LineView};
use tauri::Emitter;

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
        .map_err(|error| error.to_string())
}

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![ready])
        .run(tauri::generate_context!())
        .expect("talknavi could not start");
}
