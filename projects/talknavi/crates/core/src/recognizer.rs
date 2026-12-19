//! The recogniser's interface (specs/014-talknavi-transcript/contracts/parts.md). The engine can be
//! replaced behind it (research.md, R3).

/// Turns one utterance into text.
pub trait Recognizer: Send {
    /// 16 kHz mono samples of one utterance. `None` when the audio holds no speech.
    fn recognize(&mut self, samples: &[f32]) -> anyhow::Result<Option<String>>;
}

/// A closure is a recogniser: what tests and checks use in place of a model.
impl<F> Recognizer for F
where
    F: FnMut(&[f32]) -> anyhow::Result<Option<String>> + Send,
{
    fn recognize(&mut self, samples: &[f32]) -> anyhow::Result<Option<String>> {
        self(samples)
    }
}
