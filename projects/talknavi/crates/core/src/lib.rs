//! talknavi's core: the types every part shares, the line stream that joins the parts, the cutting
//! of audio into utterances, and the transcript file. No audio device, no model, no window
//! (specs/014-talknavi-transcript/research.md, R1).

pub mod brief;
pub mod cutter;
pub mod line;
pub mod pipeline;
pub mod recognizer;
pub mod resample;
pub mod stream;
pub mod transcript_file;

pub use brief::brief;
pub use line::{Source, SourceState, Speaker, TranscriptLine};
pub use recognizer::Recognizer;
pub use stream::LineStream;

/// The sample rate the cutter and the recogniser work at.
pub const SAMPLE_RATE: u32 = 16_000;
