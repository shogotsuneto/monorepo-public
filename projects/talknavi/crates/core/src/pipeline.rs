//! From captured audio to transcript lines (specs/014-talknavi-transcript/research.md, R1 and R9).
//!
//! One thread per source resamples and cuts utterances; one recognition thread takes utterances from
//! both sources, oldest start first, and publishes each line to the stream when it is done. A line
//! is never held back for the other source. Audio outside an utterance is dropped by the cutter, and
//! an utterance's audio is dropped when it has been recognised.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;

use time::{Duration, OffsetDateTime};

use crate::SAMPLE_RATE;
use crate::cutter::{Cutter, CutterConfig};
use crate::line::{Source, Speaker, TranscriptLine};
use crate::recognizer::Recognizer;
use crate::resample::Resampler;
use crate::stream::LineStream;

/// Audio as a device delivers it: interleaved samples with their format.
pub struct Chunk {
    pub samples: Vec<f32>,
    pub rate: u32,
    pub channels: u16,
}

/// The time now, in local time. Passed in so that the offset is read once, before any thread
/// exists, and so that tests can fix it.
pub type Clock = Arc<dyn Fn() -> OffsetDateTime + Send + Sync>;

/// What the pipeline tells besides lines.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// The loudest sample of the audio just received from a source (full scale is 1).
    Level(Source, f32),
    /// Recognising an utterance failed; the pipeline goes on with the next.
    RecognitionFailed(String),
}

/// A stretch of speech waiting to be recognised.
pub struct Utterance {
    pub source: Source,
    pub started: OffsetDateTime,
    pub samples: Vec<f32>,
}

pub struct Pipeline {
    clock: Clock,
    events: Sender<Event>,
    utterances: Option<Sender<Utterance>>,
    sources: Vec<JoinHandle<()>>,
    recognition: Option<JoinHandle<()>>,
}

impl Pipeline {
    pub fn start(
        recognizer: Box<dyn Recognizer>,
        stream: LineStream,
        clock: Clock,
        events: Sender<Event>,
    ) -> Self {
        let (utterances, waiting) = channel();
        let failures = events.clone();
        let recognition = std::thread::Builder::new()
            .name("talknavi-recognise".into())
            .spawn(move || recognise(recognizer, waiting, stream, failures))
            .expect("a thread starts");
        Self {
            clock,
            events,
            utterances: Some(utterances),
            sources: Vec::new(),
            recognition: Some(recognition),
        }
    }

    /// Where a source's audio goes. The source's thread ends when every clone of the sender is gone.
    pub fn input(&mut self, source: Source) -> Sender<Chunk> {
        let (sender, chunks) = channel();
        let utterances = self.utterances.clone().expect("the pipeline is running");
        let clock = self.clock.clone();
        let events = self.events.clone();
        let thread = std::thread::Builder::new()
            .name(format!("talknavi-cut-{source:?}"))
            .spawn(move || cut(source, chunks, utterances, clock, events))
            .expect("a thread starts");
        self.sources.push(thread);
        sender
    }

    /// Ends the pipeline once every input sender has been dropped: utterances still open are ended,
    /// waiting ones are recognised, and their lines are published before this returns.
    pub fn finish(mut self) {
        for thread in self.sources.drain(..) {
            let _ = thread.join();
        }
        self.utterances = None;
        if let Some(thread) = self.recognition.take() {
            let _ = thread.join();
        }
    }
}

/// Further than this between the clock and the audio's own count of time, the audio has had a gap
/// (specs/014-talknavi-transcript/research.md, R9). Devices deliver unevenly by tens of
/// milliseconds; a device opened again or a Mac that slept leaves seconds or more.
const GAP: Duration = Duration::seconds(1);

/// How fast the audio's count of time follows the clock within `GAP`: 0.5 %, far above the drift of
/// a device's clock (about 0.01 %) and far below the unevenness of a delivery (R9).
const FOLLOW: f64 = 0.005;

fn cut(
    source: Source,
    chunks: Receiver<Chunk>,
    utterances: Sender<Utterance>,
    clock: Clock,
    events: Sender<Event>,
) {
    let mut cutter = Cutter::new(CutterConfig::default());
    let mut resampler: Option<Resampler> = None;
    // The time of the cutter's first sample, and how many samples it has been given since.
    let mut anchor: Option<OffsetDateTime> = None;
    let mut given: u64 = 0;
    let at = |origin: OffsetDateTime, sample: u64| {
        origin + Duration::seconds_f64(sample as f64 / f64::from(SAMPLE_RATE))
    };

    for chunk in chunks {
        if chunk.samples.is_empty() || chunk.channels == 0 || chunk.rate == 0 {
            continue;
        }
        let peak = chunk.samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        let _ = events.send(Event::Level(source, peak));
        // A chunk is stamped when it arrives, so its first sample is that much earlier.
        let frames = chunk.samples.len() / usize::from(chunk.channels);
        let heard = clock() - Duration::seconds_f64(frames as f64 / f64::from(chunk.rate));
        let origin = match anchor {
            Some(origin) if (heard - at(origin, given)).abs() <= GAP => {
                // The device's sample clock and the Mac's drift apart slowly, by a fraction of a
                // second an hour: the count follows the clock, by at most `FOLLOW` of the chunk's
                // length, so that one late chunk hardly moves it.
                let step = Duration::seconds_f64(FOLLOW * frames as f64 / f64::from(chunk.rate));
                origin + (heard - at(origin, given)).clamp(-step, step)
            }
            Some(before) => {
                // A gap: time passed without audio. Speech open before it ends there, and the
                // count of samples starts again from the clock.
                if let Some(done) = cutter.flush()
                    && utterances
                        .send(Utterance {
                            source,
                            started: at(before, done.start_sample),
                            samples: done.samples,
                        })
                        .is_err()
                {
                    return;
                }
                heard - Duration::seconds_f64(given as f64 / f64::from(SAMPLE_RATE))
            }
            None => heard,
        };
        anchor = Some(origin);
        // A new device may deliver another format.
        if resampler.as_ref().map(Resampler::format) != Some((chunk.rate, chunk.channels)) {
            resampler = Some(Resampler::new(chunk.rate, chunk.channels));
        }
        let samples = resampler.as_mut().expect("just set").push(&chunk.samples);
        given += samples.len() as u64;
        for done in cutter.push(&samples) {
            let started = at(origin, done.start_sample);
            if utterances
                .send(Utterance {
                    source,
                    started,
                    samples: done.samples,
                })
                .is_err()
            {
                return;
            }
        }
    }
    if let (Some(done), Some(origin)) = (cutter.flush(), anchor) {
        let _ = utterances.send(Utterance {
            source,
            started: at(origin, done.start_sample),
            samples: done.samples,
        });
    }
}

/// Takes the utterance that started first out of those waiting.
fn oldest(waiting: &mut Vec<Utterance>) -> Option<Utterance> {
    let index = (0..waiting.len()).min_by_key(|i| waiting[*i].started)?;
    Some(waiting.swap_remove(index))
}

fn recognise(
    mut recognizer: Box<dyn Recognizer>,
    incoming: Receiver<Utterance>,
    stream: LineStream,
    events: Sender<Event>,
) {
    let mut waiting: Vec<Utterance> = Vec::new();
    let mut sequence = 0;
    loop {
        if waiting.is_empty() {
            match incoming.recv() {
                Ok(utterance) => waiting.push(utterance),
                Err(_) => return, // every source has ended and nothing waits
            }
        }
        waiting.extend(incoming.try_iter());
        let Some(utterance) = oldest(&mut waiting) else {
            continue;
        };
        match recognizer.recognize(&utterance.samples) {
            Ok(Some(text)) => {
                if let Some(line) = TranscriptLine::new(
                    utterance.started,
                    Speaker::from(utterance.source),
                    &text,
                    sequence + 1,
                ) {
                    sequence += 1;
                    stream.publish(line);
                }
            }
            Ok(None) => {}
            Err(error) => {
                let _ = events.send(Event::RecognitionFailed(crate::brief(&format!(
                    "{error:#}"
                ))));
            }
        }
        // `utterance`, with its audio, is dropped here.
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cutter::tests::{burst, silence};
    use time::macros::datetime;

    const T0: OffsetDateTime = datetime!(2026-12-18 14:00:00 +9);

    /// Chunks arriving at the pace of their audio, without a gap.
    fn steady() -> Clock {
        arrivals(usize::MAX, 0.0)
    }

    /// Names an utterance by how loud it is: stands in for a model.
    fn by_loudness() -> Box<dyn Recognizer> {
        Box::new(|samples: &[f32]| -> anyhow::Result<Option<String>> {
            let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            Ok(match peak {
                p if p > 0.4 => Some("loud".to_string()),
                p if p > 0.15 => Some("soft".to_string()),
                p if p > 0.08 => None, // heard, but no speech in it
                _ => anyhow::bail!("too quiet to recognise"),
            })
        })
    }

    fn feed(input: &Sender<Chunk>, audio: &[f32]) {
        // 100 ms chunks of 16 kHz mono
        for samples in audio.chunks(1600) {
            input
                .send(Chunk {
                    samples: samples.to_vec(),
                    rate: SAMPLE_RATE,
                    channels: 1,
                })
                .unwrap();
        }
    }

    #[test]
    fn two_sources_give_lines_with_their_speaker_start_time_and_sequence() {
        let stream = LineStream::new();
        let lines = stream.subscribe();
        let (events, _kept) = channel();
        let mut pipeline = Pipeline::start(by_loudness(), stream, steady(), events);
        let microphone = pipeline.input(Source::Microphone);
        let computer = pipeline.input(Source::ComputerAudio);

        feed(
            &microphone,
            &[silence(1.0), burst(1.0, 0.5), silence(1.0)].concat(),
        );
        feed(
            &computer,
            &[silence(2.0), burst(1.0, 0.2), silence(1.0)].concat(),
        );
        drop((microphone, computer));
        pipeline.finish();

        let mut lines: Vec<TranscriptLine> = lines.try_iter().collect();
        assert_eq!(lines.len(), 2);
        // Sequence follows the order of completion and counts from 1.
        assert_eq!(
            lines.iter().map(|l| l.sequence).collect::<Vec<_>>(),
            vec![1, 2]
        );
        lines.sort_by_key(|l| l.started);
        assert_eq!(
            (lines[0].speaker, lines[0].text.as_str()),
            (Speaker::Me, "loud")
        );
        assert_eq!(
            (lines[1].speaker, lines[1].text.as_str()),
            (Speaker::Other, "soft")
        );
        // The first chunk (100 ms) arrived at T0 + 0.1 s, so the audio began at T0.
        let offset = |l: &TranscriptLine| (l.started - T0).as_seconds_f64();
        assert!(
            (0.7..=1.05).contains(&offset(&lines[0])),
            "{}",
            offset(&lines[0])
        );
        assert!(
            (1.7..=2.05).contains(&offset(&lines[1])),
            "{}",
            offset(&lines[1])
        );
    }

    #[test]
    fn silence_and_audio_without_speech_give_no_line_and_a_failure_is_reported() {
        let stream = LineStream::new();
        let lines = stream.subscribe();
        let (events, reported) = channel();
        let mut pipeline = Pipeline::start(by_loudness(), stream, steady(), events);
        let microphone = pipeline.input(Source::Microphone);
        feed(
            &microphone,
            &[
                silence(3.0),
                burst(1.0, 0.1),
                silence(1.0),
                burst(1.0, 0.05),
                silence(1.0),
                burst(1.0, 0.5),
                silence(1.0),
            ]
            .concat(),
        );
        drop(microphone);
        pipeline.finish();

        // Only the last burst is speech; the pipeline went on after the failure before it.
        assert_eq!(
            lines.try_iter().map(|l| l.text).collect::<Vec<_>>(),
            vec!["loud"]
        );
        let failures: Vec<Event> = reported
            .try_iter()
            .filter(|e| matches!(e, Event::RecognitionFailed(_)))
            .collect();
        assert_eq!(
            failures,
            vec![Event::RecognitionFailed("too quiet to recognise".into())]
        );
    }

    #[test]
    fn levels_are_reported_per_source() {
        let stream = LineStream::new();
        let (events, reported) = channel();
        let mut pipeline = Pipeline::start(by_loudness(), stream, steady(), events);
        let computer = pipeline.input(Source::ComputerAudio);
        feed(&computer, &burst(0.2, 0.5));
        drop(computer);
        pipeline.finish();
        let levels: Vec<Event> = reported.try_iter().collect();
        assert_eq!(levels.len(), 2);
        assert!(matches!(levels[0], Event::Level(Source::ComputerAudio, peak) if peak > 0.4));
    }

    #[test]
    fn a_change_of_format_in_mid_stream_is_followed() {
        let stream = LineStream::new();
        let lines = stream.subscribe();
        let (events, _kept) = channel();
        let mut pipeline = Pipeline::start(by_loudness(), stream, steady(), events);
        let microphone = pipeline.input(Source::Microphone);
        feed(&microphone, &silence(1.0));
        // The same second of speech, now from a 48 kHz stereo device.
        let stereo: Vec<f32> = (0..48_000)
            .flat_map(|n| {
                let s = 0.5 * (2.0 * std::f32::consts::PI * 300.0 * n as f32 / 48_000.0).sin();
                [s, s]
            })
            .collect();
        for samples in stereo.chunks(9600) {
            microphone
                .send(Chunk {
                    samples: samples.to_vec(),
                    rate: 48_000,
                    channels: 2,
                })
                .unwrap();
        }
        feed(&microphone, &silence(1.0));
        drop(microphone);
        pipeline.finish();
        assert_eq!(
            lines.try_iter().map(|l| l.text).collect::<Vec<_>>(),
            vec!["loud"]
        );
    }

    /// A clock that gives each chunk the time it arrived: the first 100 ms chunk at T0 + 0.1 s, the
    /// next 0.1 s later, and so on, with a pause of `gap` seconds in front of chunk `gap_at`. Each
    /// source's thread reads the clock once per chunk, in order, so each thread is counted apart.
    fn arrivals(gap_at: usize, gap: f64) -> Clock {
        let calls = std::sync::Mutex::new(std::collections::HashMap::new());
        Arc::new(move || {
            let mut calls = calls.lock().unwrap();
            let count = calls.entry(std::thread::current().id()).or_insert(0);
            let n = *count;
            *count += 1;
            let paused = if n >= gap_at { gap } else { 0.0 };
            T0 + Duration::seconds_f64(0.1 * (n + 1) as f64 + paused)
        })
    }

    fn lines_of(clock: Clock, audio: &[f32]) -> Vec<TranscriptLine> {
        let stream = LineStream::new();
        let lines = stream.subscribe();
        let (events, _kept) = channel();
        let mut pipeline = Pipeline::start(by_loudness(), stream, clock, events);
        let microphone = pipeline.input(Source::Microphone);
        feed(&microphone, audio);
        drop(microphone);
        pipeline.finish();
        lines.try_iter().collect()
    }

    #[test]
    fn after_a_gap_in_the_audio_lines_have_the_time_they_were_said() {
        // Speech at 1 s; then a minute without audio (a device opened again, the Mac asleep); then
        // speech 1 s after the audio resumes. 30 chunks of 100 ms come before the gap.
        let audio = [
            silence(1.0),
            burst(1.0, 0.5),
            silence(1.0),
            silence(1.0),
            burst(1.0, 0.5),
            silence(1.0),
        ]
        .concat();
        let lines = lines_of(arrivals(30, 60.0), &audio);
        let offsets: Vec<f64> = lines
            .iter()
            .map(|l| (l.started - T0).as_seconds_f64())
            .collect();
        assert_eq!(offsets.len(), 2, "{offsets:?}");
        assert!((0.7..=1.05).contains(&offsets[0]), "{offsets:?}");
        assert!((63.7..=64.05).contains(&offsets[1]), "{offsets:?}");
    }

    #[test]
    fn speech_before_and_after_a_gap_is_not_joined() {
        // The audio stops in the middle of speech and resumes in the middle of speech.
        let audio = [silence(1.0), burst(1.0, 0.5), burst(1.0, 0.5), silence(1.0)].concat();
        let lines = lines_of(arrivals(20, 60.0), &audio);
        assert_eq!(lines.len(), 2, "one line for each side of the gap");
        assert!((lines[1].started - lines[0].started).as_seconds_f64() > 59.0);
    }

    #[test]
    fn audio_that_arrives_unevenly_but_without_a_gap_keeps_its_times() {
        // Devices deliver in bursts: a chunk late by half a second is not a gap.
        let audio = [silence(1.0), burst(1.0, 0.5), silence(1.0)].concat();
        let lines = lines_of(arrivals(12, 0.5), &audio);
        assert_eq!(lines.len(), 1);
        let offset = (lines[0].started - T0).as_seconds_f64();
        assert!((0.7..=1.05).contains(&offset), "{offset}");
    }

    /// A clock that runs `fast` (0.002 is 0.2 %) ahead of the audio's own count of time: the
    /// device's sample clock and the Mac's drift apart. Counted per thread, as `arrivals`.
    fn drifting(fast: f64) -> Clock {
        let calls = std::sync::Mutex::new(std::collections::HashMap::new());
        Arc::new(move || {
            let mut calls = calls.lock().unwrap();
            let count = calls.entry(std::thread::current().id()).or_insert(0);
            *count += 1;
            T0 + Duration::seconds_f64(0.1 * f64::from(*count) * (1.0 + fast))
        })
    }

    #[test]
    fn a_slow_drift_between_the_device_and_the_clock_does_not_split_speech() {
        // At 0.2 % the drift passes a second (`GAP`) after 500 s: speech from 495 s to 505 s spans
        // that point.
        let audio = [silence(495.0), burst(10.0, 0.5), silence(2.0)].concat();
        let lines = lines_of(drifting(0.002), &audio);
        assert_eq!(lines.len(), 1, "the drift is not a gap");
        // When it was said, by the clock: 495 s of audio took 495 × 1.002 s.
        let offset = (lines[0].started - T0).as_seconds_f64();
        assert!((495.6..=496.1).contains(&offset), "{offset}");
    }

    #[test]
    fn waiting_utterances_are_taken_oldest_start_first() {
        let utterance = |seconds: i64, source| Utterance {
            source,
            started: T0 + Duration::seconds(seconds),
            samples: vec![],
        };
        let mut waiting = vec![
            utterance(5, Source::Microphone),
            utterance(2, Source::ComputerAudio),
            utterance(9, Source::Microphone),
        ];
        let order: Vec<i64> = std::iter::from_fn(|| oldest(&mut waiting))
            .map(|u| (u.started - T0).whole_seconds())
            .collect();
        assert_eq!(order, vec![2, 5, 9]);
    }
}
