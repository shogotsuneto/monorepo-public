# Implementation Plan: talknavi — live transcript with "me" and "other"

**Branch**: `feature/014-talknavi-transcript` | **Date**: 2026-12-18 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/014-talknavi-transcript/spec.md`

## Summary

A new project, `projects/talknavi/`: a macOS app that shows what is said in a meeting as labelled
lines, "me" from the microphone and "other" from the computer's audio, and keeps them in a text
file. Four crates: `core` (types, the line stream, cutting audio into utterances, the file),
`recognize` (Whisper through candle, and the model download), `capture` (cpal, macOS only) and `app`
(an egui window, and two commands for checks). Consumers read one stream of transcript lines, so a
later feature is another reader (research R1).

The libraries were tried in a throwaway work tree: they build under Bazel on Linux and type-check
for macOS from Linux (R2–R4, R11). Nothing was run on a Mac. The largest risk is recognition speed
on the person's Mac (R3), so the order of work puts a measurement there first, and the engine sits
behind a trait. Two steps wait for the maintainer: access to `huggingface.co` from the container
(R7) and a macOS job in CI (R11).

## Technical Context

**Language/Version**: Rust 1.96.0, edition 2024; Starlark and bash for the app bundle rule.

**Primary Dependencies** (all new, versions in the root `Cargo.toml`): `eframe` 0.38 (window);
`candle-core`, `candle-nn`, `candle-transformers` 0.11 and `tokenizers` 0.23 (recognition); `cpal`
0.18 (capture, macOS only); `rubato` 5 (resampling); `hound` 3 (WAV files for the commands and
tests). Already present and reused: `reqwest` 0.13, `sha2`, `serde`, `serde_json`, `anyhow`, `time`,
`clap`. `Cargo.lock` goes from 539 to 882 packages.

**Storage**: files on the Mac. Transcripts in `~/Documents/talknavi/`; the model in
`~/Library/Application Support/talknavi/models/`. No audio is stored.

**Testing**: `rust_test` under `bazel test //...` on Linux (unit, pipeline, recognition with the
`tiny` model); a hand checklist on the Mac in three rounds (quickstart).

**Target Platform**: runs on macOS 14.6 or later, Apple silicon. Built on Linux arm64 (container)
and x86-64 (CI) without capture and without the bundle; built whole on macOS arm64.

**Project Type**: desktop app.

**Performance Goals**: a line within 5 s of the pause that ends it (FR-006); Stop to complete file
within 10 s (SC-004); open to running session within 10 s after first use (SC-005).

**Constraints**: no network use except the model download; no audio on disk; one version per crate;
downloads pinned by checksum; the agent cannot run anything on a Mac.

**Scale/Scope**: one user, one window, two sources, sessions of up to two hours; 4 crates.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Check | Result |
|---|---|---|
| I. Bazel | every crate is a Bazel target under `//...`; `cargo check` for macOS is a convenience only (R11). The bundle's signing runs the system `codesign` outside the sandbox, a marked exception (R12). macOS-only code is built by Bazel only on a Mac: by the person, and by CI if the proposed job is added | Pass, with the exception and the gap named |
| II. One version | versions only in the root `Cargo.toml`; `tokenizers` at the version candle uses; no existing version changes (tried) | Pass |
| III. Self-contained projects | code under `projects/talknavi/`, targets visible inside it; the root gains only versions, manifests and one crate annotation | Pass |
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
Cargo.toml                   # new versions; four workspace members
MODULE.bazel                 # four manifests; the gemm-f16 annotation; http_files for the test model and recording
Cargo.lock, cargo-bazel-lock.json, MODULE.bazel.lock (and the wasm pair if repin touches them)
README.md                    # the project in the list of projects
.github/workflows/ci.yml     # macOS job: diff supplied by the agent, pushed by the maintainer (R11)
projects/talknavi/
├── README.md, LICENSE, ORIGIN, BUILD.bazel   # BUILD: the bundle and `run` (macOS only)
├── build/                   # app_bundle.bzl, bundle.sh, Info.plist, BUILD.bazel
├── docs/mac-checklist.md    # the hand checks (FR-024)
└── crates/
    ├── core/                # types, stream, cutter, resample, transcript file, Recognizer trait
    ├── recognize/           # Whisper (candle), model files, download and verification
    ├── capture/             # cpal on macOS; "not supported" elsewhere
    └── app/                 # the window, its view state, `transcribe` and `probe`
```

**Structure Decision**: one project, four crates split along the spec's parts (FR-022), so that the
boundary a later feature must respect is a crate boundary. Build code for the bundle stays in the
project (`build/`), like heptapedal's.

## Order of work

Risk first: what only a Mac can show is reached early, before the window is built.

1. Project skeleton (README, LICENSE, ORIGIN, crates, versions, repin); `core` test first: types,
   stream, cutter, resampling, file writer; the pipeline test with a scripted recognizer.
2. `recognize`: Whisper behind the `Recognizer` trait; the `transcribe` command. With R7's
   permission: model pins, the recognition test.
3. **Mac check 1** (person): the project builds under Bazel on macOS; `transcribe` speed per model.
   Decides the model, or the fallback engine (R3, R5).
4. `capture` and the bundle rule; the `probe` command.
5. **Mac check 2** (person): both sources' levels from the bundled app; behaviour when a permission
   is refused (R12, the open point on FR-020).
6. `app`: view state test first, then the window; first-use flow (download, permissions); failures.
7. **Mac check 3** (person): the acceptance scenarios from the checklist; SC-001 to SC-007.
8. Documents, the README list, CI time and cache size on the pull request.

The macOS CI job can be pushed by the maintainer at any point after step 1.

## Complexity Tracking

| Addition | Why needed | Simpler alternative rejected because |
|---|---|---|
| Four crates for a first slice | the parts must be separable so later features add readers and views (FR-022) | one crate: the boundary would be a convention, and macOS-only and model code would sit beside code that must test on Linux |
| A crate annotation (`gemm-f16`, optimised) | it does not compile unoptimised on arm64 Linux (R3, tried) | none found short of leaving candle |
| `codesign` outside the sandbox | permissions need a signed bundle (R12) | an unsigned bundle may lose its permissions unpredictably; a hermetic signer is not needed until distribution |
| Three hand-check rounds instead of one | speed and capture cannot be known off a Mac, and the window is wasted work if either fails | one round at the end: a wrong engine or capture method is found after everything is built on it |
