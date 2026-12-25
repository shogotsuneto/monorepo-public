//! What the window is told about the app, and the window's own state: which lines it holds and
//! whether it follows the newest (specs/014-talknavi-transcript/data-model.md: `AppView`,
//! `following`). Plain data and plain functions, so that they are tested off the browser.

use serde::{Deserialize, Serialize};

use crate::{LineView, SourceName, SourceStatus, SourceView, names};

/// The event that carries an `AppView`.
pub const STATE_EVENT: &str = "state";
/// Commands of the window; each replies with the new `AppView`.
pub const START_COMMAND: &str = "start";
pub const STOP_COMMAND: &str = "stop";
pub const AGREE_DOWNLOAD_COMMAND: &str = "agree_download";
/// Shows the transcript file in the file manager.
pub const REVEAL_COMMAND: &str = "reveal";
/// Tries again to write the lines of the last session that are not in its file.
pub const RETRY_FILE_COMMAND: &str = "retry_file";

/// Where the recorder stands: no session, one starting, one running, or one being finished.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    #[default]
    Idle,
    /// Start was pressed; the devices are being opened.
    Starting,
    Running,
    /// Stop was pressed; the last lines are still being recognised and written.
    Finishing,
}
names!(Phase {
    Idle = "idle",
    Starting = "starting",
    Running = "running",
    Finishing = "finishing",
});

/// Where the speech model stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelStatus {
    /// Not on this machine, or only partly: the person is asked before it is downloaded.
    NeedsModel,
    Downloading,
    DownloadFailed,
    #[default]
    Loading,
    LoadFailed,
    Ready,
}
names!(ModelStatus {
    NeedsModel = "needs_model",
    Downloading = "downloading",
    DownloadFailed = "download_failed",
    Loading = "loading",
    LoadFailed = "load_failed",
    Ready = "ready",
});

/// The app as the window shows it: the session, if any, and the model.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AppView {
    pub phase: Phase,
    pub sources: Vec<SourceView>,
    pub model: ModelView,
    /// True while the probe holds the devices: no session can start.
    pub probing: bool,
    /// The transcript file of the current or the last session, once it has a line.
    pub file: Option<String>,
    /// At most one failure of the session (opening, recognition), in plain words.
    pub failure: Option<String>,
    /// Why the transcript file cannot be written, in plain words, while it cannot.
    pub file_failure: Option<String>,
    /// Lines of the last session that are not in its file: writing still failed at its end.
    pub unsaved: usize,
}

/// The speech model, as the window shows it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ModelView {
    pub state: ModelStatus,
    pub name: String,
    /// Where the model comes from.
    pub from: String,
    pub megabytes: u64,
    pub done_megabytes: u64,
    pub reason: Option<String>,
    /// Something to know about the model at work, in plain words: it runs without the GPU.
    pub note: Option<String>,
}

impl AppView {
    pub fn can_start(&self) -> bool {
        self.phase == Phase::Idle && self.model.state == ModelStatus::Ready && !self.probing
    }

    pub fn can_stop(&self) -> bool {
        self.phase == Phase::Running
    }

    /// The probe is offered only when nothing holds the devices.
    pub fn can_probe(&self) -> bool {
        self.phase == Phase::Idle && !self.probing
    }
}

/// What the window says about a source during a session; nothing when there is nothing to say.
pub fn status_text(source: &SourceView) -> Option<String> {
    let microphone = source.source == SourceName::Microphone;
    let speaker = &source.speaker;
    match source.state {
        SourceStatus::Waiting if microphone => {
            Some(format!("{speaker}: no sound from the microphone yet."))
        }
        // macOS does not tell an app that this permission was refused: a refused source is
        // silent, like a computer that plays nothing (FR-020).
        SourceStatus::Waiting => Some(format!(
            "{speaker}: no sound received from the computer yet. If something is playing, allow \
             talknavi under System Settings > Privacy & Security > Screen & System Audio Recording \
             > System Audio Recording Only, then start again."
        )),
        SourceStatus::NotPermitted if microphone => Some(format!(
            "{speaker} is not transcribed: talknavi is not allowed to use the microphone. Allow it \
             under System Settings > Privacy & Security > Microphone, then start again."
        )),
        SourceStatus::NotPermitted => Some(format!(
            "{speaker} is not transcribed: talknavi is not allowed to record the computer's audio. \
             Allow it under System Settings > Privacy & Security > Screen & System Audio \
             Recording, then start again."
        )),
        SourceStatus::Failed => Some(format!(
            "{speaker} is not transcribed: {}",
            source.reason.as_deref().unwrap_or("the source stopped")
        )),
        SourceStatus::Off | SourceStatus::Capturing => None,
    }
}

/// The lines the window holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Lines {
    pub lines: Vec<LineView>,
    /// True while the newest line is kept visible; false once the person scrolled back.
    pub following: bool,
    phase: Phase,
}

impl Default for Lines {
    fn default() -> Self {
        Self {
            lines: Vec::new(),
            following: true,
            phase: Phase::Idle,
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

    /// The recorder's phase changed: a new session starts with an empty window, and the lines of
    /// the last one stay until then.
    pub fn phase(&mut self, phase: Phase) {
        if phase == Phase::Running && matches!(self.phase, Phase::Idle | Phase::Starting) {
            self.lines.clear();
            self.following = true;
        }
        self.phase = phase;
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

    fn source(source: SourceName, state: SourceStatus, reason: Option<&str>) -> SourceView {
        SourceView {
            source,
            speaker: match source {
                SourceName::Microphone => "me",
                SourceName::Computer => "other",
            }
            .into(),
            state,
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
        lines.phase(Phase::Running);
        lines.add(line(1));
        lines.scrolled(false);
        lines.phase(Phase::Finishing);
        lines.add(line(2));
        lines.phase(Phase::Idle);
        assert_eq!(lines.lines.len(), 2);
        // While the devices open the last lines still show: the start may fail.
        lines.phase(Phase::Starting);
        assert_eq!(lines.lines.len(), 2);
        lines.phase(Phase::Running);
        assert!(lines.lines.is_empty());
        assert!(lines.following);
        // Hearing the same state again changes nothing.
        lines.add(line(1));
        lines.phase(Phase::Running);
        assert_eq!(lines.lines.len(), 1);
    }

    #[test]
    fn start_and_stop_are_offered_when_they_can_work() {
        let mut view = AppView::default();
        view.model.state = ModelStatus::NeedsModel;
        assert!(!view.can_start() && !view.can_stop() && view.can_probe());
        view.model.state = ModelStatus::Ready;
        assert!(view.can_start() && !view.can_stop());
        // The probe holds the devices.
        view.probing = true;
        assert!(!view.can_start() && !view.can_probe());
        view.probing = false;
        // The devices are being opened.
        view.phase = Phase::Starting;
        assert!(!view.can_start() && !view.can_stop() && !view.can_probe());
        view.phase = Phase::Running;
        assert!(!view.can_start() && view.can_stop() && !view.can_probe());
        view.phase = Phase::Finishing;
        assert!(!view.can_start() && !view.can_stop() && !view.can_probe());
    }

    #[test]
    fn each_source_state_has_its_words() {
        assert_eq!(
            status_text(&source(SourceName::Microphone, SourceStatus::Off, None)),
            None
        );
        assert_eq!(
            status_text(&source(
                SourceName::Microphone,
                SourceStatus::Capturing,
                None
            )),
            None
        );
        assert_eq!(
            status_text(&source(SourceName::Microphone, SourceStatus::Waiting, None)).unwrap(),
            "me: no sound from the microphone yet."
        );
        let refused = status_text(&source(
            SourceName::Microphone,
            SourceStatus::NotPermitted,
            None,
        ))
        .unwrap();
        assert!(
            refused.starts_with(
                "me is not transcribed: talknavi is not allowed to use the microphone."
            ) && refused.contains("Privacy & Security > Microphone"),
            "{refused}"
        );
        // A refused permission for the computer's audio looks like this too (FR-020).
        let silent =
            status_text(&source(SourceName::Computer, SourceStatus::Waiting, None)).unwrap();
        assert!(
            silent.starts_with("other: no sound received from the computer yet.")
                && silent.contains("Screen & System Audio Recording"),
            "{silent}"
        );
        assert_eq!(
            status_text(&source(
                SourceName::Computer,
                SourceStatus::Failed,
                Some("unplugged")
            ))
            .unwrap(),
            "other is not transcribed: unplugged"
        );
        // The words use the label the app gives.
        let mut labelled = source(SourceName::Computer, SourceStatus::NotPermitted, None);
        labelled.speaker = "other (meeting)".into();
        assert!(
            status_text(&labelled)
                .unwrap()
                .starts_with("other (meeting) is not transcribed:")
        );
    }

    #[test]
    fn each_name_is_the_json_name() {
        for phase in [
            Phase::Idle,
            Phase::Starting,
            Phase::Running,
            Phase::Finishing,
        ] {
            assert_eq!(
                serde_json::to_string(&phase).unwrap(),
                format!("\"{}\"", phase.name())
            );
        }
        for state in [
            ModelStatus::NeedsModel,
            ModelStatus::Downloading,
            ModelStatus::DownloadFailed,
            ModelStatus::Loading,
            ModelStatus::LoadFailed,
            ModelStatus::Ready,
        ] {
            assert_eq!(
                serde_json::to_string(&state).unwrap(),
                format!("\"{}\"", state.name())
            );
        }
    }

    #[test]
    fn the_app_travels_as_json_with_these_names() {
        let view = AppView {
            phase: Phase::Running,
            sources: vec![],
            model: ModelView {
                state: ModelStatus::Ready,
                name: "large-v3-turbo".into(),
                from: "huggingface.co".into(),
                megabytes: 1621,
                done_megabytes: 1621,
                reason: None,
                note: None,
            },
            probing: false,
            file: Some("/tmp/a.txt".into()),
            failure: None,
            file_failure: None,
            unsaved: 0,
        };
        let json = serde_json::to_string(&view).unwrap();
        assert_eq!(
            json,
            r#"{"phase":"running","sources":[],"model":{"state":"ready","name":"large-v3-turbo","from":"huggingface.co","megabytes":1621,"done_megabytes":1621,"reason":null,"note":null},"probing":false,"file":"/tmp/a.txt","failure":null,"file_failure":null,"unsaved":0}"#
        );
        assert_eq!(serde_json::from_str::<AppView>(&json).unwrap(), view);
    }
}
