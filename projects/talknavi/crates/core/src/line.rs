//! Sources, speakers and transcript lines (specs/014-talknavi-transcript/data-model.md).

use time::OffsetDateTime;

/// Where audio comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    Microphone,
    ComputerAudio,
}

impl Source {
    pub const ALL: [Source; 2] = [Source::Microphone, Source::ComputerAudio];
}

/// The label on a line. A type of its own: later specs add finer labels for the other side without
/// adding sources.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Speaker {
    Me,
    Other,
}

impl Speaker {
    /// The label as written in the window and the transcript file.
    pub fn label(self) -> &'static str {
        match self {
            Speaker::Me => "me",
            Speaker::Other => "other",
        }
    }
}

impl From<Source> for Speaker {
    fn from(source: Source) -> Self {
        match source {
            Source::Microphone => Speaker::Me,
            Source::ComputerAudio => Speaker::Other,
        }
    }
}

/// What the window shows for one source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SourceState {
    /// No session.
    Off,
    /// Audio is arriving.
    Capturing,
    /// Opened, but no sound received yet.
    Waiting,
    /// The permission is known to be refused.
    NotPermitted,
    /// The device was lost or could not be opened.
    Failed(String),
}

/// A piece of recognised speech: the unit every consumer reads.
#[derive(Clone, Debug, PartialEq)]
pub struct TranscriptLine {
    /// When the speech began, in local time.
    pub started: OffsetDateTime,
    pub speaker: Speaker,
    /// Never empty, trimmed, and without line breaks.
    pub text: String,
    /// Counts from 1 within a session, in the order lines are completed.
    pub sequence: u64,
}

impl TranscriptLine {
    /// `None` when the text is empty once line breaks are turned into spaces and it is trimmed.
    pub fn new(
        started: OffsetDateTime,
        speaker: Speaker,
        text: &str,
        sequence: u64,
    ) -> Option<Self> {
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.is_empty() {
            return None;
        }
        Some(Self {
            started,
            speaker,
            text,
            sequence,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_source_maps_to_its_speaker() {
        assert_eq!(Speaker::from(Source::Microphone), Speaker::Me);
        assert_eq!(Speaker::from(Source::ComputerAudio), Speaker::Other);
        assert_eq!(Speaker::Me.label(), "me");
        assert_eq!(Speaker::Other.label(), "other");
    }

    #[test]
    fn an_empty_text_is_not_a_line() {
        let t = OffsetDateTime::UNIX_EPOCH;
        assert!(TranscriptLine::new(t, Speaker::Me, "", 1).is_none());
        assert!(TranscriptLine::new(t, Speaker::Me, " \n\t ", 1).is_none());
    }

    #[test]
    fn line_breaks_become_spaces_and_the_text_is_trimmed() {
        let t = OffsetDateTime::UNIX_EPOCH;
        let line = TranscriptLine::new(t, Speaker::Other, "  one\ntwo\r\n three  ", 7).unwrap();
        assert_eq!(line.text, "one two three");
        assert_eq!(line.sequence, 7);
        assert_eq!(line.speaker, Speaker::Other);
    }
}
