//! What talknavi's window drives, without a window: the recorder and its sessions, the model's setup, and the
//! `transcribe` command (specs/014-talknavi-transcript/research.md, R1).

pub mod model_setup;
pub mod paths;
pub mod probe;
pub mod recorder;
pub mod transcribe;

/// The model the app uses (specs/014-talknavi-transcript/research.md, R5).
pub const DEFAULT_MODEL: &str = "large-v3-turbo";
