//! The real `tiny` model on a short public recording: the known sentence comes out
//! (specs/014-talknavi-transcript/research.md, R8). The model and the recording are downloaded by
//! Bazel, pinned by SHA-256 (root MODULE.bazel); they are not in the repository.

use std::path::PathBuf;

use talknavi_core::Recognizer;
use talknavi_core::cutter::{Cutter, CutterConfig};
use talknavi_recognize::{Compute, Whisper};

/// A file Bazel put beside the test.
fn file(variable: &str) -> PathBuf {
    let runfiles = std::env::var("TEST_SRCDIR").expect("run with `bazel test`");
    PathBuf::from(runfiles)
        .join(std::env::var(variable).unwrap_or_else(|_| panic!("{variable} is not set")))
}

fn recording() -> Vec<f32> {
    let mut reader = hound::WavReader::open(file("JFK_WAV")).unwrap();
    let spec = reader.spec();
    assert_eq!(
        (spec.sample_rate, spec.channels, spec.bits_per_sample),
        (16_000, 1, 16)
    );
    reader
        .samples::<i16>()
        .map(|s| f32::from(s.unwrap()) / 32768.0)
        .collect()
}

fn words(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == ' ')
        .collect()
}

#[test]
fn the_known_sentence_comes_out_and_silence_gives_nothing() {
    let mut whisper = Whisper::load_files(
        &file("TINY_CONFIG"),
        &file("TINY_TOKENIZER"),
        &file("TINY_WEIGHTS"),
        Compute::Cpu,
    )
    .unwrap();
    let recording = recording();

    let text = whisper
        .recognize(&recording)
        .unwrap()
        .expect("speech is recognised");
    let heard = words(&text);
    assert!(
        heard.contains("ask not what your country can do for you"),
        "heard: {text}"
    );
    assert!(
        heard.contains("what you can do for your country"),
        "heard: {text}"
    );

    // A second utterance on the same model: nothing is left over from the first, and neither
    // silence nor a hiss becomes a word.
    assert_eq!(
        whisper.recognize(&vec![0.0; 16_000 * 2]).unwrap(),
        None,
        "two seconds of silence"
    );
    let hiss: Vec<f32> = (0..32_000u32)
        .map(|n| ((n.wrapping_mul(2_654_435_761) >> 16) as f32 / 32768.0 - 1.0) * 0.01)
        .collect();
    assert_eq!(
        whisper.recognize(&hiss).unwrap(),
        None,
        "two seconds of hiss"
    );
    let heard = whisper.hear(&recording).unwrap();
    assert_eq!(heard.language, "en");

    // Through the cutter, as in the app: the speaker's pauses make four utterances. The smallest
    // model mishears the shortest one ("Ask not", one second on its own), so the check is on the
    // longer ones.
    let mut cutter = Cutter::new(CutterConfig::default());
    let mut cuts = cutter.push(&recording);
    cuts.extend(cutter.flush());
    assert_eq!(cuts.len(), 4);
    let mut pieces = Vec::new();
    for cut in &cuts {
        pieces.extend(whisper.recognize(&cut.samples).unwrap());
    }
    let heard = words(&pieces.join(" "));
    assert!(
        heard.contains("what your country can do for you"),
        "heard: {pieces:?}"
    );
    assert!(
        heard.contains("ask what you can do for your country"),
        "heard: {pieces:?}"
    );
}
