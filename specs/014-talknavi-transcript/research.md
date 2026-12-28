# Research: talknavi — live transcript with "me" and "other"

Tried in two throwaway work trees before this plan was written (agent container, Linux arm64): one
with egui, the recognition and the capture libraries; a second with Tauri, after the person asked
for the window toolkits to be compared and said that Linux and Windows are in view (R2). "Tried"
means built or checked there. Nothing was run on a Mac, and no model was downloaded:
`huggingface.co` is not reachable from the container (R7). What only a Mac can show is listed in R12
and checked first (plan, "Order of work").

## R1. Parts and how they are joined

- **Decision**: seven crates under `projects/talknavi/crates/`.
  - `core`: the types (`Source`, `Speaker`, `TranscriptLine`), the line stream, the cutting of audio
    into utterances, resampling, the transcript file, and the `Recognizer` trait. No audio device, no
    model, no window.
  - `recognize`: one `Recognizer`, the Whisper model (R3), and the model's download (R6).
  - `capture`: the microphone and the computer's audio (R4). Real on macOS; elsewhere it reports
    "not supported on this system".
  - `app`: what the window drives, without a window: the session, the first-use steps, and the
    `transcribe` command (contracts/parts.md). Builds and tests on Linux.
  - `view`: the messages between the app and the window, and the window's state (which lines are
    shown, follow-newest or scrolled back, the status texts). Plain Rust with `serde` only, so it
    compiles natively for tests and for the browser side.
  - `ui`: the window's content, in Leptos, compiled to wasm (R2).
  - `shell`: the Tauri program that opens the window, loads `ui`, and connects it to `app` (R2).
- **The join**: every consumer reads `TranscriptLine`s from the line stream. The window and the file
  writer are two subscribers of equal standing; a later feature (summary, term lookup) is a third
  subscriber and a new view, with no change to capture or recognition (FR-022, SC-008). A test
  attaches a second subscriber and checks that both receive every line.
- **Threads, not async**: capture callbacks push samples into a channel per source; one thread per
  source cuts utterances; one recognition thread takes utterances from both; the stream fans lines
  out. `std::sync::mpsc` is enough; no async runtime is added for this.
- **Alternatives**: one crate with modules (the boundary a later feature must respect would be a
  convention only, and the browser side cannot share a crate with code that needs audio libraries);
  a plugin interface with dynamic loading (nothing needs it yet).

- **As built: the session** (`app::session`, now `app::recorder`, the `Recorder`). One handle shared by the window's commands and a
  thread that looks five times a second at what the pipeline's threads reported (levels, failures,
  the file) and tells the window only when what it shows has changed. The model is loaded once,
  when the app starts, and lent to each session's pipeline. On Stop the devices are released on the
  spot and a thread of its own finishes the pipeline, so the window never waits. The window and the
  file each subscribe to the stream on a thread of their own; a file that cannot be written does not
  hold the window back. The session's times are local: the offset is read once, before any thread
  exists (`time`'s `local-offset`).
- **As built: first use** (`app::first_use`, now `app::model_setup`). Only the model is first use's business: the
  permissions are asked by macOS at the first Start, and the session says what is missing (FR-020).
  The probe is offered only while no session runs, and Start is refused while a probe runs: both
  would hold the same devices.

## R2. The window: Tauri 2 with a Leptos front end

- **Decision**: Tauri 2.13 opens the window, a web view of the operating system (WKWebView on
  macOS). Its content is a Leptos app compiled to wasm, the technique heptapedal's site already
  uses. The window is always on top through the window's `alwaysOnTop` setting.
- **How it was chosen**: the first draft of this plan chose egui, partly because it builds under
  Bazel on Linux as well. The person asked for a comparison, said that Linux and Windows are in
  view, and said that ease under Bazel is not to be a reason. Without that reason:

  | | egui | iced | Tauri | Slint | gpui | AppKit direct |
  |---|---|---|---|---|---|---|
  | macOS, Windows, Linux | yes | yes | yes | yes | yes (Windows recent) | macOS only |
  | written in | Rust | Rust | HTML/CSS with JS or Rust (wasm) | its own language and Rust | Rust | Rust over Objective-C APIs |
  | always on top, transparent, click-through | yes | yes | yes | yes | to check | yes |
  | styled text, Markdown (summaries later) | add-on | add-on | native to the web | add-on | add-on | yes |
  | Japanese input | works, rough | good | best | good | good | best |
  | maturity | pre-1.0, steady | pre-1.0, changing | stable (2.x) | stable (1.x) | pre-1.0, little documentation | — |

  Tauri is ahead where this product is going: text with structure (summaries, explanations with
  links), a styled HUD, text input for search, and three operating systems. Only egui and Tauri were
  tried; the other columns are from documentation and general knowledge.
- **Front end**: Leptos (Rust to wasm), chosen by the person over plain HTML/JS and a JS framework:
  one language, and the repository already builds Leptos for the browser
  (specs/012-heptapedal-site-bazel).
- **Tried**:
  - a minimal Tauri app (a command, an event, an always-on-top window, embedded content)
    type-checks for `aarch64-apple-darwin` from Linux with Cargo (R11);
  - with it in the workspace, `bazel build //...` on Linux still passes, the shell being marked
    macOS-only; `Cargo.lock` goes from 539 to 728 packages for Tauri alone;
  - `tauri::generate_context!` needs an icon file (`icons/icon.png`) even with bundling off.
- **Not tried**: the shell's build under Bazel. It cannot be built in the container at all: on Linux
  Tauri needs WebKitGTK, which neither the container nor CI has, and the container cannot link for
  macOS. Its first real build is on the person's Mac, or in CI's macOS job if that is added (R11).
- **Under Bazel** (design, to be proven on a Mac):
  - `shell` is a `rust_binary` with a `cargo_build_script` (`tauri_build::build()`); the
    configuration, capabilities and icon are declared as data of both;
  - the `custom-protocol` feature is on, so the content is embedded in the binary and no development
    server is involved; the Tauri command-line tool is not used;
  - the content's directory is a build output, not a source directory, so its path is given through
    Tauri's `TAURI_CONFIG` variable (a JSON override of `build.frontendDist`), set on both the build
    script and the compile;
  - a small rule in the project runs the repository's wasm-bindgen command on `ui` and lays out
    `index.html`, the script and the wasm; heptapedal's site rule is not reused, because it is
    private to that project and does more (Tailwind, hashed names).
- **Under Bazel, found while implementing** (tried in the container as far as Linux allows: the
  shell's build script was run there once through a temporary target, and the macOS-only targets
  were analysed with their restriction lifted; compiling and linking the shell is Mac check 1):
  - Tauri's build script looks for Cargo's target directory by walking up from its output directory
    to one called `build`, and fails without. Bazel's output directory is named after the target, so
    the build-script target is called `build/script`.
  - It reads the crate's `Cargo.toml`, whose versions are inherited from the workspace, so the root
    `Cargo.toml` is among its data.
  - It needs the variables of Tauri's own build script (`link_deps` on `tauri`). Tauri 2.11 writes
    the paths of its permission files relative to its output directory, so they survive the sandbox.
  - `TAURI_CONFIG` is set on the compile only: the build script does not use the content.
    rules_rust makes the `$(execpath …)` in it absolute by itself.
  - One path stays absolute and outside the sandbox: Tauri's script API (`bundle.global.js` in the
    downloaded `tauri` crate), read when the program is compiled because `withGlobalTauri` is on.
    Local builds can read it; a remote build could not. The other way, calling Tauri's internal
    object from `ui`, depends on names Tauri does not document.
- **Mac check 1, second run (2026-12-19)**: with the oldest macOS set (R12) the window opens, titled
  and on top, but white. Expected cause: the page's policy had `connect-src ipc: http://ipc.localhost`
  only, and the wasm is loaded with `fetch`, which `connect-src` governs; the start then failed
  without a word. The policy now names `'self'` there too, and `boot.js` writes in the window what
  stopped the start. Not reproducible in the container (no web view): confirmed or not by the next run.
- **Leptos without a server**: `ui` uses `leptos::mount::mount_to_body`. The browser-side crate
  universe gives `leptos` the `hydrate` feature only, for heptapedal. Read in Leptos 0.8.23's
  source: the `csr` feature differs from `hydrate` for this use by one warning printed in debug
  builds. So `ui` uses the universe as it is, with that warning; heptapedal's build is not touched.
  `ui`'s other browser crates (`js-sys`, `serde_json`, `wasm-bindgen-futures`; in the end without
  `web-sys` and `serde-wasm-bindgen`: an event's payload is turned into the shared type through
  JSON) are added to the universe's list, and `//tools/repo:wasm_specs_test` is extended to read `ui`'s manifest.
- **Between the app and the window**: Tauri commands (`start`, `stop`, `reveal`, `agree_download`,
  `probe`) and events (`line`, `state`). Their payloads are the types in `view`. The window holds no
  logic of its own beyond `view`'s state.
- **Linux and Windows later**: the web view is WebView2 on Windows (part of the system) and
  WebKitGTK on Linux (a system package, weaker in speed and transparency). The Linux port's spec
  adds WebKitGTK to the container and CI; until then the shell is built for macOS only.
- **Costs accepted**: a boundary between the app and the window (messages instead of calls); the
  shell and the window's drawing are not built or tested off a Mac in this slice.

## R3. Speech recognition: Whisper through `candle` 0.11

- **Decision**: `candle-core`, `candle-nn`, `candle-transformers` 0.11 (its `whisper` module) and
  `tokenizers` 0.23 (the version `candle-transformers` uses, so the lockfile holds one). On macOS the
  `metal` and `accelerate` features are enabled; elsewhere the CPU. Greedy decoding without
  timestamps, language detected per utterance, adapted from candle's Whisper example (MIT/Apache-2.0;
  credited in the source).
- **Why**: pure Rust, so the same code builds under Bazel on Linux and macOS with no C++ build, and
  the recognition path can be tested in the container and CI (FR-023).
- **Tried**: builds under Bazel on Linux; checks for macOS with `metal` and `accelerate` (R11).
  No existing version changes in `Cargo.lock`.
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
- **Debug speed**: measured in implementation, the recognition test (R8) takes 99 s with candle
  unoptimised and 9 s with the candle crates and `gemm*` annotated `-Copt-level=3`; they are.
- **"No speech", found while implementing**: for two seconds of silence, and of hiss, the `tiny`
  model writes "you", sure of the word, while giving 0.94 and 0.86 as the probability that there is
  no speech (0.07 for real speech). OpenAI's rule drops a text only when that probability is high
  *and* the words are unsure, which lets these through. talknavi drops the text on the probability
  alone (above 0.6). What it may cost: speech over loud music could be dropped; to revisit if the
  hand checks show it.
- **Tokens that are not speech, and the first token** (added after review of #23): the decoder
  never chooses a token that is a symbol, a bracket or a music note, so that music or applause does
  not come out as "♪" or "(applause)". `tiny`, `base` and `small` list these tokens in their
  `config.json`; `large-v3-turbo`, at its pinned revision, lists them only in
  `generation_config.json`, which is not downloaded, so none were suppressed, and its
  `begin_suppress_tokens` names 50256 where end-of-text is 50257 (the first token could end the text
  at once). Decision: find both in the tokenizer, as OpenAI's implementation does
  (`non_speech_tokens`): the same 82 text tokens as tiny's list, and as turbo's
  `generation_config.json` (checked against both files), and a blank and end-of-text for the first
  token. Alternatives: download and pin `generation_config.json` as a fourth file of each model (a
  change of the model's pins and of the files on the person's Mac); keep OpenAI's list as numbers in
  the code (tied to one tokenizer).
- **Repetition loops** (added after review of #23): Whisper can repeat a phrase until its window
  is full, over noise or at the end of speech; decoding is greedy, so nothing stopped it before 224
  tokens, and every line after it waited meanwhile. Decision: a phrase of up to 16 tokens repeated
  three times in a row, spanning 16 tokens or more, ends the text, which keeps the phrase once. A
  phrase said twice, or a short word said three times, is not stopped. Alternatives: OpenAI's
  compression ratio with decoding again at a higher temperature (a compressor to add, and the
  utterance decoded twice); a ratio check that drops the text (loses the words before the loop).
  Not known: how often `large-v3-turbo` loops here; the hand checks would show it.
- **In the container** (CPU, `tiny`, optimised): 2.4 times as fast as the speech on the public
  recording. Each utterance costs about a second whatever its length, because the model always
  works on 30 seconds. If short utterances are too slow on the Mac with the large model, giving the
  model a shorter window is a known lever (whisper.cpp's `audio_ctx`), at some cost in accuracy.

- **Mac check 1, first run (2026-12-19): Metal refused.** On the person's Mac every recognition
  failed: Metal's shader compiler rejected candle's matrix-product kernels (`mlx_gemm.metal`:
  "constructor for 'BlockMMA<…>' must explicitly initialize the member 'Asimd'", "no matching member
  function for call to 'thread_elements'"), and one error text was 1.7 MB long. No speed was
  measured. The recognition test passed there, on the CPU, in 2.8 s (`tiny`). candle sets no shader
  language version, so Metal chooses one from the build; that build targeted the installed SDK's
  version as its oldest macOS (R12), which may be why a newer language was chosen: not known until
  the next run. Done since, whatever the cause: when the model is loaded for the GPU, one small
  matrix product is tried first, and on an error the model runs on the CPU and says so; error texts
  are cut to their first line (`core::brief`). If Metal stays refused with the oldest macOS set,
  the choice is between the CPU with a smaller model and `whisper-rs`, by the speeds of the next run.

- **Mac check 1, second run (2026-12-19): Metal works, and is fast enough.** With the oldest macOS
  set to 14.6 (R12) the kernels compile: the refusal came from building for the SDK's version
  (macOS 27.2.1, SDK 27.3). Apple silicon, optimised build, time to recognise one utterance:

  | model | 1.4–2.9 s of English | 7.2 s of Japanese | 18.9 s of Japanese | whole Japanese recording (30 s) |
  |---|---|---|---|---|
  | `tiny` | 0.1 s | 0.3 s | 0.6 s | 31 times as fast as the speech |
  | `small` | 0.3–0.5 s | 1.2 s | 2.7 s | 6.5 times |
  | `large-v3-turbo` | 1.0–1.1 s | 1.6 s | 2.4 s | 5.5 times |

  **Decision: candle stays, and `large-v3-turbo` stays the default** (R5): well inside "about ten
  seconds of speech in under three". It costs about a second whatever the length; `small` is no
  faster on long utterances. What they heard: `tiny` gets Japanese words wrong ("先週" as "選手");
  `small` and `large-v3-turbo` got every word of both recordings right, and "Ask not" where `tiny`
  heard "As not!". `large-v3-turbo` wrote the 19-second Japanese utterance without punctuation,
  `small` with it. The CPU fallback stays for Macs where Metal refuses.
  The window says so in a note, with the reason (added after review of #23); before, only the
  `transcribe` command did, and in the window lines just came late.
- **Found in the same run: the first words can be lost.** The Japanese recording begins with speech
  at its very first sample, and "おはようございます" is missing with every model: the first line starts at
  1.4 s. The cutter measures the room from the first frames (R9) and took the speech for the room.
  A live source starts before anyone speaks more often than not, but a person talking while pressing
  Start would lose words the same way. Open: to fix in the cutter before Mac check 3.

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

- **As built**:
  - cpal's stream stays on the thread that made it, so each source has a thread that holds it; the
    part that keeps it open across a lost device is plain Rust and tested everywhere, with a
    stand-in for the stream. "Lost" is cpal's `DeviceChanged`, `DeviceNotAvailable` and
    `StreamInvalidated`: the default device is opened again, which also reads its rate and channel
    count anew. A reopening that fails stops the source; `Capture::failure` says why (the contract's
    `open` is unchanged, this is one more method).
  - The microphone's permission is read through `AVAudioApplication.recordPermission`, in AVFAudio
    (`objc2-avf-audio`, already in the lockfile through cpal), not AVFoundation as planned: the same
    answer without a second framework.
  - "Sound received" is any sample above 0.0001 of full scale: a refused permission and a computer
    that plays nothing both deliver exact silence, a microphone in a quiet room does not.
  - Not run: nothing of `macos.rs` runs off a Mac. Mac check 2 is its first run.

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

## R7. `huggingface.co` from the container

- **Finding**: the container's firewall refused `huggingface.co` (tried). Two things need it: reading
  the model pins (R6), and the recognition test's small model (R8).
- **Decision (the maintainer agreed on 2026-12-18)**: `.devcontainer/init-firewall.sh` allows
  `huggingface.co` and the hosts its large files are served from. The agent wrote the change; the
  maintainer reviews it in the pull request and recreates the container, since the firewall is part
  of the image.
- **The file host**: `huggingface.co` redirects a model file to `us.aws.cdn.hf.co` (seen by the
  maintainer on the host, 2026-12-18, for `openai/whisper-tiny`). The agent's first guesses
  (`cas-bridge.xethub.hf.co`, `cdn-lfs.hf.co`) were wrong and are not in the list. The host may
  differ by region or by repository; a refused download names the host to add.
- **A limit**: the firewall allows addresses resolved at start, and these hosts sit behind a content
  network whose addresses change. A download that is refused later is fixed by restarting the
  container (the script's own note). Bazel keeps downloaded files in its repository cache, so the
  model is fetched once.
- **What the allowance adds**: the site also accepts uploads from accounts with a token. The
  container holds no such token.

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
- **The app without a window** (`app`): the session and the first-use steps, with a capture stub and
  the scripted recogniser.
- **Window state** (`view`): tested natively.
- **Not covered**: capture, the shell, `ui`'s drawing, the permission prompts, the app bundle: the
  hand checklist (R12). `ui` is compiled for wasm and linted in CI; it is not run there.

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
- **Resampling**: planned with `rubato` 5; written in `core` instead (a windowed-sinc low-pass
  filter and linear interpolation, about sixty lines). `rubato` 5 works through an adapter
  interface for buffers that needs more code around it than that, for one fixed target rate and
  speech. Tests check length, pitch, level and that what 16 kHz cannot carry is removed.
- **The cutter, found while implementing**:
  - the first 0.2 s only set the noise floor;
  - only quiet frames feed the floor. At first the loud frames that start an utterance raised it,
    and the softer end of a sentence was lost (seen on the public recording: "ask what you" for
    "ask what you can do for your country");
  - a level that has not dipped for 3 s is taken as the room, so a noise that comes to stay (a fan)
    ends the utterance it started instead of holding it open.
  - speech at the very first sample was lost (Mac check 1, R3): the first 0.2 s set the floor and
    were thrown away, and speech in them made the floor so high that the words after were quiet.
    Now those frames are kept as the start of an utterance that begins right after them, and the
    floor they set is capped (`loudest_room`, 0.007 RMS: a room louder than that at the start is
    treated like a noise that came to stay). Speech softer than about 0.02 RMS in the very first
    0.2 s can still be lost.
- **Short utterances are harder**: the public recording's speaker pauses for over 0.6 s between
  phrases, which makes four utterances; `tiny` hears the one-second "Ask not" as "As not!". A larger
  model has more to go on; if the hand checks show the same with it, the pause that ends an
  utterance is the setting to revisit.
- **Times after a gap in the audio** (added after review of #23): a line's time is counted from
  the source's first chunk by its samples, so time without audio (a device opened again, the Mac
  asleep) went uncounted, and later lines were early by it. Each chunk's arrival is now compared
  with the time its samples give; more than a second apart is a gap: speech open before it ends
  there, and the count starts again from the clock. Devices deliver unevenly by tens of
  milliseconds; a second keeps that from being taken for a gap. A clock set forward or back is a
  gap too, which keeps the times right. Alternatives: the device's own timestamps (cpal gives them,
  but they are the device's clock, not the time of day); counting only, as before.
- **A device's clock drifts** (added after the second review of #23): a device's real rate differs
  a little from its nominal one (50 to 100 parts per million), so the count and the clock drift
  apart by a fraction of a second an hour, and after a few hours the drift was taken for a gap and
  split a line in mid-speech. Within a second the count now follows the clock, by at most 0.5 % of
  each chunk's length: far above any drift, and slow enough that one late chunk moves the times by
  less than a millisecond. Alternative: setting the count from the clock whenever nobody speaks
  (simpler, but each chunk's unevenness of tens of milliseconds would go into the times).

## R10. The transcript file

- **Decision**: `~/Documents/talknavi/talknavi-YYYY-MM-DD-HHMMSS.txt`, UTF-8, a heading line and one
  line per transcript line, appended and flushed as each arrives (contracts/transcript-file.md).
  Created at the first line, so a session with no speech leaves no file. Times are local; the
  offset is read once at start, before any thread exists.
- **Documents needs its own prompt**: macOS asks once for access to the Documents folder. The spec
  gained an assumption for it. An alternative without the prompt is a folder in the home directory.
- **"Reveal"** (FR-014) runs `open -R <file>`.
- **When writing fails** (added after review of #23): the file is kept from the moment it is
  created, and its heading waits like a line, so a full disk does not make one file per line. The
  writer remembers where the last whole line ends and cuts the file back there before it writes
  again, so a line cut off by a full disk is not left in it. A write that works clears the
  window's message. At the end of a session the waiting lines get one more try; lines still not in
  the file are counted in the window, with "Try again", until the next Start. Not chosen: asking
  before the next Start (one more prompt for a rare case), or a second file elsewhere (a second
  place to look).

## R11. Checking macOS code without a Mac

- **With Cargo (tried)**: `cargo check --target aarch64-apple-darwin` passes for `cpal` and candle's
  `metal` and `accelerate` features as they are, and for Tauri once a stub stands in for the C
  compiler: one of Tauri's dependencies compiles a small Objective-C file, which Linux's compiler
  cannot, and type-checking does not need its result. A script in the project,
  `build/check-macos.sh`, runs the check with the stub.
- **Decision**: the agent uses it while writing `capture` and `shell`. It is a convenience
  (constitution I): it type-checks, it does not link, and it is not Bazel.
- **With Bazel (tried, not possible)**: building for a macOS platform from Linux with a stub C
  toolchain and only the lint step. It fails: `rules_rust` builds that Objective-C dependency for
  the build machine as well, where the stub does not apply. Not pursued.
- **A macOS job in CI** is therefore the only way for Bazel to build the shell without the person's
  Mac: `bazel test` and the lint build for `//projects/talknavi/...` on GitHub's arm64 macOS runner.
  It changes `.github/workflows/ci.yml`, which the maintainer pushes; the agent supplies the diff.
  **Not added for now** (the maintainer's decision, 2026-12-18); GitHub's standard macOS runners
  are free for public repositories, so it can be added later without cost.
  With Tauri it matters more than before: without it, every Bazel problem in the shell costs the
  person a round trip.

## R12. The app bundle, and what only a Mac can show

- **Decision**: a small rule in `projects/talknavi/build/` assembles `talknavi.app` (the shell's binary and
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
- **Alternatives**: Tauri's own bundler (it is part of its command-line tool, which drives Cargo, not
  Bazel); `rules_apple` (a large rule set for one plist and one copy); embedding the plist in the
  binary (does not change which app is responsible).
- **Oldest macOS in the build, found at Mac check 1**: opening the bundle failed with
  `_LSOpenURLsWithCompletionHandler() failed with error -10825` (the app needs a newer macOS than
  this one), although `Info.plist` says 14.6. Bazel, with `--macos_minimum_os` unset, builds for the
  installed SDK's version, and rules_rust passes that on to rustc; an SDK newer than the Mac's macOS
  then gives a binary the Mac refuses to open as an app (run directly, as the tests and
  `transcribe` are, it starts). `.bazelrc` now sets `--macos_minimum_os=14.6` for macOS builds, for
  the whole repository. Confirmed by the second run: on macOS 27.2.1 with SDK 27.3, the binary's
  minimum is now 14.6 and the app opens.
- **Checked on the Mac, in this order** (quickstart):
  1. *Build and speed*: the project builds under Bazel on macOS, including a shell that shows an
     empty window (proves R2's Bazel design); `transcribe` on a recording, with each model, prints
     its speed. Decides R3 and R5.
  2. *Capture and permissions*: `probe`, started from the bundle, shows both sources' levels; what
     happens when each permission is refused. **Open**: macOS has no public call that tells whether
     system-audio capture was refused; a refused tap is expected to deliver silence. If so, the app
     cannot tell "refused" from "nothing is playing", and FR-020 for the "other" source is met by
     showing "no sound received from the computer yet" with the way to grant the permission, until
     the first sound arrives. The microphone's state is read through AVFoundation.
     **Result (Mac check 2, 2026-12-19, macOS 27.2.1)**: with both allowed, both sources deliver
     (loudest sample 0.21 for the microphone, 0.80 for the computer's audio). With the microphone
     refused, AVFAudio says so: "not permitted". With the computer's audio refused, the source opens
     and stays silent: "no sound received yet", as expected. **Settled**: FR-020 is reworded; the
     app shows that note with the way to grant the permission until the first sound arrives, and
     Start is refused only when no source opens. Also seen, not reproduced on demand: "there is no
     audio device" for a moment when probing several times in a row. Opening again right after a
     device was released, or while macOS is still rearranging devices, can fail; opening is now
     tried up to three times, 0.3 s apart, at the start and after a loss (R4 said once).
  3. *The app*: the spec's acceptance scenarios, from the checklist.

## R13. Repository conventions for a project created here

- `projects/talknavi/ORIGIN` holds `source: created in this repository`; the project has its own
  README and LICENSE (MIT, as the repository's).
- New crates are workspace members and `MODULE.bazel` manifests; versions are written only in the
  root `Cargo.toml`; `tools/repo/repin.sh` refreshes the lockfiles.
- Targets are visible inside `//projects/talknavi` only.
- CI: the cold build grows by several hundred packages (candle, Tauri). Its time and the cache's size (limit 3 GB,
  specs/009-heptapedal-bazel-build/research.md R8) are measured on the pull request and reported.

### Added 2026-12-19: the last round is cut down

- **Decision**: Round 3 is one session of about five minutes with a fixed script (the Mac's `say`
  for `other`, two sentences read aloud for `me`) whose output the agent compares with the script.
  The other acceptance checks that need a person are not run before the merge; they are issue #27,
  each with its reason. Ideas to make checks lighter (files shared from the host, a longer script,
  a run that drives itself) are issue #28.
- **Why**: the maintainer found the full Round 3 (eleven items and a two-hour session) too heavy.
  A check nobody runs proves nothing; a short one that is run does.
- **Cost**: SC-001 to SC-007 are not measured before the merge, and first use in the window, a
  refused permission during a session and quitting during a session are first seen in real use.
- **Result (Round 3, run by the maintainer on 2026-12-19)**: one session, four sentences, four
  lines: both of the Mac's sentences as `other`, both read sentences as `me`, English and Japanese,
  every word right ("三時" written "3時"). The file was written and complete after Stop. What the
  person saw in the window (the delay of each line, the meters, "Saved:") was not reported.

### Added 2026-12-21: names and states, after the first review of #23

- **"Session" means one run** from Start to Stop, as in the spec. What runs the sessions and keeps
  what outlives them (the model, the last file) is the `Recorder`; what the window is shown is the
  `AppView`. What the code called first use is the model's setup (`ModelSetup`, `ModelState`): it
  covers the model only, and runs at every launch. "First use" stays the user story's name.
- **The states travel as enums** (`Phase`, `ModelStatus`, `SourceName`, `SourceStatus`), with the
  same snake-case names as before in the JSON: a misspelt state no longer compiles. Their names are
  also the window's CSS classes.
- **The probe's hold on the devices is the recorder's** to know: the window disables Start while
  it runs, where Start used to do nothing without saying why.
- **Start runs off the main thread**, so the window does not stand still while a missing device is
  tried three times.

### Added 2026-12-25: after the second review of #23

- **Start does not hold the recorder's lock while the devices open.** Opening them can take a
  second (three tries for a missing device), and longer if macOS keeps a device from starting while
  it asks for a permission (not known, R12; issue #27). Meanwhile the window's other commands, on the
  main thread, waited for the lock and the window stood still. The phase is now `Starting` while the
  devices open: Start and the probe are refused and the window says "Starting…". Alternative: make
  every command run off the main thread (smaller, but the buttons would stay enabled meanwhile).
- **The probe's hold is released on every way out of its thread**, a panic included: `begin_probe`
  returns a hold that ends the probe when dropped. Before, a panic in the probe left Start refused
  until the app was restarted.
- **A source's label travels with it** (`SourceView.speaker`), filled from `Speaker` as the lines'
  labels are, and the window's words about a source use it. `view` builds for the browser and does
  not depend on `core`, so it had a copy of the mapping; a later spec giving "other" finer labels
  changes one place now.
- **The cutter's three states** (calibrating, idle, open) are written out on `Cutter`, and its frame
  is handled by one function per state; the behaviour is the same.

### Added 2026-12-28: after the third review of #23

- **A Start that breaks while the devices open goes back to `Idle`**: a hold taken with the phase
  set to `Starting` puts `Idle` back, with "The session did not start: opening the devices failed.",
  if opening a device panics. Before, the phase stayed `Starting` and Start and the probe were
  refused until the app was restarted (the same gap as the probe's, closed on 2026-12-25).
- **The identifier and the version are kept equal by a test** (`//projects/talknavi/build:app_identity_test`):
  `Info.plist`, `tauri.conf.json` and the shell's `Cargo.toml` each write them. macOS ties the
  permissions to the plist's identifier, Tauri its data directories to its own. Alternative:
  generating those keys of `Info.plist` from `tauri.conf.json` in `macos_app` (more build code for
  three values).
- **`wasm_specs_test` also reads `view`'s manifest**, which is built for the browser too but lists
  its dependencies under `[dependencies]`: such manifests follow `--both`.
- **The test recording is pinned to a commit** of whisper.cpp, under its new name `ggml-org`, as the
  model's files are pinned to a revision; its SHA-256 is unchanged.
- `run.sh` says that its exit status is `open`'s, not the app's.

