//! The recorder: runs sessions, one at a time, and keeps what outlives them (the model, its state)
//! (specs/014-talknavi-transcript/data-model.md: `Recorder`, `Session`). A session is one run, from
//! Start to the last line after Stop.
//!
//! `Idle → Starting → Running → Finishing → Idle`. `Starting` is while the devices open, without the
//! recorder's lock (back to `Idle` when none opens). Capture exists only while a session runs. `Finishing` is
//! between Stop and the last line: the devices are released, utterances still waiting are
//! recognised and written. The window and the transcript file are two subscribers of the line stream
//! (contracts/parts.md); nothing here knows the window.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;

use talknavi_capture::{CaptureError, Chunk, Permission};
use talknavi_core::pipeline::{Clock, Event, Pipeline};
use talknavi_core::transcript_file::{TranscriptWriter, clock_time};
use talknavi_core::{LineStream, Recognizer, Source, SourceState, TranscriptLine};
use talknavi_view::{AppView, LineView, ModelView, SourceView};

use crate::probe::{self, Opened};

/// A source, open or not.
type Tried = Result<Box<dyn Opened>, CaptureError>;

/// Called without the recorder's lock: opening a device can take seconds.
pub type Open = Arc<dyn Fn(Source, Sender<Chunk>) -> Tried + Send + Sync>;

/// What the recorder needs from outside, so that tests can stand in for it.
pub struct World {
    pub open: Open,
    pub microphone_permission: Box<dyn Fn() -> Permission + Send>,
    pub clock: Clock,
    /// The folder of the transcript files.
    pub transcripts: PathBuf,
    /// Told each line and each change of what the window shows.
    pub notify: Arc<dyn Fn(Notice) + Send + Sync>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Notice {
    Line(LineView),
    State(AppView),
}

/// The clock of this machine, in its local time. Call it before any other thread exists: the
/// offset is read once, here, and reading it is only safe then. UTC when it cannot be read.
pub fn local_clock() -> Clock {
    let offset = time::UtcOffset::current_local_offset().unwrap_or(time::UtcOffset::UTC);
    Arc::new(move || time::OffsetDateTime::now_utc().to_offset(offset))
}

/// The world as the app has it: the real devices.
pub fn device_world(
    clock: Clock,
    transcripts: PathBuf,
    notify: Arc<dyn Fn(Notice) + Send + Sync>,
) -> World {
    World {
        open: Arc::new(probe::open_device),
        microphone_permission: Box::new(talknavi_capture::microphone_permission),
        clock,
        transcripts,
        notify,
    }
}

/// A model that outlives sessions: each session's pipeline borrows it.
type SharedRecognizer = Arc<Mutex<Box<dyn Recognizer>>>;

/// What the file's subscriber knows.
#[derive(Default)]
struct FileState {
    path: Option<PathBuf>,
    /// Why the last write failed; `None` once one works.
    failure: Option<String>,
}

/// What the window says while the file cannot be written.
fn cannot_write(reason: &str) -> String {
    format!(
        "The transcript file cannot be written ({reason}). The lines stay in the window and are \
         written when it works again."
    )
}

/// What the window says when a session ended with lines that are not in its file.
fn not_in_file(lines: usize, reason: &str) -> String {
    let lines = if lines == 1 {
        "1 line is".to_string()
    } else {
        format!("{lines} lines are")
    };
    format!(
        "{lines} not in the transcript file ({reason}). They are still in the window: try again, \
         or copy them from there. The next Start clears the window."
    )
}

struct Session {
    /// Each source, open or not. Dropping an open one releases its device.
    captures: Vec<(Source, Tried)>,
    /// Taken when the session is finished.
    pipeline: Option<Pipeline>,
    events: Receiver<Event>,
    /// The loudest sample since the last look, and since Start.
    levels: [f32; 2],
    peaks: [f32; 2],
    /// The two subscribers of the line stream: the window's, and the file's, which hands its
    /// writer back when the stream ends.
    window: Option<JoinHandle<()>>,
    writing: Option<JoinHandle<TranscriptWriter>>,
    file: Arc<Mutex<FileState>>,
}

enum Phase {
    Idle,
    /// The devices are being opened, without the lock.
    Starting,
    Running(Box<Session>),
    Finishing,
}

/// A session before its devices are tried.
struct Begun {
    pipeline: Pipeline,
    events: Receiver<Event>,
    to_window: Receiver<TranscriptLine>,
    to_file: Receiver<TranscriptLine>,
    file: Arc<Mutex<FileState>>,
    started: time::OffsetDateTime,
}

struct Inner {
    world: World,
    phase: Phase,
    recognizer: Option<SharedRecognizer>,
    model: ModelView,
    /// True while the probe holds the devices.
    probing: bool,
    file: Option<PathBuf>,
    failure: Option<String>,
    file_failure: Option<String>,
    /// The last session's writer, while lines of it are not in its file.
    unsaved: Option<TranscriptWriter>,
    /// What the window was last told.
    told: Option<AppView>,
}

/// The recorder's handle: cheap to clone, used from the window's commands and from a ticking thread.
#[derive(Clone)]
pub struct Recorder {
    inner: Arc<Mutex<Inner>>,
}

fn index(source: Source) -> usize {
    match source {
        Source::Microphone => 0,
        Source::ComputerAudio => 1,
    }
}

fn line_view(line: &TranscriptLine) -> LineView {
    LineView {
        sequence: line.sequence,
        time: clock_time(line.started),
        speaker: line.speaker.label().into(),
        text: line.text.clone(),
    }
}

/// The probe's hold on the devices. Dropping it ends the probe, on every way out of the probe's
/// thread, a panic included: otherwise Start would stay refused until the app is restarted.
#[must_use = "the probe ends when its hold is dropped"]
pub struct ProbeHold(Recorder);

impl Drop for ProbeHold {
    fn drop(&mut self) {
        self.0.end_probe();
    }
}

/// Held while the devices open, outside the lock. Dropped only when opening them panics: the phase
/// goes back to `Idle`, so that Start is not refused until the app is restarted.
struct StartingHold<'a>(&'a Recorder);

impl Drop for StartingHold<'_> {
    fn drop(&mut self) {
        let mut inner = self.0.lock();
        if matches!(inner.phase, Phase::Starting) {
            inner.phase = Phase::Idle;
            inner.failure = Some("The session did not start: opening the devices failed.".into());
            inner.tell();
        }
    }
}

impl Recorder {
    pub fn new(world: World) -> Self {
        Self {
            inner: Arc::new(Mutex::new(Inner {
                world,
                phase: Phase::Idle,
                recognizer: None,
                model: ModelView::default(),
                probing: false,
                file: None,
                failure: None,
                file_failure: None,
                unsaved: None,
                told: None,
            })),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The model is loaded: Start can work.
    pub fn set_recognizer(&self, recognizer: Box<dyn Recognizer>) {
        self.lock().recognizer = Some(Arc::new(Mutex::new(recognizer)));
    }

    /// What stands between the person and Start, as `first_use` works it out.
    pub fn set_model(&self, model: ModelView) {
        let mut inner = self.lock();
        inner.model = model;
        inner.tell();
    }

    pub fn view(&self) -> AppView {
        self.lock().view()
    }

    /// The probe asks for the devices: granted only when no session runs and no other probe
    /// does. Start is refused while the returned hold lives.
    pub fn begin_probe(&self) -> Option<ProbeHold> {
        let mut inner = self.lock();
        if !matches!(inner.phase, Phase::Idle) || inner.probing {
            return None;
        }
        inner.probing = true;
        inner.tell();
        Some(ProbeHold(self.clone()))
    }

    fn end_probe(&self) {
        let mut inner = self.lock();
        inner.probing = false;
        inner.tell();
    }

    /// Tries again to write the lines of the last session that are not in its file.
    pub fn retry_file(&self) -> AppView {
        let mut inner = self.lock();
        if let Some(mut writer) = inner.unsaved.take() {
            let result = writer.retry();
            inner.keep(writer, result);
        }
        inner.tell()
    }

    /// Start. Refused, with nothing opened, while a session runs or is being finished, while the
    /// probe runs and while there is no model; refused with the reason when no source can be opened (FR-020).
    ///
    /// The devices open without the lock (it can take seconds, and longer while macOS asks for a
    /// permission), so that the window's other commands answer meanwhile; the phase is `Starting`.
    pub fn start(&self) -> AppView {
        let (mut begun, open) = {
            let mut inner = self.lock();
            let Some(begun) = inner.begin_start() else {
                return inner.tell();
            };
            inner.phase = Phase::Starting;
            inner.tell();
            (begun, inner.world.open.clone())
        };
        let starting = StartingHold(self);
        let captures = Source::ALL
            .into_iter()
            .map(|source| (source, open(source, begun.pipeline.input(source))))
            .collect();
        std::mem::forget(starting);
        let mut inner = self.lock();
        inner.end_start(begun, captures);
        inner.tell()
    }

    /// Stop: the devices are released at once; the session is `Finishing` until the last waiting
    /// utterance is recognised and written.
    pub fn stop(&self) -> AppView {
        let mut inner = self.lock();
        if !matches!(inner.phase, Phase::Running(_)) {
            return inner.view();
        }
        let Phase::Running(running) = std::mem::replace(&mut inner.phase, Phase::Finishing) else {
            unreachable!("checked just above");
        };
        let recorder = self.clone();
        std::thread::Builder::new()
            .name("talknavi-finish".into())
            .spawn(move || recorder.finish(*running))
            .expect("a thread starts");
        inner.tell()
    }

    fn finish(&self, mut running: Session) {
        // The devices first: no audio after Stop.
        running.captures.clear();
        if let Some(pipeline) = running.pipeline.take() {
            pipeline.finish();
        }
        // The pipeline held the stream: the subscribers have received everything and end.
        let _ = running.window.take().map(JoinHandle::join);
        let writer = running.writing.take().map(JoinHandle::join);
        let mut inner = self.lock();
        let Inner {
            failure,
            file_failure,
            file,
            ..
        } = &mut *inner;
        take_in(&mut running, failure, file_failure, file);
        // Lines that are still waiting get one more try.
        if let Some(Ok(mut writer)) = writer {
            let result = writer.retry();
            inner.keep(writer, result);
        }
        inner.phase = Phase::Idle;
        inner.tell();
    }

    /// Looks at what happened since the last look (levels, failures, the file) and tells the window
    /// if what it shows has changed. Called a few times a second.
    pub fn tick(&self) {
        let mut inner = self.lock();
        let Inner {
            phase,
            failure,
            file_failure,
            file,
            ..
        } = &mut *inner;
        if let Phase::Running(running) = phase {
            take_in(running, failure, file_failure, file);
        }
        inner.tell();
    }
}

impl Inner {
    /// What a session needs before its devices open; `None` when Start is refused.
    fn begin_start(&mut self) -> Option<Begun> {
        if !matches!(self.phase, Phase::Idle) || self.probing {
            return None;
        }
        let recognizer = self.recognizer.clone()?;
        self.failure = None;
        self.file = None;
        // The last session's lines that never reached its file are gone from here on; the window
        // said so.
        self.file_failure = None;
        self.unsaved = None;

        let stream = LineStream::new();
        let (events_in, events) = channel();
        let file = Arc::new(Mutex::new(FileState::default()));
        let started = (self.world.clock)();

        // The two subscribers, before anything is published.
        let to_window = stream.subscribe();
        let to_file = stream.subscribe();
        let pipeline = Pipeline::start(
            Box::new(move |samples: &[f32]| {
                recognizer
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .recognize(samples)
            }),
            stream,
            self.world.clock.clone(),
            events_in,
        );
        Some(Begun {
            pipeline,
            events,
            to_window,
            to_file,
            file,
            started,
        })
    }

    /// The devices have been tried: the session runs, or Start failed and says why.
    fn end_start(&mut self, begun: Begun, captures: Vec<(Source, Tried)>) {
        let Begun {
            pipeline,
            events,
            to_window,
            to_file,
            file,
            started,
        } = begun;
        if captures.iter().all(|(_, opened)| opened.is_err()) {
            let reasons: Vec<String> = captures
                .iter()
                .map(|(source, opened)| {
                    let speaker = talknavi_core::Speaker::from(*source).label();
                    match opened {
                        Err(CaptureError::NotPermitted) => format!("{speaker}: not permitted"),
                        Err(error) => format!("{speaker}: {error}"),
                        Ok(_) => String::new(),
                    }
                })
                .collect();
            self.failure = Some(format!(
                "Nothing can be transcribed, so the session did not start ({}).",
                reasons.join("; ")
            ));
            drop(captures);
            pipeline.finish();
            self.phase = Phase::Idle;
            return;
        }

        let notify = self.world.notify.clone();
        let window = std::thread::Builder::new()
            .name("talknavi-lines-window".into())
            .spawn(move || {
                for line in to_window {
                    notify(Notice::Line(line_view(&line)));
                }
            })
            .expect("a thread starts");
        let writer_state = file.clone();
        let mut writer = TranscriptWriter::new(self.world.transcripts.clone(), started);
        let writing = std::thread::Builder::new()
            .name("talknavi-lines-file".into())
            .spawn(move || {
                for line in to_file {
                    let result = writer.write(&line);
                    let mut state = writer_state.lock().unwrap_or_else(|e| e.into_inner());
                    state.path = writer.path().map(Into::into);
                    state.failure = result.err().map(|error| error.to_string());
                }
                writer
            })
            .expect("a thread starts");

        self.phase = Phase::Running(Box::new(Session {
            captures,
            pipeline: Some(pipeline),
            events,
            levels: [0.0; 2],
            peaks: [0.0; 2],
            window: Some(window),
            writing: Some(writing),
            file,
        }));
    }

    fn sources(&self) -> Vec<SourceView> {
        let microphone = (self.world.microphone_permission)();
        Source::ALL
            .into_iter()
            .map(|source| {
                let (state, level, peak) = match &self.phase {
                    Phase::Running(running) => {
                        let i = index(source);
                        let opened = &running.captures[i].1;
                        let state = probe::state(
                            source,
                            opened.as_ref().err(),
                            opened.as_ref().ok().and_then(|o| o.failure()),
                            microphone,
                            running.peaks[i],
                        );
                        (state, running.levels[i], running.peaks[i])
                    }
                    // Before Start the microphone's refusal is already known, and said.
                    _ if source == Source::Microphone && microphone == Permission::Refused => {
                        (SourceState::NotPermitted, 0.0, 0.0)
                    }
                    _ => (SourceState::Off, 0.0, 0.0),
                };
                let (state, reason) = probe::state_name(&state);
                SourceView {
                    source: probe::source_name(source),
                    speaker: talknavi_core::Speaker::from(source).label().into(),
                    state,
                    reason,
                    level,
                    peak,
                }
            })
            .collect()
    }

    fn view(&self) -> AppView {
        AppView {
            phase: match self.phase {
                Phase::Idle => talknavi_view::Phase::Idle,
                Phase::Starting => talknavi_view::Phase::Starting,
                Phase::Running(_) => talknavi_view::Phase::Running,
                Phase::Finishing => talknavi_view::Phase::Finishing,
            },
            sources: self.sources(),
            model: self.model.clone(),
            probing: self.probing,
            file: self.file.as_ref().map(|path| path.display().to_string()),
            failure: self.failure.clone(),
            file_failure: self.file_failure.clone(),
            unsaved: self.unsaved.as_ref().map_or(0, TranscriptWriter::waiting),
        }
    }

    /// Takes the writer of a session that has ended, after its last try: kept while lines of it
    /// are not in the file.
    fn keep(&mut self, writer: TranscriptWriter, result: std::io::Result<()>) {
        if let Some(path) = writer.path() {
            self.file = Some(path.into());
        }
        match (writer.waiting(), result) {
            (0, _) => self.file_failure = None,
            (lines, result) => {
                let reason = result
                    .err()
                    .map_or("writing failed".into(), |e| e.to_string());
                self.file_failure = Some(not_in_file(lines, &reason));
                self.unsaved = Some(writer);
            }
        }
    }

    /// Tells the window what it shows now, if that differs from what it was last told.
    fn tell(&mut self) -> AppView {
        let view = self.view();
        if self.told.as_ref() != Some(&view) {
            self.told = Some(view.clone());
            (self.world.notify)(Notice::State(view.clone()));
        }
        view
    }
}

/// Takes in what the running session's threads have reported.
fn take_in(
    running: &mut Session,
    failure: &mut Option<String>,
    file_failure: &mut Option<String>,
    path: &mut Option<PathBuf>,
) {
    running.levels = [0.0; 2];
    for event in running.events.try_iter() {
        match event {
            Event::Level(source, level) => {
                let i = index(source);
                running.levels[i] = running.levels[i].max(level);
                running.peaks[i] = running.peaks[i].max(level);
            }
            Event::RecognitionFailed(reason) => {
                *failure = Some(format!(
                    "A part of the speech could not be recognised ({reason}). The session goes on."
                ));
            }
        }
    }
    let file = running.file.lock().unwrap_or_else(|e| e.into_inner());
    if file.path.is_some() {
        *path = file.path.clone();
    }
    // The file's failure is apart from the session's: it goes when writing works again.
    *file_failure = file.failure.as_deref().map(cannot_write);
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::time::{Duration, Instant};
    use talknavi_core::SAMPLE_RATE;
    use talknavi_view::Phase as Shown;
    use talknavi_view::{SourceName, SourceStatus};
    use time::macros::datetime;

    /// An open source that tells when it is released, and can be made to fail.
    struct Fake {
        source: Source,
        hands: Hands,
    }
    impl Opened for Fake {
        fn failure(&self) -> Option<String> {
            self.hands.lost.lock().unwrap().get(&self.source).cloned()
        }
    }
    impl Drop for Fake {
        fn drop(&mut self) {
            // The device stops delivering.
            self.hands.sinks.lock().unwrap().remove(&self.source);
            self.hands.released.lock().unwrap().push(self.source);
        }
    }

    /// What a test holds of the world it gave the recorder.
    #[derive(Clone, Default)]
    pub(crate) struct Hands {
        /// Where each open source's audio goes.
        sinks: Arc<Mutex<HashMap<Source, Sender<Chunk>>>>,
        opened: Arc<Mutex<Vec<Source>>>,
        released: Arc<Mutex<Vec<Source>>>,
        /// Sources that do not open, with the error.
        refuse: Arc<Mutex<HashMap<Source, CaptureError>>>,
        /// Sources lost while open, with the reason.
        lost: Arc<Mutex<HashMap<Source, String>>>,
        notices: Arc<Mutex<Vec<Notice>>>,
        pub(crate) permission: Arc<Mutex<Option<Permission>>>,
        /// While true, opening a source waits, as when macOS asks for a permission.
        hold: Arc<Mutex<bool>>,
        /// While true, opening a source panics, as a broken device library might.
        explode: Arc<Mutex<bool>>,
    }

    impl Hands {
        fn say(&self, source: Source, samples: Vec<f32>) {
            let chunk = Chunk {
                samples,
                rate: SAMPLE_RATE,
                channels: 1,
            };
            self.sinks.lock().unwrap()[&source].send(chunk).unwrap();
        }

        fn lines(&self) -> Vec<LineView> {
            self.notices
                .lock()
                .unwrap()
                .iter()
                .filter_map(|notice| match notice {
                    Notice::Line(line) => Some(line.clone()),
                    Notice::State(_) => None,
                })
                .collect()
        }

        fn states(&self) -> Vec<AppView> {
            self.notices
                .lock()
                .unwrap()
                .iter()
                .filter_map(|notice| match notice {
                    Notice::State(view) => Some(view.clone()),
                    Notice::Line(_) => None,
                })
                .collect()
        }
    }

    pub(crate) fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "talknavi-session-{name}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    pub(crate) fn world(transcripts: PathBuf) -> (World, Hands) {
        let hands = Hands::default();
        let (h, n, p) = (hands.clone(), hands.clone(), hands.clone());
        let world = World {
            open: Arc::new(move |source, sink| {
                while *h.hold.lock().unwrap() {
                    std::thread::sleep(Duration::from_millis(1));
                }
                assert!(
                    !*h.explode.lock().unwrap(),
                    "opening the device broke (this panic is expected)"
                );
                if let Some(error) = h.refuse.lock().unwrap().get(&source) {
                    return Err(error.clone());
                }
                h.sinks.lock().unwrap().insert(source, sink);
                h.opened.lock().unwrap().push(source);
                Ok(Box::new(Fake {
                    source,
                    hands: h.clone(),
                }) as Box<dyn Opened>)
            }),
            microphone_permission: Box::new(move || {
                p.permission.lock().unwrap().unwrap_or(Permission::Granted)
            }),
            clock: Arc::new(|| datetime!(2026-12-18 14:00:00 UTC)),
            transcripts,
            notify: Arc::new(move |notice| n.notices.lock().unwrap().push(notice)),
        };
        (world, hands)
    }

    /// Names an utterance by its length: stands in for a model.
    fn scripted() -> Box<dyn Recognizer> {
        Box::new(|samples: &[f32]| -> anyhow::Result<Option<String>> {
            let seconds = samples.len() as f32 / SAMPLE_RATE as f32;
            Ok(Some(format!("about {} s", seconds.round())))
        })
    }

    fn ready(name: &str) -> (Recorder, Hands, PathBuf) {
        let dir = temp(name);
        let (world, hands) = world(dir.clone());
        let recorder = Recorder::new(world);
        recorder.set_recognizer(scripted());
        // As the model's setup says once the model is loaded.
        recorder.set_model(ModelView {
            state: talknavi_view::ModelStatus::Ready,
            ..ModelView::default()
        });
        (recorder, hands, dir)
    }

    fn tone(seconds: f32) -> Vec<f32> {
        (0..(SAMPLE_RATE as f32 * seconds) as usize)
            .map(|n| 0.3 * (n as f32 * 0.12).sin())
            .collect()
    }

    fn silence(seconds: f32) -> Vec<f32> {
        vec![0.0; (SAMPLE_RATE as f32 * seconds) as usize]
    }

    fn until(what: &str, done: impl Fn() -> bool) {
        let started = Instant::now();
        while !done() {
            assert!(started.elapsed() < Duration::from_secs(10), "never: {what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn state_of(view: &AppView, source: SourceName) -> SourceStatus {
        view.sources
            .iter()
            .find(|s| s.source == source)
            .unwrap()
            .state
    }

    #[test]
    fn a_session_goes_from_idle_to_running_to_finishing_to_idle() {
        let (recorder, hands, dir) = ready("states");
        assert_eq!(recorder.view().phase, Shown::Idle);
        assert!(hands.opened.lock().unwrap().is_empty());

        assert_eq!(recorder.start().phase, Shown::Running);
        assert_eq!(
            *hands.opened.lock().unwrap(),
            [Source::Microphone, Source::ComputerAudio]
        );

        hands.say(
            Source::Microphone,
            [silence(0.5), tone(2.0), silence(1.0)].concat(),
        );
        until("the line reaches the window", || !hands.lines().is_empty());
        assert_eq!(
            hands.lines(),
            [LineView {
                sequence: 1,
                time: "13:59:56".into(),
                speaker: "me".into(),
                text: "about 2 s".into(),
            }]
        );

        let stopping = recorder.stop().phase;
        assert!(
            stopping == Shown::Finishing || stopping == Shown::Idle,
            "{stopping:?}"
        );
        until("the session is idle again", || {
            recorder.view().phase == Shown::Idle
        });
        // No capture exists outside a running session.
        assert_eq!(hands.released.lock().unwrap().len(), 2);
        assert!(hands.sinks.lock().unwrap().is_empty());

        let file = recorder.view().file.expect("the session wrote a file");
        assert!(file.starts_with(dir.to_str().unwrap()), "{file}");
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "talknavi transcript — started 2026-12-18 14:00\n[13:59:56] me: about 2 s\n"
        );
        // The window was told each state, in order.
        let mut told: Vec<Shown> = hands.states().into_iter().map(|v| v.phase).collect();
        told.dedup();
        assert!(
            told == [
                Shown::Idle,
                Shown::Starting,
                Shown::Running,
                Shown::Finishing,
                Shown::Idle
            ] || told == [Shown::Idle, Shown::Starting, Shown::Running, Shown::Idle],
            "{told:?}"
        );
    }

    #[test]
    fn each_side_gets_its_own_label() {
        let (recorder, hands, _) = ready("labels");
        recorder.start();
        hands.say(
            Source::ComputerAudio,
            [silence(0.5), tone(1.0), silence(1.0)].concat(),
        );
        until("other's line", || hands.lines().len() == 1);
        hands.say(
            Source::Microphone,
            [silence(0.5), tone(3.0), silence(1.0)].concat(),
        );
        until("my line", || hands.lines().len() == 2);
        let lines: Vec<(String, String)> = hands
            .lines()
            .into_iter()
            .map(|l| (l.speaker, l.text))
            .collect();
        assert_eq!(
            lines,
            [
                ("other".into(), "about 1 s".into()),
                ("me".into(), "about 3 s".into())
            ]
        );
        recorder.stop();
        until("idle", || recorder.view().phase == Shown::Idle);
    }

    #[test]
    fn speech_still_open_at_stop_reaches_the_window_and_the_file() {
        // US2, scenario 1: Stop in the middle of a sentence.
        let (recorder, hands, _) = ready("late");
        recorder.start();
        hands.say(Source::Microphone, [silence(0.5), tone(2.0)].concat());
        // Give the cutter's thread the audio before the device is released.
        recorder.tick();
        until("the audio was taken in", || {
            recorder.tick();
            recorder.view().sources[0].peak > 0.0
        });
        recorder.stop();
        until("idle", || recorder.view().phase == Shown::Idle);
        assert_eq!(hands.lines().len(), 1);
        let file = recorder.view().file.expect("a file");
        assert!(
            std::fs::read_to_string(file)
                .unwrap()
                .contains("me: about 2 s")
        );
    }

    #[test]
    fn start_is_refused_while_the_last_session_is_being_finished() {
        let dir = temp("finishing");
        let (world, hands) = world(dir);
        let recorder = Recorder::new(world);
        // A model that takes as long as the test wants.
        let (go, wait) = channel::<()>();
        let wait = Mutex::new(wait);
        recorder.set_recognizer(Box::new(
            move |_: &[f32]| -> anyhow::Result<Option<String>> {
                let _ = wait.lock().unwrap().recv();
                Ok(Some("late".into()))
            },
        ));
        recorder.start();
        hands.say(
            Source::Microphone,
            [silence(0.5), tone(2.0), silence(1.0)].concat(),
        );
        until("the audio was taken in", || {
            recorder.tick();
            recorder.view().sources[0].peak > 0.0
        });
        assert_eq!(recorder.stop().phase, Shown::Finishing);
        assert_eq!(recorder.start().phase, Shown::Finishing);
        assert_eq!(
            hands.opened.lock().unwrap().len(),
            2,
            "nothing was opened again"
        );
        // Stop again changes nothing either.
        assert_eq!(recorder.stop().phase, Shown::Finishing);

        go.send(()).unwrap();
        until("idle", || recorder.view().phase == Shown::Idle);
        assert_eq!(hands.lines().len(), 1);
        assert_eq!(recorder.start().phase, Shown::Running);
        recorder.stop();
        drop(go);
        until("idle again", || recorder.view().phase == Shown::Idle);
    }

    #[test]
    fn without_a_model_start_does_nothing() {
        let (world, hands) = world(temp("no-model"));
        let recorder = Recorder::new(world);
        assert_eq!(recorder.start().phase, Shown::Idle);
        assert!(hands.opened.lock().unwrap().is_empty());
    }

    #[test]
    fn one_source_that_does_not_open_leaves_the_other_transcribed() {
        let (recorder, hands, _) = ready("one");
        hands
            .refuse
            .lock()
            .unwrap()
            .insert(Source::ComputerAudio, CaptureError::NoDevice);
        let view = recorder.start();
        assert_eq!(view.phase, Shown::Running);
        assert_eq!(state_of(&view, SourceName::Computer), SourceStatus::Failed);
        assert_eq!(
            state_of(&view, SourceName::Microphone),
            SourceStatus::Waiting
        );

        hands.say(
            Source::Microphone,
            [silence(0.5), tone(1.0), silence(1.0)].concat(),
        );
        until("my line", || hands.lines().len() == 1);
        recorder.tick();
        assert_eq!(
            state_of(&recorder.view(), SourceName::Microphone),
            SourceStatus::Capturing
        );
        recorder.stop();
        until("idle", || recorder.view().phase == Shown::Idle);
    }

    #[test]
    fn a_refused_microphone_is_said_before_start_and_the_computer_is_still_transcribed() {
        let (recorder, hands, _) = ready("refused");
        *hands.permission.lock().unwrap() = Some(Permission::Refused);
        assert_eq!(
            state_of(&recorder.view(), SourceName::Microphone),
            SourceStatus::NotPermitted
        );
        assert_eq!(
            state_of(&recorder.view(), SourceName::Computer),
            SourceStatus::Off
        );

        let view = recorder.start();
        assert_eq!(view.phase, Shown::Running);
        assert_eq!(
            state_of(&view, SourceName::Microphone),
            SourceStatus::NotPermitted
        );
        // Silent until something plays: refused or not, the app cannot tell (FR-020).
        assert_eq!(state_of(&view, SourceName::Computer), SourceStatus::Waiting);
        recorder.stop();
        until("idle", || recorder.view().phase == Shown::Idle);
    }

    #[test]
    fn when_no_source_opens_the_session_does_not_start_and_says_why() {
        let (recorder, hands, _) = ready("none");
        {
            let mut refuse = hands.refuse.lock().unwrap();
            refuse.insert(Source::Microphone, CaptureError::NotPermitted);
            refuse.insert(Source::ComputerAudio, CaptureError::NoDevice);
        }
        let view = recorder.start();
        assert_eq!(view.phase, Shown::Idle);
        assert_eq!(
            view.failure.as_deref(),
            Some(
                "Nothing can be transcribed, so the session did not start (me: not permitted; \
                 other: there is no audio device)."
            )
        );
        assert_eq!(view.file, None);
        // It can be tried again.
        hands.refuse.lock().unwrap().clear();
        assert_eq!(recorder.start().phase, Shown::Running);
        assert_eq!(recorder.view().failure, None);
        recorder.stop();
        until("idle", || recorder.view().phase == Shown::Idle);
    }

    #[test]
    fn a_source_lost_during_the_session_is_shown_and_the_other_goes_on() {
        let (recorder, hands, _) = ready("lost");
        recorder.start();
        hands
            .lost
            .lock()
            .unwrap()
            .insert(Source::Microphone, "the device went away".into());
        recorder.tick();
        let view = recorder.view();
        assert_eq!(view.phase, Shown::Running);
        assert_eq!(
            state_of(&view, SourceName::Microphone),
            SourceStatus::Failed
        );
        assert_eq!(
            view.sources[0].reason.as_deref(),
            Some("the device went away")
        );
        // The window was told without being asked.
        assert_eq!(hands.states().last(), Some(&view));

        hands.say(
            Source::ComputerAudio,
            [silence(0.5), tone(1.0), silence(1.0)].concat(),
        );
        until("other's line", || hands.lines().len() == 1);
        recorder.stop();
        until("idle", || recorder.view().phase == Shown::Idle);
        assert!(recorder.view().file.is_some(), "the file is intact");
    }

    #[test]
    fn a_file_that_cannot_be_written_is_said_and_the_lines_still_show() {
        let dir = temp("unwritable");
        // A file where the folder should be.
        let blocked = dir.join("not-a-folder");
        std::fs::write(&blocked, "x").unwrap();
        let (world, hands) = world(blocked.clone());
        let recorder = Recorder::new(world);
        recorder.set_recognizer(scripted());
        recorder.start();
        hands.say(
            Source::Microphone,
            [silence(0.5), tone(1.0), silence(1.0)].concat(),
        );
        until("the line shows", || hands.lines().len() == 1);
        until("the failure is said", || {
            recorder.tick();
            recorder.view().file_failure.is_some()
        });
        let failure = recorder.view().file_failure.unwrap();
        assert!(
            failure.starts_with("The transcript file cannot be written (")
                && failure.ends_with(
                    "). The lines stay in the window and are written when it works again."
                ),
            "{failure}"
        );
        assert_eq!(recorder.view().phase, Shown::Running);

        // Writing works again: the next line brings the missed one along, and the message goes.
        std::fs::remove_file(&blocked).unwrap();
        hands.say(Source::Microphone, [tone(2.0), silence(1.0)].concat());
        until("the second line shows", || hands.lines().len() == 2);
        until("the message goes", || {
            recorder.tick();
            recorder.view().file_failure.is_none()
        });
        recorder.stop();
        until("idle", || recorder.view().phase == Shown::Idle);
        let file = recorder.view().file.expect("a file");
        let text = std::fs::read_to_string(file).unwrap();
        // Both lines, the missed one first.
        let first = text.find("me: about 1 s\n");
        let second = text.find("me: about 2 s\n");
        assert!(first.is_some() && first < second, "{text}");
        assert_eq!(recorder.view().unsaved, 0);
    }

    #[test]
    fn lines_not_in_the_file_at_stop_are_said_and_can_be_written_later() {
        let dir = temp("unwritable-at-stop");
        let blocked = dir.join("not-a-folder");
        std::fs::write(&blocked, "x").unwrap();
        let (world, hands) = world(blocked.clone());
        let recorder = Recorder::new(world);
        recorder.set_recognizer(scripted());
        recorder.start();
        hands.say(
            Source::Microphone,
            [silence(0.5), tone(1.0), silence(1.0)].concat(),
        );
        until("the line shows", || hands.lines().len() == 1);
        recorder.stop();
        until("idle", || recorder.view().phase == Shown::Idle);
        let view = recorder.view();
        assert_eq!(view.unsaved, 1);
        let said = view
            .file_failure
            .expect("the lines not in the file are said");
        assert!(
            said.starts_with("1 line is not in the transcript file"),
            "{said}"
        );

        // Still failing: nothing changes.
        assert_eq!(recorder.retry_file().unsaved, 1);
        // Working again.
        std::fs::remove_file(&blocked).unwrap();
        let view = recorder.retry_file();
        assert_eq!((view.unsaved, view.file_failure), (0, None));
        let text = std::fs::read_to_string(view.file.expect("a file")).unwrap();
        assert!(text.ends_with("me: about 1 s\n"), "{text}");
    }

    #[test]
    fn a_failed_recognition_is_said_and_the_session_goes_on() {
        let (world, hands) = world(temp("recognition"));
        let recorder = Recorder::new(world);
        let mut first = true;
        recorder.set_recognizer(Box::new(
            move |_: &[f32]| -> anyhow::Result<Option<String>> {
                if std::mem::take(&mut first) {
                    anyhow::bail!("the model broke")
                }
                Ok(Some("fine".into()))
            },
        ));
        recorder.start();
        hands.say(
            Source::Microphone,
            [silence(0.5), tone(1.0), silence(1.0)].concat(),
        );
        until("the failure is said", || {
            recorder.tick();
            recorder.view().failure.is_some()
        });
        assert_eq!(
            recorder.view().failure.as_deref(),
            Some(
                "A part of the speech could not be recognised (the model broke). The session goes on."
            )
        );
        hands.say(Source::Microphone, [tone(1.0), silence(1.0)].concat());
        until("the next line", || hands.lines().len() == 1);
        recorder.stop();
        until("idle", || recorder.view().phase == Shown::Idle);
    }

    #[test]
    fn while_the_probe_holds_the_devices_start_is_refused_and_the_window_knows() {
        let (recorder, hands, _) = ready("probing");
        assert!(recorder.view().can_start());
        let hold = recorder.begin_probe().expect("no session, no other probe");
        let view = recorder.view();
        assert!(view.probing && !view.can_start());
        // A second probe is refused too.
        assert!(recorder.begin_probe().is_none());
        assert_eq!(recorder.start().phase, Shown::Idle);
        assert!(hands.opened.lock().unwrap().is_empty());
        // The window was told without asking.
        assert_eq!(hands.states().last(), Some(&view));

        drop(hold);
        assert!(recorder.view().can_start());
        assert_eq!(recorder.start().phase, Shown::Running);
        // No probe during a session: the session holds the devices.
        assert!(recorder.begin_probe().is_none());
        recorder.stop();
        until("idle", || recorder.view().phase == Shown::Idle);
    }

    #[test]
    fn while_the_devices_open_the_recorder_answers_and_says_it_is_starting() {
        let (recorder, hands, _) = ready("starting");
        *hands.hold.lock().unwrap() = true;
        let starting = {
            let recorder = recorder.clone();
            std::thread::spawn(move || recorder.start())
        };
        until("the devices are being opened", || {
            recorder.view().phase == Shown::Starting
        });
        // The other commands answer meanwhile, and refuse what cannot work yet.
        assert!(!recorder.view().can_start() && !recorder.view().can_probe());
        assert!(recorder.begin_probe().is_none());
        assert_eq!(recorder.start().phase, Shown::Starting);
        assert_eq!(recorder.stop().phase, Shown::Starting);
        assert_eq!(recorder.retry_file().phase, Shown::Starting);
        recorder.tick();

        *hands.hold.lock().unwrap() = false;
        assert_eq!(starting.join().unwrap().phase, Shown::Running);
        assert_eq!(
            *hands.opened.lock().unwrap(),
            [Source::Microphone, Source::ComputerAudio]
        );
        recorder.stop();
        until("idle", || recorder.view().phase == Shown::Idle);
    }

    #[test]
    fn a_start_that_breaks_while_the_devices_open_leaves_start_possible() {
        let (recorder, hands, _) = ready("start-breaks");
        *hands.explode.lock().unwrap() = true;
        let started = {
            let recorder = recorder.clone();
            std::thread::spawn(move || recorder.start()).join()
        };
        assert!(started.is_err());
        let view = recorder.view();
        assert_eq!(view.phase, Shown::Idle);
        assert!(view.can_start() && view.can_probe());
        assert_eq!(
            view.failure.as_deref(),
            Some("The session did not start: opening the devices failed.")
        );
        // The window was told.
        assert_eq!(hands.states().last(), Some(&view));

        *hands.explode.lock().unwrap() = false;
        assert_eq!(recorder.start().phase, Shown::Running);
        recorder.stop();
        until("idle", || recorder.view().phase == Shown::Idle);
    }

    #[test]
    fn a_probe_that_breaks_still_gives_the_devices_back() {
        let (recorder, _, _) = ready("probe-breaks");
        let hold = recorder.begin_probe().expect("no session, no other probe");
        let ended = std::thread::spawn(move || {
            let _hold = hold;
            panic!("the probe broke (this panic is expected)");
        })
        .join();
        assert!(ended.is_err());
        assert!(recorder.view().can_start());
    }

    #[test]
    fn the_window_is_told_only_when_what_it_shows_changes() {
        let (recorder, hands, _) = ready("quiet");
        recorder.tick();
        recorder.tick();
        assert_eq!(hands.states().len(), 1);
        recorder.start();
        let told = hands.states().len();
        recorder.tick();
        recorder.tick();
        assert_eq!(hands.states().len(), told);
        recorder.stop();
        until("idle", || recorder.view().phase == Shown::Idle);
    }
}
