# Contract: the parts and the commands

Interfaces a later feature builds on (FR-022), and the commands a person runs. Signatures are
sketches: names may change in implementation, the shape may not without a note in the pull request.

## The line stream (`core`)

```rust
pub struct LineStream { /* … */ }
impl LineStream {
    pub fn publish(&self, line: TranscriptLine);
    /// Every line published after this call, in order. Dropping the receiver unsubscribes.
    pub fn subscribe(&self) -> std::sync::mpsc::Receiver<TranscriptLine>;
}
```

- Every subscriber receives every line published after it subscribed, in `sequence` order.
- A slow or gone subscriber never blocks `publish` or another subscriber.
- A later feature (a summary, a term lookup) is a subscriber. It needs nothing from `capture` or
  `recognize`.

## The recogniser (`core` defines, `recognize` implements)

```rust
pub trait Recognizer: Send {
    /// 16 kHz mono samples of one utterance. `None` when the audio holds no speech.
    fn recognize(&mut self, samples: &[f32]) -> anyhow::Result<Option<String>>;
}
```

The engine can be replaced behind this trait (research R3). Tests use a scripted implementation.

## Capture (`capture`)

```rust
pub fn open(source: Source, sink: Sender<Chunk>) -> Result<Capture, CaptureError>;
```

`Chunk` is samples with their sample rate and channel count, as the device delivers them; `core`
resamples. Dropping `Capture` stops the device. Off macOS, `open` returns `CaptureError::Unsupported`.

## Commands

| Command | Where | What it does |
|---|---|---|
| `bazel run //projects/talknavi:run` | Mac | builds and signs `talknavi.app`, opens it |
| `bazel run //projects/talknavi/crates/app -- transcribe [--model NAME] FILE.wav` | Mac, container | recognises a WAV file through the same cutter and recogniser as the app; prints the lines, then the audio's length, the time taken and their ratio. Downloads the model after asking, if missing |
| `probe`, chosen in the app's first window or by `open talknavi.app --args probe` | Mac | opens both sources for 10 s and shows each one's level and state; recognises nothing, writes nothing |

`transcribe` and `probe` exist for the hand checks (research R12) and stay as diagnostic tools.

Exit codes of `transcribe`: 0 done; 1 the file cannot be read or is not WAV; 2 the model is missing
and the download was declined or failed.
