//! talknavi's `capture` crate: the microphone and the computer's audio, as chunks of samples
//! (specs/014-talknavi-transcript/research.md, R1 and R4; contracts/parts.md).
//!
//! Real on macOS (`macos.rs`). Elsewhere `open` reports that the system is not supported; what
//! does not depend on the system (keeping a source open across a lost device, sample formats) is
//! here and tested everywhere.

// Off macOS only the tests use what keeps a stream open.
#![cfg_attr(not(any(test, target_os = "macos")), allow(dead_code))]

use std::fmt;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

pub use talknavi_core::Source;
pub use talknavi_core::pipeline::Chunk;

#[cfg(target_os = "macos")]
mod macos;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CaptureError {
    /// This system has no capture (anything but macOS, for now).
    Unsupported,
    /// The system refused the permission.
    NotPermitted,
    /// There is no device to open.
    NoDevice,
    Failed(String),
}

impl fmt::Display for CaptureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported => write!(f, "audio capture is not available on this system"),
            Self::NotPermitted => write!(f, "the permission was refused"),
            Self::NoDevice => write!(f, "there is no audio device"),
            Self::Failed(reason) => write!(f, "{reason}"),
        }
    }
}

impl std::error::Error for CaptureError {}

/// What the person answered when macOS asked about the microphone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permission {
    Granted,
    Refused,
    /// Not asked yet: macOS asks when the microphone is first opened.
    NotAsked,
    /// This system does not tell.
    Unknown,
}

/// The microphone's permission. For the computer's audio macOS has no such call
/// (specs/014-talknavi-transcript/research.md, R12).
pub fn microphone_permission() -> Permission {
    #[cfg(target_os = "macos")]
    return macos::microphone_permission();
    #[cfg(not(target_os = "macos"))]
    Permission::Unknown
}

/// An open source. Dropping it stops the device.
pub struct Capture {
    signals: Sender<Signal>,
    thread: Option<JoinHandle<()>>,
    failure: Arc<Mutex<Option<String>>>,
}

impl Capture {
    /// Why the source stopped delivering, once it has: the device was lost and could not be
    /// opened again.
    pub fn failure(&self) -> Option<String> {
        self.failure.lock().expect("the failure").clone()
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        let _ = self.signals.send(Signal::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Opens a source: its audio goes to `sink` as the device delivers it, until the `Capture` is
/// dropped.
pub fn open(source: Source, sink: Sender<Chunk>) -> Result<Capture, CaptureError> {
    #[cfg(target_os = "macos")]
    return supervise(
        move |lost| macos::stream(source, sink.clone(), lost),
        Duration::from_millis(300),
    );
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (source, sink);
        Err(CaptureError::Unsupported)
    }
}

enum Signal {
    Stop,
    /// The stream opened as number `.0` lost its device.
    Lost(u32, String),
}

/// How a stream tells that its device is gone. Cheap to clone into the device's callbacks.
#[derive(Clone)]
pub(crate) struct Lost {
    signals: Sender<Signal>,
    opening: u32,
}

impl Lost {
    pub(crate) fn tell(&self, reason: String) {
        let _ = self.signals.send(Signal::Lost(self.opening, reason));
    }
}

/// Keeps a stream open on a thread of its own (a device's stream stays on the thread that made
/// it). `opener` makes the stream; when the stream tells that its device is lost, it is dropped and
/// `opener` is called again: the default device may be another one by now. If that fails the
/// source has stopped, and `Capture::failure` says why.
pub(crate) fn supervise<S>(
    mut opener: impl FnMut(Lost) -> Result<S, CaptureError> + Send + 'static,
    pause: Duration,
) -> Result<Capture, CaptureError> {
    let (signals, received): (Sender<Signal>, Receiver<Signal>) = mpsc::channel();
    let failure = Arc::new(Mutex::new(None));
    let (opened, first) = mpsc::channel();

    let thread = {
        let (signals, failure) = (signals.clone(), failure.clone());
        std::thread::spawn(move || {
            let mut opening = 0;
            let lost = |opening| Lost {
                signals: signals.clone(),
                opening,
            };
            let mut stream = match attempt(&mut opener, &lost(opening), pause) {
                Ok(stream) => {
                    let _ = opened.send(Ok(()));
                    Some(stream)
                }
                Err(error) => {
                    let _ = opened.send(Err(error));
                    return;
                }
            };
            for signal in received {
                match signal {
                    Signal::Stop => break,
                    // A stream that was already replaced, or the source has already stopped.
                    Signal::Lost(of, _) if of != opening || stream.is_none() => {}
                    Signal::Lost(_, reason) => {
                        drop(stream.take());
                        opening += 1;
                        match attempt(&mut opener, &lost(opening), pause) {
                            Ok(again) => stream = Some(again),
                            Err(error) => {
                                *failure.lock().expect("the failure") =
                                    Some(format!("{reason}; opening it again failed: {error}"));
                            }
                        }
                    }
                }
            }
        })
    };

    match first.recv() {
        Ok(Ok(())) => Ok(Capture {
            signals,
            thread: Some(thread),
            failure,
        }),
        Ok(Err(error)) => Err(error),
        Err(_) => Err(CaptureError::Failed("the capture thread ended".into())),
    }
}

/// How often a device is tried before it counts as gone.
const ATTEMPTS: u32 = 3;

/// Opens, trying again after a pause when the device is not there: right after one was released,
/// or while the system rearranges its devices, opening can fail for a moment
/// (specs/014-talknavi-transcript/research.md, R12). A refusal is an answer, not tried again.
fn attempt<S>(
    opener: &mut impl FnMut(Lost) -> Result<S, CaptureError>,
    lost: &Lost,
    pause: Duration,
) -> Result<S, CaptureError> {
    let mut tried = 1;
    loop {
        match opener(lost.clone()) {
            Err(CaptureError::NoDevice | CaptureError::Failed(_)) if tried < ATTEMPTS => {
                tried += 1;
                std::thread::sleep(pause);
            }
            result => return result,
        }
    }
}

/// Samples as the pipeline takes them: full scale is 1.
pub(crate) fn from_i16(samples: &[i16]) -> Vec<f32> {
    samples.iter().map(|s| f32::from(*s) / 32_768.0).collect()
}

pub(crate) fn from_i32(samples: &[i32]) -> Vec<f32> {
    samples
        .iter()
        .map(|s| (f64::from(*s) / 2_147_483_648.0) as f32)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::Instant;

    /// Stands in for a device's stream: tells when it is dropped.
    struct Stream(Arc<AtomicU32>);
    impl Drop for Stream {
        fn drop(&mut self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    /// An opener whose streams count their openings and drops, and hand out their `Lost`.
    struct World {
        opened: Arc<AtomicU32>,
        dropped: Arc<AtomicU32>,
        losts: Receiver<Lost>,
    }

    fn world(
        fail_from: u32,
    ) -> (
        World,
        impl FnMut(Lost) -> Result<Stream, CaptureError> + Send,
    ) {
        let (opened, dropped) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicU32::new(0)));
        let (give, losts) = mpsc::channel();
        let world = World {
            opened: opened.clone(),
            dropped: dropped.clone(),
            losts,
        };
        let opener = move |lost: Lost| {
            if opened.load(Ordering::SeqCst) >= fail_from {
                return Err(CaptureError::NoDevice);
            }
            opened.fetch_add(1, Ordering::SeqCst);
            let _ = give.send(lost);
            Ok(Stream(dropped.clone()))
        };
        (world, opener)
    }

    fn until(what: &str, done: impl Fn() -> bool) {
        let started = Instant::now();
        while !done() {
            assert!(started.elapsed() < Duration::from_secs(5), "never: {what}");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn off_macos_there_is_no_capture() {
        let (sink, _) = mpsc::channel();
        assert_eq!(
            open(Source::Microphone, sink).err(),
            Some(CaptureError::Unsupported)
        );
        assert_eq!(microphone_permission(), Permission::Unknown);
    }

    #[test]
    fn a_source_that_cannot_be_opened_says_why() {
        let (_, opener) = world(0);
        assert_eq!(
            supervise(opener, Duration::ZERO).err(),
            Some(CaptureError::NoDevice)
        );
    }

    #[test]
    fn dropping_the_capture_drops_the_stream() {
        let (world, opener) = world(9);
        let capture = supervise(opener, Duration::ZERO).unwrap();
        assert_eq!(world.opened.load(Ordering::SeqCst), 1);
        assert_eq!(world.dropped.load(Ordering::SeqCst), 0);
        drop(capture);
        assert_eq!(world.dropped.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_lost_device_is_opened_again() {
        let (world, opener) = world(9);
        let capture = supervise(opener, Duration::ZERO).unwrap();
        let first = world.losts.recv().unwrap();
        first.tell("unplugged".into());
        until("opened again", || world.opened.load(Ordering::SeqCst) == 2);
        assert_eq!(world.dropped.load(Ordering::SeqCst), 1);
        assert_eq!(capture.failure(), None);

        // The old stream's late word changes nothing.
        first.tell("unplugged, again".into());
        // The new one's does.
        world.losts.recv().unwrap().tell("unplugged".into());
        until("opened a third time", || {
            world.opened.load(Ordering::SeqCst) == 3
        });
        assert_eq!(world.dropped.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn a_device_that_cannot_be_opened_again_stops_the_source_with_the_reason() {
        let (world, opener) = world(1);
        let capture = supervise(opener, Duration::ZERO).unwrap();
        world.losts.recv().unwrap().tell("unplugged".into());
        until("the failure is known", || capture.failure().is_some());
        assert_eq!(
            capture.failure().unwrap(),
            "unplugged; opening it again failed: there is no audio device"
        );
        assert_eq!(world.dropped.load(Ordering::SeqCst), 1);
        drop(capture);
    }

    /// An opener that fails `failures` times, then opens, then fails `failures` times again, …
    fn flaky(
        failures: u32,
    ) -> (
        Arc<AtomicU32>,
        Receiver<Lost>,
        impl FnMut(Lost) -> Result<Stream, CaptureError> + Send,
    ) {
        let (calls, dropped) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicU32::new(0)));
        let (give, losts) = mpsc::channel();
        let counted = calls.clone();
        let opener = move |lost: Lost| {
            let call = counted.fetch_add(1, Ordering::SeqCst);
            if call % (failures + 1) < failures {
                return Err(CaptureError::NoDevice);
            }
            let _ = give.send(lost);
            Ok(Stream(dropped.clone()))
        };
        (calls, losts, opener)
    }

    #[test]
    fn a_device_that_is_not_there_yet_is_tried_three_times() {
        // Seen at Mac check 2: right after a device was released, opening can fail for a moment.
        let (calls, losts, opener) = flaky(2);
        let capture = supervise(opener, Duration::ZERO).unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 3);

        losts.recv().unwrap().tell("changed".into());
        until("opened again at the third try", || {
            calls.load(Ordering::SeqCst) == 6
        });
        assert_eq!(capture.failure(), None);

        let (calls, _losts, opener) = flaky(3);
        assert_eq!(
            supervise(opener, Duration::ZERO).err(),
            Some(CaptureError::NoDevice)
        );
        assert_eq!(calls.load(Ordering::SeqCst), 3);
    }

    #[test]
    fn a_refused_permission_is_not_tried_again() {
        let calls = Arc::new(AtomicU32::new(0));
        let counted = calls.clone();
        let opener = move |_: Lost| -> Result<Stream, CaptureError> {
            counted.fetch_add(1, Ordering::SeqCst);
            Err(CaptureError::NotPermitted)
        };
        assert_eq!(
            supervise(opener, Duration::ZERO).err(),
            Some(CaptureError::NotPermitted)
        );
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn whole_numbers_become_fractions_of_full_scale() {
        assert_eq!(from_i16(&[0, 16_384, -32_768]), vec![0.0, 0.5, -1.0]);
        assert_eq!(from_i32(&[0, 1 << 30, i32::MIN]), vec![0.0, 0.5, -1.0]);
    }
}
