//! Where talknavi keeps its files (specs/014-talknavi-transcript/research.md, R6).

use std::path::PathBuf;

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .map(PathBuf::from)
}

/// The folder for all models: `~/Library/Application Support/talknavi/models` on macOS; elsewhere
/// under `$XDG_DATA_HOME`, or `~/.local/share`.
pub fn models() -> Option<PathBuf> {
    let data = if cfg!(target_os = "macos") {
        home()?.join("Library/Application Support")
    } else {
        match std::env::var_os("XDG_DATA_HOME").filter(|dir| !dir.is_empty()) {
            Some(dir) => PathBuf::from(dir),
            None => home()?.join(".local/share"),
        }
    };
    Some(data.join("talknavi/models"))
}

/// The folder of the transcript files: `~/Documents/talknavi`
/// (specs/014-talknavi-transcript/contracts/transcript-file.md).
pub fn transcripts() -> Option<PathBuf> {
    Some(home()?.join("Documents/talknavi"))
}
