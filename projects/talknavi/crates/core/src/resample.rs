//! From what a device delivers (any rate, any number of channels, interleaved) to 16 kHz mono.
//!
//! Channels are averaged; a windowed-sinc low-pass filter removes what the lower rate cannot carry,
//! and the output is read between the filtered samples by linear interpolation. Written here instead
//! of using a library: one fixed target rate and speech-quality needs make it sixty lines
//! (specs/014-talknavi-transcript/research.md, R9; the pull request says why the plan's library was
//! not used).

use crate::SAMPLE_RATE;

const TAPS: usize = 63;

pub struct Resampler {
    rate: u32,
    channels: usize,
    taps: Vec<f32>,
    /// Mono input not yet fully consumed; starts with half a filter of silence.
    buffer: Vec<f32>,
    /// Where in `buffer` the next output sample is read.
    position: f64,
    step: f64,
}

impl Resampler {
    pub fn new(rate: u32, channels: u16) -> Self {
        let rate = rate.max(1);
        // Cut off a little below half the lower of the two rates.
        let cutoff = 0.45 * f64::from(rate.min(SAMPLE_RATE)) / f64::from(rate);
        let middle = (TAPS / 2) as f64;
        let mut taps: Vec<f32> = (0..TAPS)
            .map(|k| {
                let x = k as f64 - middle;
                let sinc = if x == 0.0 {
                    2.0 * cutoff
                } else {
                    (2.0 * std::f64::consts::PI * cutoff * x).sin() / (std::f64::consts::PI * x)
                };
                let window =
                    0.54 - 0.46 * (2.0 * std::f64::consts::PI * k as f64 / (TAPS - 1) as f64).cos();
                (sinc * window) as f32
            })
            .collect();
        let sum: f32 = taps.iter().sum();
        taps.iter_mut().for_each(|t| *t /= sum);
        Self {
            rate,
            channels: usize::from(channels.max(1)),
            taps,
            buffer: vec![0.0; TAPS / 2],
            position: (TAPS / 2) as f64,
            step: f64::from(rate) / f64::from(SAMPLE_RATE),
        }
    }

    /// The rate and channel count this resampler was made for.
    pub fn format(&self) -> (u32, u16) {
        (self.rate, self.channels as u16)
    }

    /// Takes interleaved samples, returns the 16 kHz mono samples they complete.
    pub fn push(&mut self, interleaved: &[f32]) -> Vec<f32> {
        self.buffer.extend(
            interleaved
                .chunks(self.channels)
                .map(|frame| frame.iter().sum::<f32>() / frame.len() as f32),
        );
        let half = TAPS / 2;
        let mut out = Vec::with_capacity(
            (interleaved.len() as f64 / self.channels as f64 / self.step) as usize + 1,
        );
        while self.position as usize + 1 + half < self.buffer.len() {
            let index = self.position as usize;
            let fraction = (self.position - index as f64) as f32;
            let a = self.filtered(index);
            let b = self.filtered(index + 1);
            out.push(a + (b - a) * fraction);
            self.position += self.step;
        }
        // Keep only what the filter still needs.
        let consumed = (self.position as usize).saturating_sub(half);
        self.buffer.drain(..consumed);
        self.position -= consumed as f64;
        out
    }

    fn filtered(&self, index: usize) -> f32 {
        let start = index - TAPS / 2;
        self.taps
            .iter()
            .zip(&self.buffer[start..start + TAPS])
            .map(|(t, s)| t * s)
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(rate: u32, channels: usize, hz: f32, seconds: f32) -> Vec<f32> {
        let frames = (rate as f32 * seconds) as usize;
        (0..frames)
            .flat_map(|n| {
                let s = 0.5 * (2.0 * std::f32::consts::PI * hz * n as f32 / rate as f32).sin();
                std::iter::repeat_n(s, channels)
            })
            .collect()
    }

    fn resample(rate: u32, channels: u16, input: &[f32], chunk: usize) -> Vec<f32> {
        let mut resampler = Resampler::new(rate, channels);
        input
            .chunks(chunk)
            .flat_map(|c| resampler.push(c))
            .collect()
    }

    fn crossings(samples: &[f32]) -> usize {
        samples
            .windows(2)
            .filter(|w| w[0] < 0.0 && w[1] >= 0.0)
            .count()
    }

    fn peak(samples: &[f32]) -> f32 {
        samples.iter().fold(0.0, |m, s| m.max(s.abs()))
    }

    #[test]
    fn a_48k_stereo_tone_keeps_its_length_pitch_and_level() {
        let out = resample(48_000, 2, &tone(48_000, 2, 440.0, 1.0), 960);
        assert!(
            (15_900..=16_000).contains(&out.len()),
            "{} samples",
            out.len()
        );
        assert!(
            (438..=441).contains(&crossings(&out)),
            "{} cycles",
            crossings(&out)
        );
        assert!(
            (0.45..=0.55).contains(&peak(&out[1000..])),
            "peak {}",
            peak(&out[1000..])
        );
    }

    #[test]
    fn an_8k_mono_tone_is_filled_in_and_keeps_its_length_pitch_and_level() {
        // A Bluetooth headset's microphone during a call: fewer samples than 16 kHz, so samples
        // are filled in between them.
        let out = resample(8_000, 1, &tone(8_000, 1, 440.0, 1.0), 160);
        assert!(
            (15_900..=16_000).contains(&out.len()),
            "{} samples",
            out.len()
        );
        assert!(
            (438..=441).contains(&crossings(&out)),
            "{} cycles",
            crossings(&out)
        );
        assert!(
            (0.45..=0.55).contains(&peak(&out[1000..])),
            "peak {}",
            peak(&out[1000..])
        );
    }

    #[test]
    fn a_44100_mono_tone_keeps_its_pitch() {
        let out = resample(44_100, 1, &tone(44_100, 1, 1000.0, 1.0), 441);
        assert!(
            (15_900..=16_000).contains(&out.len()),
            "{} samples",
            out.len()
        );
        assert!(
            (995..=1001).contains(&crossings(&out)),
            "{} cycles",
            crossings(&out)
        );
    }

    #[test]
    fn what_16k_cannot_carry_is_removed() {
        let out = resample(48_000, 1, &tone(48_000, 1, 12_000.0, 1.0), 4800);
        assert!(peak(&out[1000..]) < 0.02, "peak {}", peak(&out[1000..]));
    }

    #[test]
    fn the_chunk_size_does_not_change_the_result() {
        let input = tone(48_000, 2, 440.0, 0.5);
        let a = resample(48_000, 2, &input, 96);
        let b = resample(48_000, 2, &input, 9600);
        assert_eq!(a.len(), b.len());
        assert!(a.iter().zip(&b).all(|(x, y)| (x - y).abs() < 1e-6));
    }

    #[test]
    fn audio_already_at_16k_passes_almost_unchanged() {
        let out = resample(16_000, 1, &tone(16_000, 1, 440.0, 1.0), 1600);
        assert!((438..=441).contains(&crossings(&out)));
        assert!((0.45..=0.55).contains(&peak(&out[1000..])));
    }
}
