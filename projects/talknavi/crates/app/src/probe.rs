//! The probe: both sources opened for a few seconds, to see each one's level and state. It
//! recognises nothing and writes nothing (specs/014-talknavi-transcript/contracts/parts.md). It
//! exists for the hand check of capture and permissions on a Mac (research.md, R12) and stays as a
//! diagnostic.

use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use talknavi_capture::{Capture, CaptureError, Chunk, Permission};
use talknavi_core::{Source, SourceState, Speaker};
use talknavi_view::{ProbeView, SourceName, SourceStatus, SourceView};

/// A sample louder than this is sound. A refused permission and a computer that plays nothing both
/// deliver exact silence; a microphone in a quiet room does not.
pub const HEARD: f32 = 1e-4;

/// An open source, as far as the probe needs it. Dropping it stops the device.
pub trait Opened: Send {
    /// Why the source stopped delivering, once it has.
    fn failure(&self) -> Option<String>;
}

impl Opened for Capture {
    fn failure(&self) -> Option<String> {
        Capture::failure(self)
    }
}

pub type Open<'a> = &'a dyn Fn(Source, Sender<Chunk>) -> Result<Box<dyn Opened>, CaptureError>;

pub struct Probe<'a> {
    pub open: Open<'a>,
    pub microphone_permission: &'a dyn Fn() -> Permission,
    /// How long the sources stay open.
    pub length: Duration,
    /// How often the levels are reported.
    pub tick: Duration,
}

/// Opens the real devices.
pub fn open_device(source: Source, sink: Sender<Chunk>) -> Result<Box<dyn Opened>, CaptureError> {
    talknavi_capture::open(source, sink).map(|capture| Box::new(capture) as Box<dyn Opened>)
}

/// The probe as the app runs it: the real devices, for ten seconds.
pub fn run_on_devices(report: &mut dyn FnMut(ProbeView)) {
    let probe = Probe {
        open: &open_device,
        microphone_permission: &talknavi_capture::microphone_permission,
        length: Duration::from_secs(10),
        tick: Duration::from_millis(100),
    };
    run(&probe, report);
}

pub fn source_name(source: Source) -> SourceName {
    match source {
        Source::Microphone => SourceName::Microphone,
        Source::ComputerAudio => SourceName::Computer,
    }
}

/// The state's name for the window, and its reason when it has one.
pub fn state_name(state: &SourceState) -> (SourceStatus, Option<String>) {
    match state {
        SourceState::Off => (SourceStatus::Off, None),
        SourceState::Capturing => (SourceStatus::Capturing, None),
        SourceState::Waiting => (SourceStatus::Waiting, None),
        SourceState::NotPermitted => (SourceStatus::NotPermitted, None),
        SourceState::Failed(reason) => (SourceStatus::Failed, Some(reason.clone())),
    }
}

/// What a source is doing, from what is known about it.
pub fn state(
    source: Source,
    open_error: Option<&CaptureError>,
    failure: Option<String>,
    microphone: Permission,
    peak: f32,
) -> SourceState {
    match open_error {
        Some(CaptureError::NotPermitted) => return SourceState::NotPermitted,
        Some(error) => return SourceState::Failed(error.to_string()),
        None => {}
    }
    if let Some(reason) = failure {
        return SourceState::Failed(reason);
    }
    if source == Source::Microphone && microphone == Permission::Refused {
        return SourceState::NotPermitted;
    }
    if peak > HEARD {
        SourceState::Capturing
    } else {
        SourceState::Waiting
    }
}

/// Runs the probe: `report` is called every tick, the last time with `left` at 0.
pub fn run(probe: &Probe, report: &mut dyn FnMut(ProbeView)) {
    struct Probed {
        source: Source,
        opened: Result<Box<dyn Opened>, CaptureError>,
        chunks: Receiver<Chunk>,
        peak: f32,
    }
    let mut sources: Vec<Probed> = Source::ALL
        .into_iter()
        .map(|source| {
            let (sink, chunks) = mpsc::channel();
            Probed {
                source,
                opened: (probe.open)(source, sink),
                chunks,
                peak: 0.0,
            }
        })
        .collect();

    let started = Instant::now();
    loop {
        std::thread::sleep(probe.tick);
        let left = probe.length.saturating_sub(started.elapsed());
        let microphone = (probe.microphone_permission)();
        let views = sources
            .iter_mut()
            .map(|probed| {
                let level = probed
                    .chunks
                    .try_iter()
                    .flat_map(|chunk| chunk.samples)
                    .fold(0.0_f32, |loudest, sample| loudest.max(sample.abs()));
                probed.peak = probed.peak.max(level);
                let failure = probed.opened.as_ref().ok().and_then(|o| o.failure());
                let state = state(
                    probed.source,
                    probed.opened.as_ref().err(),
                    failure,
                    microphone,
                    probed.peak,
                );
                let (state, reason) = state_name(&state);
                SourceView {
                    source: source_name(probed.source),
                    speaker: Speaker::from(probed.source).label().into(),
                    state,
                    reason,
                    level,
                    peak: probed.peak,
                }
            })
            .collect();
        report(ProbeView {
            sources: views,
            left: left.as_secs_f32().ceil() as u32,
        });
        if left.is_zero() {
            break;
        }
    }
    // `sources` is dropped here: the devices are released.
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn a_source_that_delivers_sound_is_capturing_and_a_silent_one_is_waiting() {
        let quiet = Permission::Granted;
        assert_eq!(
            state(Source::Microphone, None, None, quiet, 0.2),
            SourceState::Capturing
        );
        assert_eq!(
            state(Source::ComputerAudio, None, None, quiet, 0.0),
            SourceState::Waiting
        );
        // The numeric noise of a silent stream is not sound.
        assert_eq!(
            state(Source::ComputerAudio, None, None, quiet, 0.00001),
            SourceState::Waiting
        );
    }

    #[test]
    fn a_refused_microphone_is_not_permitted_and_one_not_asked_yet_is_waiting() {
        assert_eq!(
            state(Source::Microphone, None, None, Permission::Refused, 0.0),
            SourceState::NotPermitted
        );
        assert_eq!(
            state(Source::Microphone, None, None, Permission::NotAsked, 0.0),
            SourceState::Waiting
        );
        // The microphone's permission says nothing about the computer's audio.
        assert_eq!(
            state(Source::ComputerAudio, None, None, Permission::Refused, 0.3),
            SourceState::Capturing
        );
        assert_eq!(
            state(
                Source::ComputerAudio,
                Some(&CaptureError::NotPermitted),
                None,
                Permission::Granted,
                0.0
            ),
            SourceState::NotPermitted
        );
    }

    #[test]
    fn a_source_that_could_not_be_opened_or_was_lost_has_failed_with_the_reason() {
        assert_eq!(
            state(
                Source::Microphone,
                Some(&CaptureError::NoDevice),
                None,
                Permission::Granted,
                0.0
            ),
            SourceState::Failed("there is no audio device".into())
        );
        // Lost after it had delivered sound.
        assert_eq!(
            state(
                Source::Microphone,
                None,
                Some("unplugged".into()),
                Permission::Granted,
                0.4
            ),
            SourceState::Failed("unplugged".into())
        );
    }

    #[test]
    fn states_have_names_for_the_window() {
        assert_eq!(state_name(&SourceState::Off), (SourceStatus::Off, None));
        assert_eq!(
            state_name(&SourceState::Capturing),
            (SourceStatus::Capturing, None)
        );
        assert_eq!(
            state_name(&SourceState::Waiting),
            (SourceStatus::Waiting, None)
        );
        assert_eq!(
            state_name(&SourceState::NotPermitted),
            (SourceStatus::NotPermitted, None)
        );
        assert_eq!(
            state_name(&SourceState::Failed("unplugged".into())),
            (SourceStatus::Failed, Some("unplugged".into()))
        );
    }

    /// An open source that tells when it is dropped.
    struct Fake(Arc<Mutex<Vec<Source>>>, Source);
    impl Opened for Fake {
        fn failure(&self) -> Option<String> {
            None
        }
    }
    impl Drop for Fake {
        fn drop(&mut self) {
            self.0.lock().unwrap().push(self.1);
        }
    }

    fn short<'a>(open: Open<'a>) -> Probe<'a> {
        Probe {
            open,
            microphone_permission: &|| Permission::Granted,
            length: Duration::from_millis(60),
            tick: Duration::from_millis(10),
        }
    }

    #[test]
    fn the_probe_reports_each_tick_and_ends_with_what_each_source_did() {
        let closed = Arc::new(Mutex::new(Vec::new()));
        let open = |source: Source, sink: Sender<Chunk>| {
            // The microphone delivers at once; the computer plays nothing.
            if source == Source::Microphone {
                let chunk = Chunk {
                    samples: vec![0.0, -0.5, 0.25],
                    rate: 48_000,
                    channels: 1,
                };
                sink.send(chunk).unwrap();
            }
            Ok(Box::new(Fake(closed.clone(), source)) as Box<dyn Opened>)
        };
        let mut views = Vec::new();
        run(&short(&open), &mut |view| views.push(view));

        assert!(views.len() >= 2, "{views:?}");
        assert!(views[0].left >= 1);
        // The first report holds what just arrived; later ones remember the loudest.
        assert_eq!(views[0].sources[0].level, 0.5);
        let last = views.last().unwrap();
        assert_eq!(last.left, 0);
        assert_eq!(
            last.sources,
            vec![
                SourceView {
                    source: SourceName::Microphone,
                    speaker: "me".into(),
                    state: SourceStatus::Capturing,
                    reason: None,
                    level: 0.0,
                    peak: 0.5,
                },
                SourceView {
                    source: SourceName::Computer,
                    speaker: "other".into(),
                    state: SourceStatus::Waiting,
                    reason: None,
                    level: 0.0,
                    peak: 0.0,
                },
            ]
        );
        // Both devices are released when the probe ends.
        assert_eq!(closed.lock().unwrap().len(), 2);
    }

    #[test]
    fn a_source_that_does_not_open_is_reported_and_the_other_is_still_probed() {
        let closed = Arc::new(Mutex::new(Vec::new()));
        let open = |source: Source, sink: Sender<Chunk>| {
            if source == Source::ComputerAudio {
                return Err(CaptureError::Unsupported);
            }
            let chunk = Chunk {
                samples: vec![0.1],
                rate: 16_000,
                channels: 1,
            };
            sink.send(chunk).unwrap();
            Ok(Box::new(Fake(closed.clone(), source)) as Box<dyn Opened>)
        };
        let mut last = None;
        run(&short(&open), &mut |view| last = Some(view));
        let sources = last.unwrap().sources;
        assert_eq!(sources[0].state, SourceStatus::Capturing);
        assert_eq!(sources[1].state, SourceStatus::Failed);
        assert_eq!(
            sources[1].reason.as_deref(),
            Some("audio capture is not available on this system")
        );
    }
}
