//! What the window is told about the session, and the window's own state: which lines it holds and
//! whether it follows the newest (specs/014-talknavi-transcript/data-model.md: `SessionView`,
//! `following`). Plain data and plain functions, so that they are tested off the browser.

use serde::{Deserialize, Serialize};

use crate::{LineView, SourceView};

/// The event that carries a `SessionView`, and the command that asks for one.
pub const STATE_EVENT: &str = "state";
pub const STATE_COMMAND: &str = "state";
/// Commands of the window; each replies with the new `SessionView`.
pub const START_COMMAND: &str = "start";
pub const STOP_COMMAND: &str = "stop";
pub const AGREE_DOWNLOAD_COMMAND: &str = "agree_download";
/// Shows the transcript file in the file manager.
pub const REVEAL_COMMAND: &str = "reveal";

/// The session as the window shows it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SessionView {
    /// `idle`, `running` or `finishing` (Stop was pressed; the last lines are still being written).
    pub session: String,
    pub sources: Vec<SourceView>,
    pub first_use: FirstUseView,
    /// The transcript file of the current or the last session, once it has a line.
    pub file: Option<String>,
    /// At most one failure, in plain words.
    pub failure: Option<String>,
}

/// What stands between the person and Start.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FirstUseView {
    /// `needs_model`, `downloading`, `download_failed`, `loading`, `load_failed` or `ready`.
    pub step: String,
    pub model: String,
    /// Where the model comes from.
    pub from: String,
    pub megabytes: u64,
    pub done_megabytes: u64,
    pub reason: Option<String>,
}

impl SessionView {
    pub fn can_start(&self) -> bool {
        self.session == "idle" && self.first_use.step == "ready"
    }

    pub fn can_stop(&self) -> bool {
        self.session == "running"
    }
}

/// What the window says about a source during a session; nothing when there is nothing to say.
pub fn status_text(source: &SourceView) -> Option<String> {
    let microphone = source.source == "microphone";
    let speaker = if microphone { "me" } else { "other" };
    match source.state.as_str() {
        "waiting" if microphone => Some("me: no sound from the microphone yet.".into()),
        // macOS does not tell an app that this permission was refused: a refused source is
        // silent, like a computer that plays nothing (FR-020).
        "waiting" => Some(
            "other: no sound received from the computer yet. If something is playing, allow \
             talknavi under System Settings > Privacy & Security > Screen & System Audio Recording \
             > System Audio Recording Only, then start again."
                .into(),
        ),
        "not_permitted" if microphone => Some(
            "me is not transcribed: talknavi is not allowed to use the microphone. Allow it under \
             System Settings > Privacy & Security > Microphone, then start again."
                .into(),
        ),
        "not_permitted" => Some(
            "other is not transcribed: talknavi is not allowed to record the computer's audio. \
             Allow it under System Settings > Privacy & Security > Screen & System Audio \
             Recording, then start again."
                .into(),
        ),
        "failed" => Some(format!(
            "{speaker} is not transcribed: {}",
            source.reason.as_deref().unwrap_or("the source stopped")
        )),
        _ => None,
    }
}

/// The lines the window holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Lines {
    pub lines: Vec<LineView>,
    /// True while the newest line is kept visible; false once the person scrolled back.
    pub following: bool,
    session: String,
}

impl Default for Lines {
    fn default() -> Self {
        Self {
            lines: Vec::new(),
            following: true,
            session: "idle".into(),
        }
    }
}

impl Lines {
    /// A line arrived. Lines come in order; one that is not after the last is not added twice.
    pub fn add(&mut self, line: LineView) {
        if self
            .lines
            .last()
            .is_none_or(|last| last.sequence < line.sequence)
        {
            self.lines.push(line);
        }
    }

    /// The session's state changed: a new session starts with an empty window, and the lines of
    /// the last one stay until then.
    pub fn session(&mut self, state: &str) {
        if state == "running" && self.session == "idle" {
            self.lines.clear();
            self.following = true;
        }
        self.session = state.into();
    }

    /// The person scrolled: following stops away from the newest line and resumes at it.
    pub fn scrolled(&mut self, at_newest: bool) {
        self.following = at_newest;
    }

    /// "Jump to newest".
    pub fn jump(&mut self) {
        self.following = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(sequence: u64) -> LineView {
        LineView {
            sequence,
            time: "14:00:00".into(),
            speaker: "me".into(),
            text: format!("line {sequence}"),
        }
    }

    fn source(source: &str, state: &str, reason: Option<&str>) -> SourceView {
        SourceView {
            source: source.into(),
            state: state.into(),
            reason: reason.map(Into::into),
            level: 0.0,
            peak: 0.0,
        }
    }

    #[test]
    fn lines_are_added_in_order_and_not_twice() {
        let mut lines = Lines::default();
        lines.add(line(1));
        lines.add(line(2));
        lines.add(line(2));
        lines.add(line(3));
        let sequences: Vec<u64> = lines.lines.iter().map(|l| l.sequence).collect();
        assert_eq!(sequences, [1, 2, 3]);
    }

    #[test]
    fn the_window_follows_the_newest_line_until_the_person_scrolls_back() {
        let mut lines = Lines::default();
        assert!(lines.following);
        lines.scrolled(false);
        assert!(!lines.following);
        // New lines do not take the place back.
        lines.add(line(1));
        assert!(!lines.following);
        lines.jump();
        assert!(lines.following);
        // Scrolling down to the newest line by hand does the same.
        lines.scrolled(false);
        lines.scrolled(true);
        assert!(lines.following);
    }

    #[test]
    fn a_new_session_starts_empty_and_the_last_ones_lines_stay_until_then() {
        let mut lines = Lines::default();
        lines.session("running");
        lines.add(line(1));
        lines.scrolled(false);
        lines.session("finishing");
        lines.add(line(2));
        lines.session("idle");
        assert_eq!(lines.lines.len(), 2);
        lines.session("running");
        assert!(lines.lines.is_empty());
        assert!(lines.following);
        // Hearing the same state again changes nothing.
        lines.add(line(1));
        lines.session("running");
        assert_eq!(lines.lines.len(), 1);
    }

    #[test]
    fn start_and_stop_are_offered_when_they_can_work() {
        let mut view = SessionView {
            session: "idle".into(),
            ..Default::default()
        };
        view.first_use.step = "needs_model".into();
        assert!(!view.can_start() && !view.can_stop());
        view.first_use.step = "ready".into();
        assert!(view.can_start() && !view.can_stop());
        view.session = "running".into();
        assert!(!view.can_start() && view.can_stop());
        view.session = "finishing".into();
        assert!(!view.can_start() && !view.can_stop());
    }

    #[test]
    fn each_source_state_has_its_words() {
        assert_eq!(status_text(&source("microphone", "off", None)), None);
        assert_eq!(status_text(&source("microphone", "capturing", None)), None);
        assert_eq!(
            status_text(&source("microphone", "waiting", None)).unwrap(),
            "me: no sound from the microphone yet."
        );
        let refused = status_text(&source("microphone", "not_permitted", None)).unwrap();
        assert!(
            refused.starts_with(
                "me is not transcribed: talknavi is not allowed to use the microphone."
            ) && refused.contains("Privacy & Security > Microphone"),
            "{refused}"
        );
        // A refused permission for the computer's audio looks like this too (FR-020).
        let silent = status_text(&source("computer", "waiting", None)).unwrap();
        assert!(
            silent.starts_with("other: no sound received from the computer yet.")
                && silent.contains("Screen & System Audio Recording"),
            "{silent}"
        );
        assert_eq!(
            status_text(&source("computer", "failed", Some("unplugged"))).unwrap(),
            "other is not transcribed: unplugged"
        );
    }

    #[test]
    fn a_session_travels_as_json_with_these_names() {
        let view = SessionView {
            session: "running".into(),
            sources: vec![],
            first_use: FirstUseView {
                step: "ready".into(),
                model: "large-v3-turbo".into(),
                from: "huggingface.co".into(),
                megabytes: 1621,
                done_megabytes: 1621,
                reason: None,
            },
            file: Some("/tmp/a.txt".into()),
            failure: None,
        };
        let json = serde_json::to_string(&view).unwrap();
        assert_eq!(
            json,
            r#"{"session":"running","sources":[],"first_use":{"step":"ready","model":"large-v3-turbo","from":"huggingface.co","megabytes":1621,"done_megabytes":1621,"reason":null},"file":"/tmp/a.txt","failure":null}"#
        );
        assert_eq!(serde_json::from_str::<SessionView>(&json).unwrap(), view);
    }
}
