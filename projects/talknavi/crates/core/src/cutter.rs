//! Cuts 16 kHz mono audio into utterances by its level (specs/014-talknavi-transcript/research.md, R9).
//!
//! Speech starts when the level stays above a threshold relative to a running noise floor; an
//! utterance ends after a stretch of quiet; one that grows too long for the model's window is cut at
//! its quietest recent point; a very short one is dropped. Audio outside an utterance is discarded
//! at once.

use std::collections::VecDeque;

use crate::SAMPLE_RATE;

/// 20 ms.
const FRAME: usize = SAMPLE_RATE as usize / 50;

#[derive(Clone, Debug)]
pub struct CutterConfig {
    /// Consecutive loud frames that start an utterance.
    pub start_frames: usize,
    /// Quiet that ends an utterance, in frames (0.6 s).
    pub end_frames: usize,
    /// The longest utterance, in frames (25 s; Whisper's window is 30 s).
    pub max_frames: usize,
    /// How far back the quietest point is looked for when an utterance is cut, in frames (5 s).
    pub cut_window_frames: usize,
    /// Loud audio an utterance must hold to be kept, in frames (0.3 s).
    pub min_voiced_frames: usize,
    /// Audio kept from before the start and after the end, in frames (0.2 s).
    pub margin_frames: usize,
    /// Frames at the very start that set the noise floor (0.2 s).
    pub calibration_frames: usize,
    /// The loudest a room is taken to be at the start (RMS). Above it, the first frames are
    /// somebody already speaking, and must not be taken for the room.
    pub loudest_room: f32,
    /// A level that has not dipped for this long is the room, not speech, in frames (3 s).
    pub steady_frames: usize,
    /// A frame is loud when its level is this many times the noise floor…
    pub floor_ratio: f32,
    /// …and at least this (RMS, full scale is 1).
    pub min_level: f32,
}

impl Default for CutterConfig {
    fn default() -> Self {
        Self {
            start_frames: 3,
            end_frames: 30,
            max_frames: 25 * 50,
            cut_window_frames: 5 * 50,
            min_voiced_frames: 15,
            margin_frames: 10,
            calibration_frames: 10,
            loudest_room: 0.007,
            steady_frames: 150,
            floor_ratio: 3.0,
            min_level: 0.004,
        }
    }
}

/// A stretch of speech, positioned in samples since the cutter's first sample.
#[derive(Clone, Debug, PartialEq)]
pub struct Cut {
    pub start_sample: u64,
    pub samples: Vec<f32>,
}

/// An utterance that has started and not yet ended.
struct OpenUtterance {
    start_sample: u64,
    samples: Vec<f32>,
    /// One entry per frame of `samples`: was it loud.
    loud: Vec<bool>,
    levels: Vec<f32>,
    quiet_run: usize,
}

/// Cuts audio into utterances, one 20 ms frame at a time. It is in one of three states:
///
/// 1. Calibrating (the first `calibration_frames`): the frames' mean level becomes the noise floor,
///    capped at `loudest_room`; the frames are kept in `recent`, in case they were speech.
/// 2. Idle (`open` is `None`): a quiet frame pulls the floor toward its level; `recent` keeps the
///    last `margin_frames`, and older audio is dropped. `start_frames` loud frames in a row open
///    an utterance that begins with `recent`.
/// 3. Open (`open` is `Some`): every frame is added. The floor only rises, to the lowest level of
///    the last `steady_frames` (a sound that never dips is the room, not speech). `end_frames`
///    quiet frames in a row close it (`close`); at `max_frames` it is cut at the quietest of the
///    last `cut_window_frames`, and the rest stays open.
///
/// A closed or cut part becomes a `Cut` only if it holds `min_voiced_frames` loud frames (`keep`).
/// A frame is loud above `floor_ratio` times the floor and above `min_level`.
pub struct Cutter {
    config: CutterConfig,
    /// Samples not yet making a whole frame.
    partial: Vec<f32>,
    /// Samples consumed as whole frames so far.
    position: u64,
    noise_floor: f32,
    loud_run: usize,
    /// The most recent frames while no utterance is open.
    recent: VecDeque<Vec<f32>>,
    open: Option<OpenUtterance>,
}

impl Cutter {
    pub fn new(config: CutterConfig) -> Self {
        Self {
            config,
            partial: Vec::new(),
            position: 0,
            noise_floor: 0.0,
            loud_run: 0,
            recent: VecDeque::new(),
            open: None,
        }
    }

    /// Takes more audio, returns the utterances it completes.
    pub fn push(&mut self, samples: &[f32]) -> Vec<Cut> {
        self.partial.extend_from_slice(samples);
        let mut done = Vec::new();
        let whole = self.partial.len() / FRAME * FRAME;
        let frames: Vec<f32> = self.partial.drain(..whole).collect();
        for frame in frames.chunks(FRAME) {
            self.frame(frame, &mut done);
            self.position += FRAME as u64;
        }
        done
    }

    /// The end of the audio: an open utterance ends here.
    pub fn flush(&mut self) -> Option<Cut> {
        self.partial.clear();
        self.loud_run = 0;
        self.recent.clear();
        let open = self.open.take()?;
        self.close(open)
    }

    /// One frame: measured, then handled by the state the cutter is in (see `Cutter`).
    fn frame(&mut self, frame: &[f32], done: &mut Vec<Cut>) {
        let level = (frame.iter().map(|s| s * s).sum::<f32>() / frame.len() as f32).sqrt();
        let frame_number = (self.position / FRAME as u64) as usize;
        if frame_number < self.config.calibration_frames {
            self.calibrating_frame(frame, level, frame_number);
            return;
        }
        let loud = level > (self.noise_floor * self.config.floor_ratio).max(self.config.min_level);
        if self.open.is_some() {
            self.open_frame(frame, level, loud, done);
        } else {
            self.idle_frame(frame, level, loud, frame_number);
        }
    }

    /// The first frames tell how loud the room is. They are kept as the most recent audio: if
    /// they were speech, the utterance that starts right after begins with them.
    fn calibrating_frame(&mut self, frame: &[f32], level: f32, frame_number: usize) {
        self.noise_floor += level / self.config.calibration_frames as f32;
        if frame_number + 1 == self.config.calibration_frames {
            self.noise_floor = self.noise_floor.min(self.config.loudest_room);
        }
        self.recent.push_back(frame.to_vec());
    }

    /// Nobody speaks: the frame is kept as recent audio, and enough loud frames in a row open an
    /// utterance that begins with it.
    fn idle_frame(&mut self, frame: &[f32], level: f32, loud: bool, frame_number: usize) {
        // The floor follows the level while nobody speaks. The frames that are about to start
        // an utterance are not the room: they must not raise it…
        if !loud {
            self.noise_floor = 0.95 * self.noise_floor + 0.05 * level;
        }
        self.loud_run = if loud { self.loud_run + 1 } else { 0 };
        self.recent.push_back(frame.to_vec());
        // Right after the first frames nothing is dropped yet: speech that began with them
        // starts an utterance within `start_frames`.
        let kept = if frame_number < self.config.calibration_frames + self.config.start_frames {
            usize::MAX
        } else {
            self.config.margin_frames.max(self.config.start_frames)
        };
        while self.recent.len() > kept {
            self.recent.pop_front();
        }
        if self.loud_run >= self.config.start_frames {
            let kept = self.recent.len();
            let mut open = OpenUtterance {
                start_sample: self.position + FRAME as u64 - (kept * FRAME) as u64,
                samples: Vec::new(),
                loud: Vec::new(),
                levels: Vec::new(),
                quiet_run: 0,
            };
            for (i, f) in self.recent.drain(..).enumerate() {
                open.samples.extend_from_slice(&f);
                // Only the frames that started the utterance are known to be loud.
                open.loud.push(i + self.config.start_frames >= kept);
                open.levels.push(if i + self.config.start_frames >= kept {
                    level
                } else {
                    0.0
                });
            }
            self.loud_run = 0;
            self.open = Some(open);
        }
    }

    /// Somebody speaks: the frame is added; enough quiet closes the utterance, and one too long
    /// for the model is cut.
    fn open_frame(&mut self, frame: &[f32], level: f32, loud: bool, done: &mut Vec<Cut>) {
        let open = self.open.as_mut().expect("an utterance is open");
        open.samples.extend_from_slice(frame);
        open.loud.push(loud);
        open.levels.push(level);
        // …and while somebody does, only when the level has not dipped for a while: speech dips
        // between words, a noise that came to stay (a fan) does not, and must not hold the
        // utterance it started open for good.
        if open.levels.len() >= self.config.steady_frames {
            let lowest = open.levels[open.levels.len() - self.config.steady_frames..]
                .iter()
                .fold(f32::MAX, |m, l| m.min(*l));
            self.noise_floor = self.noise_floor.max(lowest);
        }
        open.quiet_run = if loud { 0 } else { open.quiet_run + 1 };

        if open.quiet_run >= self.config.end_frames {
            let open = self.open.take().expect("an utterance is open");
            done.extend(self.close(open));
        } else if open.loud.len() >= self.config.max_frames {
            // Too long for the model: cut at the quietest recent frame and go on from there.
            let frames = open.loud.len();
            let from = frames - self.config.cut_window_frames.min(frames - 1);
            let cut = (from..frames)
                .min_by(|a, b| open.levels[*a].total_cmp(&open.levels[*b]))
                .unwrap_or(frames - 1)
                .max(1);
            let mut open = self.open.take().expect("an utterance is open");
            let rest = OpenUtterance {
                start_sample: open.start_sample + (cut * FRAME) as u64,
                samples: open.samples.split_off(cut * FRAME),
                loud: open.loud.split_off(cut),
                levels: open.levels.split_off(cut),
                quiet_run: open.quiet_run.min(frames - cut),
            };
            done.extend(self.keep(open));
            self.open = Some(rest);
        }
    }

    /// Ends an utterance after quiet: the quiet beyond the margin is left out.
    fn close(&self, mut open: OpenUtterance) -> Option<Cut> {
        let drop = open.quiet_run.saturating_sub(self.config.margin_frames);
        let frames = open.loud.len() - drop;
        open.samples.truncate(frames * FRAME);
        open.loud.truncate(frames);
        self.keep(open)
    }

    fn keep(&self, open: OpenUtterance) -> Option<Cut> {
        let voiced = open.loud.iter().filter(|l| **l).count();
        (voiced >= self.config.min_voiced_frames).then_some(Cut {
            start_sample: open.start_sample,
            samples: open.samples,
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn silence(seconds: f32) -> Vec<f32> {
        vec![0.0; (SAMPLE_RATE as f32 * seconds) as usize]
    }

    pub(crate) fn burst(seconds: f32, amplitude: f32) -> Vec<f32> {
        (0..(SAMPLE_RATE as f32 * seconds) as usize)
            .map(|n| {
                amplitude
                    * (2.0 * std::f32::consts::PI * 300.0 * n as f32 / SAMPLE_RATE as f32).sin()
            })
            .collect()
    }

    fn cut(audio: &[f32]) -> Vec<Cut> {
        let mut cutter = Cutter::new(CutterConfig::default());
        let mut cuts: Vec<Cut> = audio.chunks(1234).flat_map(|c| cutter.push(c)).collect();
        cuts.extend(cutter.flush());
        cuts
    }

    fn seconds(samples: usize) -> f32 {
        samples as f32 / SAMPLE_RATE as f32
    }

    #[test]
    fn silence_gives_no_utterance() {
        assert!(cut(&silence(5.0)).is_empty());
    }

    #[test]
    fn steady_noise_gives_no_utterance() {
        // A hum at a constant low level is the room, not speech.
        assert!(cut(&burst(5.0, 0.003)).is_empty());
    }

    #[test]
    fn a_burst_gives_one_utterance_with_the_right_start_and_length() {
        let audio = [silence(1.0), burst(1.0, 0.3), silence(1.5)].concat();
        let cuts = cut(&audio);
        assert_eq!(cuts.len(), 1);
        let start = seconds(cuts[0].start_sample as usize);
        assert!((0.75..=1.0).contains(&start), "starts at {start}");
        let length = seconds(cuts[0].samples.len());
        assert!((1.0..=1.5).contains(&length), "lasts {length}");
    }

    #[test]
    fn a_short_pause_does_not_end_the_utterance_and_a_long_one_does() {
        let audio = [
            silence(0.5),
            burst(1.0, 0.3),
            silence(0.3),
            burst(1.0, 0.3),
            silence(0.8),
            burst(1.0, 0.3),
            silence(1.0),
        ]
        .concat();
        let cuts = cut(&audio);
        assert_eq!(
            cuts.len(),
            2,
            "{:?}",
            cuts.iter().map(|c| c.samples.len()).collect::<Vec<_>>()
        );
        assert!(seconds(cuts[0].samples.len()) > 2.2);
    }

    #[test]
    fn forty_seconds_without_a_pause_come_in_parts_of_at_most_25_seconds() {
        // Speech without a pause still dips between words: 0.4 s of sound, 0.1 s without.
        let words: Vec<f32> = (0..80)
            .flat_map(|_| [burst(0.4, 0.3), silence(0.1)].concat())
            .collect();
        let audio = [silence(0.5), words, silence(1.0)].concat();
        let cuts = cut(&audio);
        assert_eq!(cuts.len(), 2);
        assert!(cuts.iter().all(|c| seconds(c.samples.len()) <= 25.0));
        let total: usize = cuts.iter().map(|c| c.samples.len()).sum();
        assert!(
            (39.9..=40.6).contains(&seconds(total)),
            "{}",
            seconds(total)
        );
        // The second part starts where the first ends.
        assert_eq!(
            cuts[1].start_sample,
            cuts[0].start_sample + cuts[0].samples.len() as u64
        );
    }

    #[test]
    fn a_noise_that_comes_to_stay_does_not_hold_an_utterance_open() {
        let audio = [silence(1.0), burst(20.0, 0.05)].concat();
        let cuts = cut(&audio);
        assert_eq!(cuts.len(), 1);
        assert!(
            seconds(cuts[0].samples.len()) < 4.5,
            "{}",
            seconds(cuts[0].samples.len())
        );
    }

    #[test]
    fn soft_speech_after_a_loud_start_stays_in_the_utterance() {
        // Over a room at 0.01, a loud word and then two seconds five times softer, without a pause.
        let mut audio = burst(5.0, 0.01);
        let speech = [burst(0.4, 0.4), burst(2.0, 0.08)].concat();
        for (n, s) in speech.iter().enumerate() {
            audio[SAMPLE_RATE as usize + n] += s;
        }
        let cuts = cut(&audio);
        assert_eq!(cuts.len(), 1);
        let length = seconds(cuts[0].samples.len());
        assert!((2.4..=3.0).contains(&length), "lasts {length}");
    }

    #[test]
    fn speech_from_the_very_first_sample_is_kept() {
        // Somebody is already speaking when the source opens (seen at Mac check 1: the first
        // words of a recording that starts with speech were taken for the room and lost).
        let audio = [burst(1.5, 0.1), silence(1.0)].concat();
        let cuts = cut(&audio);
        assert_eq!(cuts.len(), 1);
        assert_eq!(cuts[0].start_sample, 0);
        assert!(seconds(cuts[0].samples.len()) >= 1.5);
    }

    #[test]
    fn a_click_is_dropped() {
        let audio = [silence(1.0), burst(0.2, 0.5), silence(1.0)].concat();
        assert!(cut(&audio).is_empty());
    }

    #[test]
    fn an_utterance_still_open_at_the_end_is_kept() {
        let audio = [silence(0.5), burst(1.0, 0.3)].concat();
        assert_eq!(cut(&audio).len(), 1);
    }

    #[test]
    fn speech_over_room_noise_is_found() {
        let mut audio = burst(4.0, 0.01);
        for (n, s) in burst(1.0, 0.3).into_iter().enumerate() {
            audio[2 * SAMPLE_RATE as usize + n] += s;
        }
        let cuts = cut(&audio);
        assert_eq!(cuts.len(), 1);
        assert!((1.75..=2.0).contains(&seconds(cuts[0].start_sample as usize)));
    }
}
