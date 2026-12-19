//! Whisper behind core's `Recognizer`, with candle (specs/014-talknavi-transcript/research.md, R3).
//!
//! One utterance of at most 30 seconds in, its text out: the language is detected per utterance,
//! decoding is greedy and without timestamps. Adapted from candle's Whisper example
//! (candle-examples/examples/whisper, MIT or Apache-2.0).

use std::path::Path;

use anyhow::{Context, anyhow, bail};
use candle_core::{Device, IndexOp, Tensor};
use candle_nn::VarBuilder;
use candle_transformers::models::whisper::{self as m, Config, audio, model::Whisper as Model};
use talknavi_core::Recognizer;
use tokenizers::Tokenizer;

/// Where the model runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Compute {
    /// The GPU where there is one this build can use (Metal on macOS), else the CPU.
    Auto,
    Cpu,
}

pub struct Whisper {
    model: Model,
    tokenizer: Tokenizer,
    filters: Vec<f32>,
    device: Device,
    /// Why the GPU is not used, when it was tried and refused.
    gpu_refused: Option<String>,
    sot: u32,
    eot: u32,
    transcribe: u32,
    no_timestamps: u32,
    no_speech: u32,
    /// Language tokens: every id in this range.
    languages: std::ops::Range<u32>,
    /// Tokens never chosen, by id.
    suppressed: Vec<bool>,
    /// Tokens not chosen as the first of the text.
    suppressed_first: Vec<u32>,
}

/// Longest text, in tokens: half the decoder's window, as in OpenAI's implementation.
fn longest(config: &Config) -> usize {
    config.max_target_positions / 2
}

impl Whisper {
    /// Loads the model from a directory holding `config.json`, `tokenizer.json` and
    /// `model.safetensors`.
    pub fn load(directory: &Path, compute: Compute) -> anyhow::Result<Self> {
        Self::load_files(
            &directory.join("config.json"),
            &directory.join("tokenizer.json"),
            &directory.join("model.safetensors"),
            compute,
        )
    }

    pub fn load_files(
        config: &Path,
        tokenizer: &Path,
        weights: &Path,
        compute: Compute,
    ) -> anyhow::Result<Self> {
        let (device, gpu_refused) = device(compute);
        let text = std::fs::read_to_string(config)
            .with_context(|| format!("reading {}", config.display()))?;
        let mut json: serde_json::Value =
            serde_json::from_str(&text).context("the model's config.json")?;
        // large-v3-turbo writes `"suppress_tokens": null`, which candle's type does not accept.
        if json
            .get("suppress_tokens")
            .is_some_and(serde_json::Value::is_null)
        {
            json["suppress_tokens"] = serde_json::json!([]);
        }
        let suppressed_first: Vec<u32> = json
            .get("begin_suppress_tokens")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();
        let config: Config = serde_json::from_value(json).context("the model's config.json")?;

        let tokenizer = Tokenizer::from_file(tokenizer)
            .map_err(|e| anyhow!("the model's tokenizer.json: {e}"))?;
        let id = |token: &str| {
            tokenizer
                .token_to_id(token)
                .with_context(|| format!("the tokenizer has no {token}"))
        };
        let (sot, eot) = (id(m::SOT_TOKEN)?, id(m::EOT_TOKEN)?);
        let (transcribe, translate) = (id(m::TRANSCRIBE_TOKEN)?, id(m::TRANSLATE_TOKEN)?);
        let no_timestamps = id(m::NO_TIMESTAMPS_TOKEN)?;
        let no_speech = m::NO_SPEECH_TOKENS
            .iter()
            .find_map(|token| tokenizer.token_to_id(token))
            .context("the tokenizer has no token for \"no speech\"")?;
        if translate <= sot + 1 {
            bail!("the model is not multilingual");
        }

        // Never chosen: what the model's configuration lists (sounds that are not speech), and every
        // special token after the end-of-text token (languages, tasks, timestamps).
        let mut suppressed = vec![false; config.vocab_size];
        for token in &config.suppress_tokens {
            if let Some(slot) = suppressed.get_mut(*token as usize) {
                *slot = true;
            }
        }
        suppressed
            .iter_mut()
            .skip(eot as usize + 1)
            .for_each(|slot| *slot = true);
        suppressed[eot as usize] = false;

        // Safety: the file is mapped read-only and was checked against its SHA-256 before it got its
        // name (model.rs); it is not written while the app runs.
        let weights = unsafe { VarBuilder::from_mmaped_safetensors(&[weights], m::DTYPE, &device) }
            .with_context(|| format!("loading {}", weights.display()))?;
        let filters = crate::mel::filters(config.num_mel_bins);
        let model = Model::load(&weights, config).context("the model's weights")?;
        Ok(Self {
            model,
            tokenizer,
            filters,
            device,
            gpu_refused,
            sot,
            eot,
            transcribe,
            no_timestamps,
            no_speech,
            languages: sot + 1..translate,
            suppressed,
            suppressed_first,
        })
    }

    /// Where the model runs: "metal" or "cpu".
    pub fn device_name(&self) -> &'static str {
        if self.device.is_metal() {
            "metal"
        } else {
            "cpu"
        }
    }

    /// Why the model runs on the CPU although the GPU was asked for: the GPU's first error.
    pub fn gpu_refused(&self) -> Option<&str> {
        self.gpu_refused.as_deref()
    }

    /// The scores of the next token after `tokens`, given the encoded audio.
    fn next(&mut self, tokens: &[u32], audio: &Tensor, first: bool) -> anyhow::Result<Vec<f32>> {
        let input = Tensor::new(tokens, &self.device)?.unsqueeze(0)?;
        let states = self.model.decoder.forward(&input, audio, first)?;
        let last = states.i((..1, tokens.len() - 1..))?;
        Ok(self
            .model
            .decoder
            .final_linear(&last)?
            .i(0)?
            .i(0)?
            .to_vec1::<f32>()?)
    }
}

/// The device to run on, and why it is not the GPU when the GPU was tried and refused.
fn device(compute: Compute) -> (Device, Option<String>) {
    #[cfg(target_os = "macos")]
    if compute == Compute::Auto {
        match Device::new_metal(0).and_then(|device| probe(&device).map(|()| device)) {
            Ok(device) => return (device, None),
            Err(error) => return (Device::Cpu, Some(talknavi_core::brief(&error.to_string()))),
        }
    }
    let _ = compute;
    (Device::Cpu, None)
}

/// One small matrix product, read back. Metal compiles its kernels when they are first used, and on
/// a Mac whose shader compiler refuses them every recognition would fail; this finds out at once
/// (specs/014-talknavi-transcript/research.md, R3).
#[cfg(target_os = "macos")]
fn probe(device: &Device) -> candle_core::Result<()> {
    let ones = Tensor::ones((2, 2), candle_core::DType::F32, device)?;
    ones.matmul(&ones)?.to_vec2::<f32>()?;
    Ok(())
}

/// ln(sum(exp(x))), computed without overflow.
fn log_sum_exp(scores: impl Iterator<Item = f32> + Clone) -> f32 {
    let max = scores.clone().fold(f32::NEG_INFINITY, f32::max);
    max + scores.map(|s| (s - max).exp()).sum::<f32>().ln()
}

/// What the model made of one utterance, before deciding whether it is speech.
#[derive(Clone, Debug, PartialEq)]
pub struct Heard {
    pub text: String,
    /// The language the model detected, as its code ("en", "ja").
    pub language: String,
    /// The model's probability that the audio holds no speech.
    pub no_speech: f32,
    /// The mean log probability of the tokens chosen.
    pub confidence: f32,
}

impl Heard {
    /// Whether to drop the text: the model itself says there is probably no speech. OpenAI's rule
    /// also asks that the words be unsure, which lets through the "you" the model writes, quite
    /// sure of itself, for silence and noise (measured with `tiny`: 0.94 and 0.86 against 0.07 for
    /// speech). Here an utterance is a few seconds cut by level, so the stricter rule loses little.
    pub fn is_no_speech(&self) -> bool {
        self.text.is_empty() || f64::from(self.no_speech) > m::NO_SPEECH_THRESHOLD
    }
}

impl Recognizer for Whisper {
    fn recognize(&mut self, samples: &[f32]) -> anyhow::Result<Option<String>> {
        if samples.is_empty() {
            return Ok(None);
        }
        let heard = self.hear(samples)?;
        Ok((!heard.is_no_speech()).then_some(heard.text))
    }
}

impl Whisper {
    pub fn hear(&mut self, samples: &[f32]) -> anyhow::Result<Heard> {
        // The model takes 30 seconds; the cutter gives less. Longer audio loses its end.
        let samples = &samples[..samples.len().min(m::N_SAMPLES)];
        let config = self.model.config.clone();
        let mel = audio::pcm_to_mel(&config, samples, &self.filters);
        let frames = mel.len() / config.num_mel_bins;
        let mel = Tensor::from_vec(mel, (1, config.num_mel_bins, frames), &self.device)?.narrow(
            2,
            0,
            m::N_FRAMES,
        )?;
        let audio = self.model.encoder.forward(&mel, true)?;

        // After the start token the model scores the language, and "no speech".
        let scores = self.next(&[self.sot], &audio, true)?;
        let no_speech =
            (scores[self.no_speech as usize] - log_sum_exp(scores.iter().copied())).exp();
        let language = self
            .languages
            .clone()
            .max_by(|a, b| scores[*a as usize].total_cmp(&scores[*b as usize]))
            .context("the model has no language token")?;

        let mut tokens = vec![self.sot, language, self.transcribe, self.no_timestamps];
        let prompt = tokens.len();
        let mut log_probability = 0.0;
        for step in 0..longest(&config) {
            let mut scores = self.next(&tokens, &audio, false)?;
            for (score, suppressed) in scores.iter_mut().zip(&self.suppressed) {
                if *suppressed {
                    *score = f32::NEG_INFINITY;
                }
            }
            if step == 0 {
                for token in &self.suppressed_first {
                    scores[*token as usize] = f32::NEG_INFINITY;
                }
            }
            let (token, score) = scores
                .iter()
                .copied()
                .enumerate()
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .context("the model gave no scores")?;
            log_probability += score - log_sum_exp(scores.iter().copied());
            if token as u32 == self.eot {
                break;
            }
            tokens.push(token as u32);
        }
        self.model.reset_kv_cache();

        let text = self
            .tokenizer
            .decode(&tokens[prompt..], true)
            .map_err(|e| anyhow!("decoding the text: {e}"))?;
        let language = self.tokenizer.id_to_token(language).unwrap_or_default();
        Ok(Heard {
            text: text.trim().to_string(),
            language: language
                .trim_matches(|c| c == '<' || c == '|' || c == '>')
                .to_string(),
            no_speech,
            confidence: log_probability / (tokens.len() - prompt + 1) as f32,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_sum_exp_is_stable_for_large_scores() {
        let scores = [1000.0f32, 1000.0];
        assert!((log_sum_exp(scores.iter().copied()) - (1000.0 + 2.0f32.ln())).abs() < 1e-3);
        let with_suppressed = [0.0f32, f32::NEG_INFINITY];
        assert_eq!(log_sum_exp(with_suppressed.iter().copied()), 0.0);
    }
}
