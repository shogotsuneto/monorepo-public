//! Speech recognition for talknavi: Whisper behind core's `Recognizer`, and the model's download.
//! The download is the only network code in the project
//! (specs/014-talknavi-transcript/research.md, R3 and R6).

pub mod mel;
pub mod model;
pub mod whisper;

pub use whisper::{Compute, Heard, Whisper};
