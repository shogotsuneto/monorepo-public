//! The mel filter bank Whisper's input is made with: triangular filters on the mel scale, as
//! librosa's `filters.mel(sr=16000, n_fft=400, n_mels=N)` makes them (Slaney scale and
//! normalisation). OpenAI's Whisper ships these as a data file; computing them needs no file.

use talknavi_core::SAMPLE_RATE;

/// Frequency bins of a 400-sample transform.
pub const BINS: usize = 201;

fn hz_to_mel(hz: f64) -> f64 {
    // Linear below 1 kHz, logarithmic above.
    if hz < 1000.0 {
        hz * 3.0 / 200.0
    } else {
        15.0 + (hz / 1000.0).ln() / (6.4f64.ln() / 27.0)
    }
}

fn mel_to_hz(mel: f64) -> f64 {
    if mel < 15.0 {
        mel * 200.0 / 3.0
    } else {
        1000.0 * ((mel - 15.0) * (6.4f64.ln() / 27.0)).exp()
    }
}

/// `mels` rows of `BINS` weights, row after row.
pub fn filters(mels: usize) -> Vec<f32> {
    let top = hz_to_mel(f64::from(SAMPLE_RATE) / 2.0);
    // The corner frequencies of the triangles: mels + 2 points evenly spaced on the mel scale.
    let corners: Vec<f64> = (0..mels + 2)
        .map(|i| mel_to_hz(top * i as f64 / (mels + 1) as f64))
        .collect();
    let mut filters = vec![0.0f32; mels * BINS];
    for m in 0..mels {
        let (low, peak, high) = (corners[m], corners[m + 1], corners[m + 2]);
        // Each filter has the same area.
        let scale = 2.0 / (high - low);
        for bin in 0..BINS {
            let hz = bin as f64 * f64::from(SAMPLE_RATE) / 2.0 / (BINS - 1) as f64;
            let weight = ((hz - low) / (peak - low))
                .min((high - hz) / (high - peak))
                .max(0.0);
            filters[m * BINS + bin] = (weight * scale) as f32;
        }
    }
    filters
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_filters_have_the_shape_and_the_area_whisper_expects() {
        for mels in [80, 128] {
            let filters = filters(mels);
            assert_eq!(filters.len(), mels * BINS);
            assert!(filters.iter().all(|w| *w >= 0.0));
            let bin_width = 40.0; // Hz
            for (m, row) in filters.chunks(BINS).enumerate() {
                assert!(row.iter().any(|w| *w > 0.0), "filter {m} is empty");
                // Wide filters, sampled finely enough, have an area of 1.
                if m > mels / 2 {
                    let area: f32 = row.iter().sum::<f32>() * bin_width;
                    assert!(
                        (0.9..=1.1).contains(&area),
                        "filter {m} of {mels}: area {area}"
                    );
                }
            }
            // The first bin (0 Hz) and the last (8 kHz) are at the corners: no weight.
            assert_eq!(filters[0], 0.0);
            assert_eq!(filters[mels * BINS - 1], 0.0);
        }
    }

    #[test]
    fn the_first_weight_is_librosas() {
        // librosa.filters.mel(sr=16000, n_fft=400, n_mels=80)[0, 1]
        let filters = filters(80);
        assert!((filters[1] - 0.024_862_59).abs() < 1e-6, "{}", filters[1]);
    }
}
