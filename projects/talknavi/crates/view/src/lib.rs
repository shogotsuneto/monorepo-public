//! The messages between talknavi's app and its window. Plain data with serde only, so that the same
//! types compile for the machine (the shell, tests) and for the browser side (`ui`)
//! (specs/014-talknavi-transcript/contracts/parts.md).

pub mod state;

use serde::{Deserialize, Serialize};

pub use state::{FirstUseView, Lines, SessionView, status_text};

/// The event that carries a `LineView` to the window.
pub const LINE_EVENT: &str = "line";

/// The command the window calls once it listens.
pub const READY_COMMAND: &str = "ready";

/// The command that runs the probe, and the event that carries its `ProbeView`s.
pub const PROBE_COMMAND: &str = "probe";
pub const PROBE_EVENT: &str = "probe";

/// One source as the window shows it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SourceView {
    /// `microphone` or `computer`.
    pub source: String,
    /// `off`, `capturing`, `waiting`, `not_permitted` or `failed`.
    pub state: String,
    /// Why, in plain words, when the state alone does not say.
    pub reason: Option<String>,
    /// The loudest sample just received, and the loudest so far (full scale is 1).
    pub level: f32,
    pub peak: f32,
}

/// The probe: both sources opened for a few seconds, nothing recognised or written.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProbeView {
    pub sources: Vec<SourceView>,
    /// Seconds left; 0 when the probe has ended.
    pub left: u32,
}

/// A transcript line as the window shows it: the time is already text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineView {
    /// Counts from 1 within a session.
    pub sequence: u64,
    /// When the speech began, as `HH:MM:SS`.
    pub time: String,
    /// `me` or `other`.
    pub speaker: String,
    pub text: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_probe_travels_as_json_with_these_names() {
        let probe = ProbeView {
            sources: vec![SourceView {
                source: "microphone".into(),
                state: "not_permitted".into(),
                reason: None,
                level: 0.0,
                peak: 0.5,
            }],
            left: 7,
        };
        let json = serde_json::to_string(&probe).unwrap();
        assert_eq!(
            json,
            r#"{"sources":[{"source":"microphone","state":"not_permitted","reason":null,"level":0.0,"peak":0.5}],"left":7}"#
        );
        assert_eq!(serde_json::from_str::<ProbeView>(&json).unwrap(), probe);
    }

    #[test]
    fn a_line_travels_as_json_with_these_names() {
        // The window reads these names: changing one is a change for both sides.
        let line = LineView {
            sequence: 3,
            time: "14:00:12".into(),
            speaker: "me".into(),
            text: "Hello.".into(),
        };
        let json = serde_json::to_string(&line).unwrap();
        assert_eq!(
            json,
            r#"{"sequence":3,"time":"14:00:12","speaker":"me","text":"Hello."}"#
        );
        assert_eq!(serde_json::from_str::<LineView>(&json).unwrap(), line);
    }
}
