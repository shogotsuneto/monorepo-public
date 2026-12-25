# Implementation Plan: talknavi — live transcript with "me" and "other"

**Branch**: `feature/014-talknavi-transcript` | **Date**: 2026-12-18 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/014-talknavi-transcript/spec.md`

## Summary

A new project, `projects/talknavi/`: a macOS app that shows what is said in a meeting as labelled
lines, "me" from the microphone and "other" from the computer's audio, and keeps them in a text
file. Seven crates: `core` (types, the line stream, cutting audio into utterances, the file),
`recognize` (Whisper through candle, and the model download), `capture` (cpal, macOS only), `app`
(the session and first use, without a window), `view` (messages and window state), `ui` (the
window's content, Leptos compiled to wasm) and `shell` (Tauri). Consumers read one stream of
transcript lines, so a later feature is another reader (research R1).

The window is Tauri with a Leptos front end, chosen with the person after a comparison, with Linux
and Windows in view (R2). The libraries were tried in throwaway work trees: recognition and the
logic build under Bazel on Linux; capture and the Tauri shell type-check for macOS from Linux with
Cargo (R2–R4, R11). Nothing was run on a Mac, and the shell cannot be built in the container at all.
Two risks are therefore checked first on the Mac: recognition speed (R3), with the engine behind a
trait, and the shell's build under Bazel (R2). The maintainer allowed `huggingface.co` from the container (R7) and decided against a macOS job in
CI for now (R11), so the shell is first built by Bazel on their Mac.

## Technical Context

**Language/Version**: Rust 1.96.0, edition 2024, for the host and `wasm32-unknown-unknown`;
Starlark and bash for the bundle and front-end rules; one HTML file and one stylesheet.

**Primary Dependencies** (new, versions in the root `Cargo.toml`): `tauri` 2.13 and `tauri-build`
2.8 (window, macOS only for now); `candle-core`, `candle-nn`, `candle-transformers` 0.11 and
`tokenizers` 0.23 (recognition); `cpal` 0.18 (capture, macOS only); `rubato` 5 (resampling); `hound`
3 (WAV files for the command and tests). Already present and reused: `leptos` 0.8 and
`wasm-bindgen` (the front end, from the browser-side crate universe), the repository's wasm-bindgen
command, `reqwest` 0.13, `sha2`, `serde`, `serde_json`, `anyhow`, `time`, `clap`. `Cargo.lock` grows
by several hundred packages (Tauri alone: 539 to 728).

**Storage**: files on the Mac. Transcripts in `~/Documents/talknavi/`; the model in
`~/Library/Application Support/talknavi/models/`. No audio is stored.

**Testing**: `rust_test` under `bazel test //...` on Linux (unit, pipeline, the app without a
window, window state, recognition with the `tiny` model); `ui` compiled for wasm and linted; a hand
checklist on the Mac in three rounds (quickstart).

**Target Platform**: runs on macOS 14.6 or later, Apple silicon. Built on Linux arm64 (container)
and x86-64 (CI) without capture, the shell and the bundle; built whole on macOS arm64. Linux and
Windows are in view for later specs and shaped the choice of window toolkit (R2); nothing is built
for them now.

**Project Type**: desktop app.

**Performance Goals**: a line within 5 s of the pause that ends it (FR-006); Stop to complete file
within 10 s (SC-004); open to running session within 10 s after first use (SC-005).

**Constraints**: no network use except the model download; no audio on disk; one version per crate;
downloads pinned by checksum; the agent cannot run anything on a Mac.

**Scale/Scope**: one user, one window, two sources, sessions of up to two hours; 7 crates.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Check | Result |
|---|---|---|
| I. Bazel | every crate is a Bazel target under `//...`; the Tauri command-line tool is not used; `cargo check` for macOS is a convenience only (R11). The bundle's signing runs the system `codesign` outside the sandbox, a marked exception (R12). `capture` and `shell` are built by Bazel only on a Mac: by the person, and by CI if the proposed job is added | Pass, with the exception and the gap named |
| II. One version | versions only in the root `Cargo.toml`; `tokenizers` at the version candle uses; `ui` takes `leptos` from the existing browser-side universe; no existing version changes (tried) | Pass |
| III. Self-contained projects | code under `projects/talknavi/`, targets visible inside it; the root gains versions, manifests, one crate annotation and browser-side crate names; heptapedal's site rule is not shared | Pass |
| IV. Publishable by design | no secret; model and test files downloaded by pinned checksum, not committed; test audio is generated or public domain; transcripts never enter the repository | Pass |
| V. Generated code / lockfiles | all lockfiles committed; the bundle is a build output | Pass |
| VI. Test first | each part's test is written and seen failing before the part; what cannot be tested off a Mac is in the hand checklist, written before that code | Pass |

After the design: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/014-talknavi-transcript/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── parts.md             # the line stream, the Recognizer trait, the commands
│   └── transcript-file.md   # the file's format and location
└── tasks.md
```

### Source Code (repository root)

```text
Cargo.toml                   # new versions; seven workspace members
MODULE.bazel                 # manifests; the gemm-f16 annotation; browser-side crate names for ui;
                             # http_files for the test model and recording
Cargo.lock, cargo-bazel-lock.json, Cargo.wasm.lock, cargo-bazel-lock-wasm.json, MODULE.bazel.lock
README.md                    # the project in the list of projects
tools/repo/                  # wasm_specs_test also reads ui's manifest (R2)
.devcontainer/init-firewall.sh   # huggingface.co and its file hosts (R7)
projects/talknavi/
├── README.md, LICENSE, ORIGIN, BUILD.bazel   # BUILD: the front end, the bundle and `run` (macOS only)
├── build/                   # frontend.bzl, make_frontend.sh, app_bundle.bzl, bundle.sh, Info.plist,
│                            # check-macos.sh (R11), BUILD.bazel
├── docs/mac-checklist.md    # the hand checks (FR-024)
└── crates/
    ├── core/                # types, stream, cutter, resample, transcript file, Recognizer trait
    ├── recognize/           # Whisper (candle), model files, download and verification
    ├── capture/             # cpal on macOS; "not supported" elsewhere
    ├── app/                 # session, first use, `transcribe`; no window
    ├── view/                # messages to and from the window; the window's state
    ├── ui/                  # Leptos front end (wasm), index.html, style.css
    └── shell/               # Tauri: tauri.conf.json, capabilities/, icons/, commands, events, `probe`
```

**Structure Decision**: one project, crates split along the spec's parts (FR-022) and along what can
be built where: `core`, `recognize`, `app` and `view` build and test on Linux; `ui` builds for wasm;
`capture` and `shell` are the macOS-only edge, kept as thin as possible. Build code stays in the
project (`build/`), like heptapedal's.

## Order of work

Risk first: what only a Mac can show is reached early, before the window is built.

1. Project skeleton (README, LICENSE, ORIGIN, crates, versions, repin); `core` test first: types,
   stream, cutter, resampling, file writer; the pipeline test with a scripted recognizer.
2. `recognize`: Whisper behind the `Recognizer` trait; the `transcribe` command. With R7's
   allowance in place: model pins, the recognition test.
3. A shell that opens an always-on-top window showing one line sent from Rust, with the front-end
   rule and the bundle rule: the smallest thing that proves R2's Bazel design.
4. **Mac check 1** (person): the project builds under Bazel on
   macOS and the window opens; `transcribe` speed per model. Decides the model, or the fallback
   engine (R3, R5), and confirms or corrects R2.
5. `capture`; the `probe` command in the shell.
6. **Mac check 2** (person): both sources' levels from the bundled app; behaviour when a permission
   is refused (R12, the open point on FR-020).
7. `app`: session and first use, test first; `view`: window state, test first; then `ui` and the
   shell's commands and events.
8. **Mac check 3** (person): the acceptance scenarios from the checklist; SC-001 to SC-007.
9. Documents, the README list, CI time and cache size on the pull request.

A macOS CI job is not added for now (the maintainer's decision, 2026-12-18); R11 keeps the case for it.

## Complexity Tracking

| Addition | Why needed | Simpler alternative rejected because |
|---|---|---|
| Seven crates for a first slice | the parts must be separable (FR-022), and three kinds of code cannot share a crate: code that tests on Linux, code for the browser side, and macOS-only code | fewer crates: the window's state could not be tested natively, or the logic could not be built in the container |
| A web view and a wasm front end for a list and a button | the product's direction: structured text, a styled HUD, text input, three operating systems (R2) | egui: one process and builds everywhere, but weaker exactly there; the person chose with the comparison in hand |
| The shell is not built in the container or on Linux CI | Tauri on Linux needs WebKitGTK; the container cannot link for macOS (R2, R11) | adding WebKitGTK now: belongs to the Linux port's spec; until then the shell is kept thin and everything behind it is tested on Linux |
| A front-end rule of the project's own | wasm-bindgen output laid out for Tauri | heptapedal's site rule: private to that project, and it also runs Tailwind and hashes names |
| A crate annotation (`gemm-f16`, optimised) | it does not compile unoptimised on arm64 Linux (R3, tried) | none found short of leaving candle |
| `codesign` outside the sandbox | permissions need a signed bundle (R12) | an unsigned bundle may lose its permissions unpredictably; a hermetic signer is not needed until distribution |
| Three hand-check rounds instead of one | speed, the shell's build and capture cannot be known off a Mac, and the window is wasted work if one fails | one round at the end: a wrong engine or capture method is found after everything is built on it |
