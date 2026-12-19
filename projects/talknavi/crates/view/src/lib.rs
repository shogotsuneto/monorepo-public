//! The messages between talknavi's app and its window. Plain data with serde only, so that the same
//! types compile for the machine (the shell, tests) and for the browser side (`ui`)
//! (specs/014-talknavi-transcript/contracts/parts.md).

use serde::{Deserialize, Serialize};

/// The event that carries a `LineView` to the window.
pub const LINE_EVENT: &str = "line";

/// The command the window calls once it listens.
pub const READY_COMMAND: &str = "ready";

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
