//! What talknavi's window drives, without a window: the session, the first-use steps, and the
//! `transcribe` command (specs/014-talknavi-transcript/research.md, R1).

pub mod first_use;
pub mod paths;
pub mod probe;
pub mod session;
pub mod transcribe;

/// The model the app uses (specs/014-talknavi-transcript/research.md, R5).
pub const DEFAULT_MODEL: &str = "large-v3-turbo";
