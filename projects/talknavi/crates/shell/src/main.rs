//! talknavi's program: opens the window and connects it to the app
//! (specs/014-talknavi-transcript/research.md, R2).

#[cfg(target_os = "macos")]
mod shell;

fn main() {
    #[cfg(target_os = "macos")]
    shell::run();
    #[cfg(not(target_os = "macos"))]
    {
        eprintln!("talknavi's window runs on macOS only for now.");
        std::process::exit(1);
    }
}
