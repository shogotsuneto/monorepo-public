# Research: talknavi — live transcript with "me" and "other"

Tried in a throwaway work tree before this plan was written (agent container, Linux arm64): a crate
depending on the GUI, recognition and capture libraries below. "Tried" means built or checked there.
Nothing was run on a Mac, and no model was downloaded: `huggingface.co` is not reachable from the
container (R7). What only a Mac can show is listed in R12 and checked first (plan, "Order of work").

## R1. Parts and how they are joined

- **Decision**: four crates under `projects/talknavi/crates/`.
  - `core`: the types (`Source`, `Speaker`, `TranscriptLine`), the line stream, the cutting of audio
    into utterances, resampling, the transcript file, and the `Recognizer` trait. No audio device, no
    model, no window.
  - `recognize`: one `Recognizer`, the Whisper model (R3), and the model's download (R6).
  - `capture`: the microphone and the computer's audio (R4). Real on macOS; elsewhere it reports
    "not supported on this system".
  - `app`: the window (R2) and two commands for checks, `transcribe` and `probe` (contracts/parts.md).
- **The join**: every consumer reads `TranscriptLine`s from the line stream. The window and the file
  writer are two subscribers of equal standing; a later feature (summary, term lookup) is a third
  subscriber and a new view, with no change to capture or recognition (FR-022, SC-008). A test
  attaches a second subscriber and checks that both receive every line.
- **Threads, not async**: capture callbacks push samples into a channel per source; one thread per
  source cuts utterances; one recognition thread takes utterances from both; the stream fans lines
  out. `std::sync::mpsc` is enough; no async runtime is added for this.
- **Alternatives**: one crate with modules (the boundary a later feature must respect would be a
  convention only); a plugin interface with dynamic loading (nothing needs it yet).

## R2. The window: egui (`eframe` 0.38)

- **Decision**: `eframe`/`egui` with its default renderer (wgpu, Metal on macOS). The window is
  always on top through `ViewportBuilder::with_always_on_top`.
- **Why**: pure Rust, one process, no web view, no JavaScript toolchain; it builds under Bazel like
  any crate. Immediate-mode drawing suits a list that grows several times a minute. Its
  `system_fonts` feature (on by default) finds a font for Japanese text.
- **Tried**: builds under Bazel on Linux together with R3's crates (a 78 MB debug binary); checks for
  `aarch64-apple-darwin` (R11). Not run: the container has no display.
- **Later needs**: several panels are several egui viewports or panes; a HUD is a borderless,
  transparent viewport. Both exist in egui; neither is built now.
- **Alternatives**: Tauri (a web view and a JavaScript bundle: a second toolchain under Bazel, for a
  window with a list and a button); iced (comparable, smaller ecosystem for always-on-top and
  transparent windows); native AppKit through `objc2` (most control, cannot be built or tested off a
  Mac at all).
- **What is tested without a Mac**: the window's state (which lines are shown, follow-newest or
  scrolled back, the status texts) is a plain struct in `app`, tested without drawing. Drawing is
  checked by hand.

## R3. Speech recognition: Whisper through `candle` 0.11

- **Decision**: `candle-core`, `candle-nn`, `candle-transformers` 0.11 (its `whisper` module) and
  `tokenizers` 0.23 (the version `candle-transformers` uses, so the lockfile holds one). On macOS the
  `metal` and `accelerate` features are enabled; elsewhere the CPU. Greedy decoding without
  timestamps, language detected per utterance, adapted from candle's Whisper example (MIT/Apache-2.0;
  credited in the source).
- **Why**: pure Rust, so the same code builds under Bazel on Linux and macOS with no C++ build, and
  the recognition path can be tested in the container and CI (FR-023).
- **Tried**: builds under Bazel on Linux; checks for macOS with `metal` and `accelerate` (R11).
  `Cargo.lock` grows from 539 to 882 packages (R2's and R4's crates included); no existing version changes.
- **A build failure and its fix (tried)**: `gemm-f16` 0.19 does not compile unoptimised on arm64
  Linux ("instruction requires: fullfp16"), with Cargo as well. Compiled optimised it does, so
  `MODULE.bazel` annotates that crate with `-Copt-level=3`, for the main crate universe only.
- **Not known: speed on a Mac.** `whisper.cpp` is the proven fast engine on Apple silicon; candle's
  Metal backend is less proven. This is the plan's largest risk and is measured first, with
  `transcribe` on the person's Mac (Mac check 1, R12). If the model of R5 cannot meet FR-006, the
  fallbacks are, in order: a smaller model (R5); `whisper-rs` (whisper.cpp) behind the same
  `Recognizer` trait, which needs CMake and a C++ build under Bazel on both systems (not tried).
  A change of engine is recorded in the pull request under "Changed from the plan".
- **Alternatives**: `whisper-rs` first (best speed; its build script needs CMake, which the container
  and Bazel's sandbox do not have, and bindgen); ONNX Runtime through `ort` (its build downloads a
  prebuilt library, against pinned, checked downloads); Apple's speech framework (no download and
  good Japanese, but nothing of it runs off a Mac, so recognition could not be tested here).
- **Debug speed**: tests would run candle unoptimised. The candle crates and `gemm*` get
  `-Copt-level=3` annotations if the recognition test (R8) is too slow without; measured in implementation.

## R4. Audio capture: `cpal` 0.18, macOS only

- **Decision**: `cpal` 0.18 for both sources. The microphone is the default input device. The
  computer's audio is an input stream opened on the default **output** device, which cpal implements
  with a Core Audio process tap ("loopback recording", macOS 14.6 or later). `cpal` is a dependency
  on macOS only.
- **Why**: one library for both sources, and its macOS side is pure Rust bindings (`objc2-*`), so it
  is type-checked from Linux (R11). A process tap needs only the audio permission, not screen
  recording, and shows no screen-recording indicator.
- **Minimum macOS**: 14.6 (the spec's "recent macOS"). The README states it.
- **Why macOS only**: on Linux cpal links ALSA, which needs system headers and `pkg-config` that
  neither the container nor CI's sandbox provides. The app there has no capture, which matches the
  scope (macOS app).
- **Tried**: the calls type-check for macOS. Not run.
- **Alternatives**: ScreenCaptureKit (`screencapturekit` crate; asks for screen recording, a broader
  permission than the feature needs); a virtual audio driver such as BlackHole (an extra install,
  which the spec excludes).
- **Device changes** (edge case): cpal reports a lost device through the stream's error callback;
  `capture` then reopens the default device once and reports the source as stopped if that fails.

## R5. Model

- **Decision**: `openai/whisper-large-v3-turbo` (about 1.6 GB) as the model, because the person's
  meetings include Japanese, where the small models are weak. `transcribe --model` accepts
  `tiny`, `base`, `small` and `large-v3-turbo`, so that Mac check 1 measures them; the app uses one.
- **Fallback**: if turbo cannot meet FR-006 on the person's Mac, `small` (about 1 GB), with the loss
  in Japanese accuracy told to the person; the choice is recorded in the pull request.
- **One model instance** serves both sources; utterances queue for it (R9).
- **Alternatives**: quantised models (candle supports them for tiny and base only in its examples;
  not for turbo); a setting to choose (out of scope).

## R6. Downloading the model

- **Decision**: the app downloads `config.json`, `tokenizer.json` and `model.safetensors` from
  `huggingface.co`, at a pinned revision, into `~/Library/Application Support/talknavi/models/`. It
  shows the total size and asks before starting, resumes a partial file with an HTTP range request,
  and compares each file's SHA-256 with the value in the source before using it (FR-019). A file is
  written under a temporary name and renamed after the check, so a partial model is never loaded.
- **With**: `reqwest` 0.13 (already in the workspace; the `blocking` feature added by this crate)
  and `sha2`.
- **The only network code** in the project is this module (FR-016, FR-017). The hand checklist
  watches the app's connections during a session (SC-006).
- **The pins** (revision and checksums) can only be read from `huggingface.co`, which the container
  cannot reach (R7).
- **Alternatives**: `hf-hub` (more dependencies, no pinned checksum); shipping the model in the
  repository (1.6 GB); a manual download by the person (the spec asks the app to do it).

## R7. `huggingface.co` from the container — needs the maintainer's permission

- **Finding**: the container's firewall refuses `huggingface.co` (tried). Two things need it: reading
  the model pins (R6), and the recognition test's small model (R8).
- **Asked of the maintainer**: add `huggingface.co` and the host its downloads redirect to (seen only
  once the first is allowed) to `.devcontainer/init-firewall.sh`. That change is the maintainer's;
  the agent does not work around the firewall.
- **Until then**: everything else proceeds with a scripted `Recognizer`. If the permission is not
  given, the pins are read by the person on the Mac from one paste-in block in the hand checklist,
  and the recognition test with a real model becomes a hand check; FR-023 is then not met for
  recognition, and the pull request says so.

## R8. Tests without a Mac

- **Unit tests** (`core`): the cutter on generated audio (tone bursts and silence made in the test,
  no files); resampling; the file writer and its format; the line stream with two subscribers.
- **Pipeline test**: generated audio → cutter → a scripted `Recognizer` → stream → file; checks
  labels, order, times and that silence gives no line.
- **Recognition test** (`recognize`): the real `tiny` model on a short public recording, checking
  that the known sentence comes out. The model (about 150 MB) and the recording are Bazel
  `http_file`s pinned by SHA-256, not committed. The recording is `samples/jfk.wav` from the
  whisper.cpp repository (a 1961 speech by a US president, public domain; 352 KB; reachable from the
  container). Depends on R7.
- **Japanese** is checked by hand: no public-domain Japanese recording with a stable address was
  identified, and the person's own voice is not put in a public repository.
- **Window state** (`app`): the view state struct (R2).
- **Not covered**: capture, drawing, the permission prompts, the app bundle: the hand checklist (R12).

## R9. Cutting utterances, and the order of lines

- **Decision**: an energy-based cutter per source, on 16 kHz mono audio: speech starts when the level
  stays above a threshold relative to a running noise floor; an utterance ends after 0.6 s below it;
  an utterance that reaches 25 s is cut at its quietest recent point (FR-007; Whisper's window is
  30 s); utterances shorter than 0.3 s are dropped. Audio that is not inside an utterance is
  discarded at once, and an utterance's audio is dropped after recognition (FR-015).
- **Against invented lines** (FR-008): only utterances reach the model, and a result is dropped when
  the model's own "no speech" probability is high.
- **Order**: the recognition thread takes waiting utterances oldest start first and emits each line
  when done. A line is never held back for another source, so two overlapping utterances can appear
  out of start order by a few seconds; each line shows its start time. The spec's FR-009 was
  reworded to say this.
  - **Why**: holding a short "me" line until a long "other" utterance ends would break FR-006 by up
    to 25 s; inserting lines above already shown ones would make the file not append-only (FR-013).
- **Alternatives**: a neural voice detector (Silero, through ONNX Runtime: see R3 on `ort`); it is
  the first thing to revisit if noise causes false utterances in the hand checks.
- **Resampling**: `rubato` 5 from the device rate to 16 kHz; channels are averaged to mono.

## R10. The transcript file

- **Decision**: `~/Documents/talknavi/talknavi-YYYY-MM-DD-HHMMSS.txt`, UTF-8, a heading line and one
  line per transcript line, appended and flushed as each arrives (contracts/transcript-file.md).
  Created at the first line, so a session with no speech leaves no file. Times are local; the
  offset is read once at start, before any thread exists.
- **Documents needs its own prompt**: macOS asks once for access to the Documents folder. The spec
  gained an assumption for it. An alternative without the prompt is a folder in the home directory.
- **"Reveal"** (FR-014) runs `open -R <file>`.

## R11. Checking macOS code from Linux

- **Finding (tried)**: `cargo check --target aarch64-apple-darwin` passes for the prototype with
  `cpal`, `eframe` and candle's `metal` and `accelerate` features, in 32 s. These crates bind macOS
  through pure Rust, so type-checking needs no Apple SDK; only linking does.
- **Decision**: the agent uses it while writing `capture` and other macOS-only code. It is a
  convenience (constitution I): the reference stays Bazel on a Mac.
- **A macOS job in CI** is proposed so that Bazel is that reference for every push, not only when
  the person builds: `bazel test` and the lint build for `//projects/talknavi/...` on GitHub's
  arm64 macOS runner. It changes `.github/workflows/ci.yml`, which the maintainer pushes; the agent
  supplies the diff. Without it, macOS-only code is compiled only by the person.

## R12. The app bundle, and what only a Mac can show

- **Decision**: a small rule in `projects/talknavi/build/` assembles `talknavi.app` (the binary and
  an `Info.plist` with `NSMicrophoneUsageDescription` and `NSAudioCaptureUsageDescription`) and
  signs it ad hoc with the system's `codesign`. `bazel run //projects/talknavi:run` opens it. The
  targets are marked macOS-only, so `//...` on Linux skips them.
- **Why a bundle**: macOS attributes permissions to the app that is "responsible" for a process. A
  bare binary started from a terminal borrows the terminal's identity, which has no
  audio-capture usage text; a bundle opened with `open` is its own app with its own texts.
- **Exception to the sandbox** (constitution I): `codesign` is a system tool, run in a local action.
  The way out is a hermetic signing tool, when one is needed for distribution.
- **Known limit**: an ad hoc signature changes with every build, so macOS may ask for the
  permissions again after a rebuild. A stable local signing identity is the person's choice later.
- **Alternatives**: `rules_apple` (a large rule set for one plist and one copy); embedding the plist
  in the binary (does not change which app is responsible).
- **Checked on the Mac, in this order** (quickstart):
  1. *Build and speed*: the project builds under Bazel on macOS; `transcribe` on a recording, with
     each model, prints its speed. Decides R3 and R5.
  2. *Capture and permissions*: `probe`, started from the bundle, shows both sources' levels; what
     happens when each permission is refused. **Open**: macOS has no public call that tells whether
     system-audio capture was refused; a refused tap is expected to deliver silence. If so, the app
     cannot tell "refused" from "nothing is playing", and FR-020 for the "other" source is met by
     showing "no sound received from the computer yet" with the way to grant the permission, until
     the first sound arrives. The microphone's state is read through AVFoundation.
  3. *The app*: the spec's acceptance scenarios, from the checklist.

## R13. Repository conventions for a project created here

- `projects/talknavi/ORIGIN` holds `source: created in this repository`; the project has its own
  README and LICENSE (MIT, as the repository's).
- New crates are workspace members and `MODULE.bazel` manifests; versions are written only in the
  root `Cargo.toml`; `tools/repo/repin.sh` refreshes the lockfiles.
- Targets are visible inside `//projects/talknavi` only.
- CI: the cold build grows by about 340 packages. Its time and the cache's size (limit 3 GB,
  specs/009-heptapedal-bazel-build/research.md R8) are measured on the pull request and reported.
