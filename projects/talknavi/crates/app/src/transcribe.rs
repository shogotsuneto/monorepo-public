//! The `transcribe` command: a WAV file through the same cutter and recogniser as the app
//! (specs/014-talknavi-transcript/contracts/parts.md). A diagnostic tool: it is how recognition and
//! its speed are checked on a machine without opening a window or a microphone.

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::Context;
use clap::Parser;
use talknavi_core::cutter::{Cut, Cutter, CutterConfig};
use talknavi_core::resample::Resampler;
use talknavi_core::{Recognizer, SAMPLE_RATE, brief};
use talknavi_recognize::model::{self, Fetch, ModelPin, State};
use talknavi_recognize::{Compute, Whisper};

/// Done.
pub const DONE: u8 = 0;
/// The file cannot be read or is not WAV.
pub const BAD_FILE: u8 = 1;
/// The model is missing and the download was declined or failed.
pub const NO_MODEL: u8 = 2;
/// The command line is wrong.
pub const USAGE: u8 = 64;

#[derive(Parser, Debug)]
#[command(
    name = "transcribe",
    about = "Recognises a WAV file as talknavi would, and prints the speed"
)]
pub struct Options {
    /// tiny, base, small or large-v3-turbo
    #[arg(long, default_value = crate::DEFAULT_MODEL)]
    pub model: String,
    /// Run on the CPU also where a GPU could be used
    #[arg(long)]
    pub cpu: bool,
    pub file: PathBuf,
}

/// A loaded model, and where it runs ("cpu", "metal").
pub type Loaded = (Box<dyn Recognizer>, String);

/// What the command needs from outside: replaced in tests.
pub struct World<'a> {
    /// Answers to questions are read here.
    pub input: &'a mut dyn BufRead,
    pub output: &'a mut dyn Write,
    pub errors: &'a mut dyn Write,
    /// The folder for all models.
    pub models: Option<PathBuf>,
    pub fetch: &'a dyn Fetch,
    /// Loads the model in a directory.
    pub load: &'a dyn Fn(&Path, Compute) -> anyhow::Result<Loaded>,
}

/// The real loader.
pub fn load_whisper(directory: &Path, compute: Compute) -> anyhow::Result<Loaded> {
    let whisper = Whisper::load(directory, compute)?;
    let device = match whisper.gpu_refused() {
        Some(reason) => format!(
            "{} (the GPU could not be used: {reason})",
            whisper.device_name()
        ),
        None => whisper.device_name().to_string(),
    };
    Ok((Box::new(whisper), device))
}

/// Reads a WAV file of any rate, channel count and sample format into 16 kHz mono.
pub fn read_wav(path: &Path) -> anyhow::Result<Vec<f32>> {
    let mut reader = hound::WavReader::open(path)
        .with_context(|| format!("{} is not a WAV file", path.display()))?;
    let spec = reader.spec();
    let interleaved: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => reader.samples::<f32>().collect::<Result<_, _>>()?,
        hound::SampleFormat::Int => {
            let full_scale = (1u64 << (spec.bits_per_sample - 1)) as f32;
            reader
                .samples::<i32>()
                .map(|s| s.map(|s| s as f32 / full_scale))
                .collect::<Result<_, _>>()?
        }
    };
    let mut resampler = Resampler::new(spec.sample_rate, spec.channels);
    let mut samples = resampler.push(&interleaved);
    // Push the filter's tail out.
    samples.extend(resampler.push(&vec![0.0; 64 * usize::from(spec.channels)]));
    Ok(samples)
}

/// The utterances of a recording, as the app would cut them.
pub fn cut(samples: &[f32]) -> Vec<Cut> {
    let mut cutter = Cutter::new(CutterConfig::default());
    // In pieces of 100 ms, as capture delivers.
    let mut cuts: Vec<Cut> = samples
        .chunks(SAMPLE_RATE as usize / 10)
        .flat_map(|chunk| cutter.push(chunk))
        .collect();
    cuts.extend(cutter.flush());
    cuts
}

fn seconds(samples: usize) -> f64 {
    samples as f64 / f64::from(SAMPLE_RATE)
}

/// Recognises each utterance and prints a line for each: where it starts in the recording, how long
/// it is, how long recognising it took, and its text. Returns the time spent recognising.
pub fn recognise(
    cuts: &[Cut],
    recognizer: &mut dyn Recognizer,
    output: &mut dyn Write,
) -> anyhow::Result<Duration> {
    let mut total = Duration::ZERO;
    for cut in cuts {
        let started = Instant::now();
        let text = recognizer.recognize(&cut.samples)?;
        let took = started.elapsed();
        total += took;
        let at = seconds(cut.start_sample as usize);
        writeln!(
            output,
            "[{:02}:{:04.1}] {:4.1} s of speech, {:5.2} s to recognise: {}",
            (at / 60.0) as u64,
            at % 60.0,
            seconds(cut.samples.len()),
            took.as_secs_f64(),
            text.as_deref().unwrap_or("(no speech)")
        )?;
    }
    Ok(total)
}

/// Makes sure the model is on disk, asking before a download. `None` when it is not, with the
/// reason already written.
fn model_directory(pin: &'static ModelPin, world: &mut World) -> anyhow::Result<Option<PathBuf>> {
    let Some(models) = world.models.clone() else {
        writeln!(world.errors, "No home folder: nowhere to keep the model.")?;
        return Ok(None);
    };
    let megabytes = |bytes: u64| bytes.div_ceil(1_000_000);
    let have = match pin.state(&models) {
        State::Ready => return Ok(Some(pin.directory(&models))),
        State::Missing => 0,
        State::Partial(bytes) => bytes,
    };
    write!(
        world.output,
        "The model \"{}\" is not on this machine. Download {} MB from huggingface.co into\n{}? [y/N] ",
        pin.name,
        megabytes(pin.total_size() - have),
        pin.directory(&models).display()
    )?;
    world.output.flush()?;
    let mut answer = String::new();
    world.input.read_line(&mut answer)?;
    if !matches!(answer.trim(), "y" | "Y" | "yes") {
        writeln!(world.errors, "Not downloaded.")?;
        return Ok(None);
    }
    let mut shown = u64::MAX;
    let errors = &mut *world.errors;
    let mut progress = |done: u64, total: u64| {
        // A line every 5 %.
        let step = done * 20 / total.max(1);
        if step != shown {
            shown = step;
            let _ = writeln!(errors, "  {} of {} MB", megabytes(done), megabytes(total));
        }
        true
    };
    match model::download(pin, &models, world.fetch, &mut progress) {
        Ok(directory) => Ok(Some(directory)),
        Err(error) => {
            writeln!(
                world.errors,
                "The download failed: {error:#}\nRun the command again to continue it."
            )?;
            Ok(None)
        }
    }
}

/// The whole command. Returns its exit code.
pub fn run<I, T>(arguments: I, world: &mut World) -> u8
where
    I: IntoIterator<Item = T>,
    T: Into<std::ffi::OsString> + Clone,
{
    let options = match Options::try_parse_from(arguments) {
        Ok(options) => options,
        Err(error) => {
            let help = !error.use_stderr();
            let _ = if help {
                write!(world.output, "{error}")
            } else {
                write!(world.errors, "{error}")
            };
            return if help { DONE } else { USAGE };
        }
    };
    match run_with(&options, world) {
        Ok(code) => code,
        Err(error) => {
            let _ = writeln!(world.errors, "{}", brief(&format!("{error:#}")));
            BAD_FILE
        }
    }
}

fn run_with(options: &Options, world: &mut World) -> anyhow::Result<u8> {
    let Some(pin) = model::find(&options.model) else {
        let names: Vec<&str> = model::MODELS.iter().map(|m| m.name).collect();
        writeln!(
            world.errors,
            "No model \"{}\". The models are: {}.",
            options.model,
            names.join(", ")
        )?;
        return Ok(USAGE);
    };
    // The file first: a wrong path should not cost a download.
    let samples = match read_wav(&options.file) {
        Ok(samples) => samples,
        Err(error) => {
            writeln!(world.errors, "{error:#}")?;
            return Ok(BAD_FILE);
        }
    };
    let Some(directory) = model_directory(pin, world)? else {
        return Ok(NO_MODEL);
    };

    let started = Instant::now();
    let compute = if options.cpu {
        Compute::Cpu
    } else {
        Compute::Auto
    };
    let (mut recognizer, device) = match (world.load)(&directory, compute) {
        Ok(loaded) => loaded,
        Err(error) => {
            writeln!(
                world.errors,
                "The model could not be loaded: {}",
                brief(&format!("{error:#}"))
            )?;
            return Ok(NO_MODEL);
        }
    };
    let loading = started.elapsed();

    let cuts = cut(&samples);
    let recognising = recognise(&cuts, recognizer.as_mut(), world.output)?;
    let speech: f64 = cuts.iter().map(|cut| seconds(cut.samples.len())).sum();
    let longest = cuts
        .iter()
        .map(|cut| seconds(cut.samples.len()))
        .fold(0.0, f64::max);
    writeln!(world.output)?;
    writeln!(
        world.output,
        "model      {} on {device}, loaded in {:.1} s",
        pin.name,
        loading.as_secs_f64()
    )?;
    writeln!(
        world.output,
        "audio      {:.1} s, of which {speech:.1} s of speech in {} utterances (longest {longest:.1} s)",
        seconds(samples.len()),
        cuts.len()
    )?;
    let ratio = if recognising.is_zero() {
        f64::INFINITY
    } else {
        speech / recognising.as_secs_f64()
    };
    writeln!(
        world.output,
        "recognised in {:.1} s: {ratio:.1} times as fast as the speech",
        recognising.as_secs_f64()
    )?;
    Ok(DONE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::io;

    fn temp(name: &str) -> PathBuf {
        let base = std::env::var_os("TEST_TMPDIR")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let dir = base.join(format!("talknavi-transcribe-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// 44.1 kHz stereo, 16 bit: a second of silence, a second of tone, 1.5 s of silence, two
    /// seconds of a softer tone, a second of silence.
    fn recording(path: &Path) {
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: 44_100,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer = hound::WavWriter::create(path, spec).unwrap();
        for (seconds, amplitude) in [(1.0, 0.0), (1.0, 0.5), (1.5, 0.0), (2.0, 0.2), (1.0, 0.0)] {
            for n in 0..(44_100.0 * seconds) as usize {
                let sample =
                    amplitude * (2.0 * std::f32::consts::PI * 300.0 * n as f32 / 44_100.0).sin();
                for _ in 0..2 {
                    writer.write_sample((sample * 32767.0) as i16).unwrap();
                }
            }
        }
        writer.finalize().unwrap();
    }

    struct NoNetwork;
    impl Fetch for NoNetwork {
        fn fetch(
            &self,
            _: &str,
            _: u64,
            _: &mut dyn FnMut(&[u8]) -> io::Result<()>,
        ) -> anyhow::Result<u64> {
            anyhow::bail!("no network in tests")
        }
    }

    /// Names an utterance by its length: stands in for a model.
    fn scripted(_: &Path, _: Compute) -> anyhow::Result<Loaded> {
        let recognizer = |samples: &[f32]| -> anyhow::Result<Option<String>> {
            Ok(Some(format!(
                "about {} s",
                (seconds(samples.len())).round()
            )))
        };
        Ok((Box::new(recognizer), "script".to_string()))
    }

    /// A folder of models where "tiny" looks ready: files of the right sizes (their content is
    /// never read by the scripted recogniser).
    fn ready_models(base: &Path) -> PathBuf {
        let models = base.join("models");
        let pin = model::find("tiny").unwrap();
        let directory = pin.directory(&models);
        std::fs::create_dir_all(&directory).unwrap();
        for file in &pin.files {
            std::fs::File::create(directory.join(file.name))
                .unwrap()
                .set_len(file.size)
                .unwrap();
        }
        models
    }

    fn go(arguments: &[&str], models: Option<PathBuf>, answer: &str) -> (u8, String, String) {
        let (mut output, mut errors) = (Vec::new(), Vec::new());
        let mut input = answer.as_bytes();
        let loaded = Cell::new(false);
        let load = |directory: &Path, compute: Compute| {
            loaded.set(true);
            scripted(directory, compute)
        };
        let mut world = World {
            input: &mut input,
            output: &mut output,
            errors: &mut errors,
            models,
            fetch: &NoNetwork,
            load: &load,
        };
        let code = run(
            std::iter::once("transcribe").chain(arguments.iter().copied()),
            &mut world,
        );
        (
            code,
            String::from_utf8(output).unwrap(),
            String::from_utf8(errors).unwrap(),
        )
    }

    #[test]
    fn a_recording_gives_its_utterances_and_the_speed() {
        let dir = temp("lines");
        let wav = dir.join("meeting.wav");
        recording(&wav);
        let (code, output, errors) = go(
            &["--model", "tiny", wav.to_str().unwrap()],
            Some(ready_models(&dir)),
            "",
        );
        assert_eq!((code, errors.as_str()), (DONE, ""), "{output}");
        let lines: Vec<&str> = output.lines().collect();
        assert!(
            lines[0].starts_with("[00:00.8]") || lines[0].starts_with("[00:00.9]"),
            "{}",
            lines[0]
        );
        assert!(lines[0].ends_with(": about 1 s"), "{}", lines[0]);
        assert!(
            lines[1].starts_with("[00:03.3]") || lines[1].starts_with("[00:03.4]"),
            "{}",
            lines[1]
        );
        assert!(lines[1].ends_with(": about 2 s"), "{}", lines[1]);
        assert!(output.contains("model      tiny on script"), "{output}");
        assert!(output.contains("audio      6.5 s, of which"), "{output}");
        assert!(output.contains("in 2 utterances"), "{output}");
        assert!(output.contains("times as fast as the speech"), "{output}");
    }

    #[test]
    fn a_file_that_is_not_wav_or_not_there_ends_with_1_before_any_download() {
        let dir = temp("badfile");
        let text = dir.join("notes.txt");
        std::fs::write(&text, "not audio").unwrap();
        for file in [text, dir.join("missing.wav")] {
            let (code, output, errors) = go(
                &["--model", "tiny", file.to_str().unwrap()],
                Some(dir.join("models")),
                "y\n",
            );
            assert_eq!(code, BAD_FILE);
            assert!(errors.contains("is not a WAV file"), "{errors}");
            assert!(!output.contains("Download"), "{output}");
        }
    }

    #[test]
    fn a_missing_model_is_asked_about_and_declining_ends_with_2() {
        let dir = temp("declined");
        let wav = dir.join("meeting.wav");
        recording(&wav);
        let (code, output, errors) = go(
            &["--model", "tiny", wav.to_str().unwrap()],
            Some(dir.join("models")),
            "n\n",
        );
        assert_eq!(code, NO_MODEL);
        assert!(
            output.contains("Download 154 MB from huggingface.co"),
            "{output}"
        );
        assert!(errors.contains("Not downloaded."), "{errors}");
        assert!(
            !dir.join("models").exists(),
            "declining leaves nothing behind"
        );
    }

    #[test]
    fn a_failed_download_ends_with_2_and_says_how_to_continue() {
        let dir = temp("failed");
        let wav = dir.join("meeting.wav");
        recording(&wav);
        let (code, _, errors) = go(
            &["--model", "tiny", wav.to_str().unwrap()],
            Some(dir.join("models")),
            "y\n",
        );
        assert_eq!(code, NO_MODEL);
        assert!(
            errors.contains("The download failed") && errors.contains("no network in tests"),
            "{errors}"
        );
        assert!(
            errors.contains("Run the command again to continue it."),
            "{errors}"
        );
    }

    #[test]
    fn an_unknown_model_or_a_missing_file_argument_is_a_usage_error() {
        let (code, _, errors) = go(&["--model", "huge", "x.wav"], None, "");
        assert_eq!(code, USAGE);
        assert!(
            errors.contains("The models are: tiny, base, small, large-v3-turbo."),
            "{errors}"
        );
        let (code, _, errors) = go(&[], None, "");
        assert_eq!(code, USAGE);
        assert!(errors.contains("Usage"), "{errors}");
    }

    #[test]
    fn the_default_model_is_the_apps() {
        let options = Options::try_parse_from(["transcribe", "x.wav"]).unwrap();
        assert_eq!(options.model, crate::DEFAULT_MODEL);
        assert!(model::find(crate::DEFAULT_MODEL).is_some());
    }
}
