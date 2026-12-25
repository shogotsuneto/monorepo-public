//! Prepares what `tauri::generate_context!` embeds: the configuration and the window's permissions
//! (specs/014-talknavi-transcript/research.md, R2).

fn main() {
    // The shell is macOS-only for now; elsewhere the program is a stub and needs none of this.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        tauri_build::build();
    }
}
