---

description: "Tasks for talknavi's first slice: live transcript with me and other"
---

# Tasks: talknavi — live transcript with "me" and "other"

**Input**: Design documents from `specs/014-talknavi-transcript/`

**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md) (R1 to R13),
[data-model.md](data-model.md), [contracts/parts.md](contracts/parts.md),
[contracts/transcript-file.md](contracts/transcript-file.md), [quickstart.md](quickstart.md)

**Tests**: each part's test is written first and seen failing (constitution VI). What cannot be
tested off a Mac is checked by hand from `projects/talknavi/docs/mac-checklist.md`, whose section is
written before the code it checks.

**Who**: the agent in the container, except tasks marked `[maintainer]`, which the person does on
their Mac or on the host.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: the user story in spec.md the task serves

## Phase 1: Setup

- [ ] T001 Run `/speckit-analyze` on `specs/014-talknavi-transcript/`, fix its findings, push, and
  open the draft pull request
- [ ] T002 [maintainer] Approve `spec.md` and `plan.md` in the pull request, and answer: may
  `huggingface.co` be added to `.devcontainer/init-firewall.sh` (research R7); will a macOS job be
  added to `.github/workflows/ci.yml` (research R11). Nothing below starts before the approval
- [ ] T003 Create `projects/talknavi/` with `README.md`, `LICENSE` (MIT), `ORIGIN`
  (`source: created in this repository`) and the four crates' `Cargo.toml`, `BUILD.bazel` and empty
  `src/lib.rs` or `src/main.rs` under `projects/talknavi/crates/{core,recognize,capture,app}/`
  (research R1, R13; FR-025); targets visible to `//projects/talknavi:__subpackages__`
- [ ] T004 Add the new versions and the four members to the root `Cargo.toml`, the four manifests
  and the `gemm-f16` annotation to `MODULE.bazel` (research R3), run `tools/repo/repin.sh`, and
  commit every lockfile; `bazel test //...` and the lint build pass on the empty crates
- [ ] T005 [P] Add `projects/talknavi/` to the project list in the root `README.md`

## Phase 2: Foundational (blocks every user story)

**Purpose**: the parts every story reads from, and the two facts only a Mac can give (plan, "Order
of work").

### Core types and the line stream

- [ ] T006 [P] Test first, in `projects/talknavi/crates/core/src/line.rs`: `Source` maps to
  `Speaker`; `TranscriptLine.text` is rejected when empty and has line breaks turned into spaces;
  `TranscriptLine.sequence` counts from 1 (data-model.md: `Speaker`, `TranscriptLine.text`,
  `TranscriptLine.sequence`). Then implement `Source`, `Speaker`, `SourceState`, `TranscriptLine`
- [ ] T007 [P] Test first, in `projects/talknavi/crates/core/src/stream.rs`: two subscribers each
  receive every line in order; a dropped or slow subscriber does not block `publish` (contracts/parts.md,
  FR-022, SC-008). Then implement `LineStream`
- [ ] T008 [P] Test first, in `projects/talknavi/crates/core/src/resample.rs`: a 48 kHz stereo tone
  becomes 16 kHz mono of the same length in time and the same pitch. Then implement with `rubato`
  (research R9)
- [ ] T009 Test first, in `projects/talknavi/crates/core/src/cutter.rs`, on audio generated in the
  test: silence gives no utterance; a burst gives one with the right start; 0.6 s of silence ends
  it; a 40 s burst is cut into parts of at most 25 s; a 0.2 s click is dropped (data-model.md:
  `Utterance.samples`, `Utterance.started`; FR-007, FR-008). Then implement the cutter (research R9)
- [ ] T010 Define the `Recognizer` trait and a scripted implementation for tests in
  `projects/talknavi/crates/core/src/recognizer.rs` (contracts/parts.md)
- [ ] T011 Test first, in `projects/talknavi/crates/core/src/pipeline.rs`: generated audio for two
  sources, through cutters and the scripted recogniser, gives lines with the right speaker, start
  time and `sequence` in completion order (data-model.md: `TranscriptLine.speaker`,
  `TranscriptLine.started`, `TranscriptLine.sequence`); waiting utterances are taken oldest start first; a `None`
  result gives no line; utterance audio is dropped after recognition (FR-005, FR-009, FR-015). Then
  implement the pipeline: a thread per source, one recognition thread, publishing to `LineStream`

### Recognition, and Mac check 1

- [ ] T012 Implement Whisper behind `Recognizer` in `projects/talknavi/crates/recognize/src/whisper.rs`
  with candle (`metal` and `accelerate` on macOS), greedy decoding, language detection and the
  "no speech" threshold, crediting candle's example (research R3, R9); mel filters computed in
  `projects/talknavi/crates/recognize/src/mel.rs`, with a test of their shape and sum
- [ ] T013 Test first, in `projects/talknavi/crates/recognize/src/model.rs`: a file with a wrong
  checksum is refused and not left under its final name; a partial file is resumed; `Model` state is
  `Missing`, `Partial` or `Ready` (data-model.md: `Model.files`, `Model` state on disk; FR-019),
  against a local test server or a file-backed fetcher. Then implement the download (research R6)
- [ ] T014 After T002's answer on `huggingface.co`: write the pins (revision, size, SHA-256) for
  `tiny`, `base`, `small` and `large-v3-turbo` into `projects/talknavi/crates/recognize/src/model.rs`
  (data-model.md: `Model.name`, `Model.files`). Without the permission, add the paste-in block that
  prints them to `projects/talknavi/docs/mac-checklist.md` and take them from the maintainer's reply
- [ ] T015 After T014, with the permission: add `http_file`s for the `tiny` model and
  `samples/jfk.wav` to `MODULE.bazel`, and the recognition test in
  `projects/talknavi/crates/recognize/tests/jfk.rs` (the known sentence comes out; research R8; FR-023);
  add `-Copt-level=3` annotations for the candle crates if the test is too slow (research R3)
- [ ] T016 Implement `transcribe [--model NAME] FILE.wav` in `projects/talknavi/crates/app/src/main.rs`
  and `projects/talknavi/crates/app/src/transcribe.rs`, with its exit codes and the printed speed
  (contracts/parts.md); a test runs it with the scripted recogniser on a generated WAV file
- [ ] T017 Write "Round 1" of `projects/talknavi/docs/mac-checklist.md`: one paste-in block, what to
  expect, what to report (quickstart; FR-024, FR-006)
- [ ] T018 [maintainer] Mac check 1: run Round 1 and report the build result and the speed per model
- [ ] T019 Record T018's result in the pull request and decide the model, or the fallback engine
  (research R3, R5); a change from the plan goes under "Changed from the plan"

### Capture, the bundle, and Mac check 2

- [ ] T020 Implement `open(source, sink)` in `projects/talknavi/crates/capture/src/lib.rs` and
  `projects/talknavi/crates/capture/src/macos.rs` with `cpal`: the default input for the microphone,
  the default output as loopback for the computer's audio, reopening once when the device is lost;
  `CaptureError::Unsupported` off macOS, with a test of that (research R4, contracts/parts.md; FR-003).
  Checked with `cargo check --target aarch64-apple-darwin` (research R11)
- [ ] T021 [P] Write the bundle rule and `run` target in `projects/talknavi/build/app_bundle.bzl`,
  `projects/talknavi/build/bundle.sh`, `projects/talknavi/build/Info.plist`,
  `projects/talknavi/build/BUILD.bazel` and `projects/talknavi/BUILD.bazel`, macOS only, signing
  with `codesign` in a local action (research R12)
- [ ] T022 Implement `probe` in `projects/talknavi/crates/app/src/probe.rs`: both sources for 10 s,
  each one's level and `SourceState`, including the microphone's permission through AVFoundation
  (contracts/parts.md, data-model.md: `SourceState`)
- [ ] T023 Write "Round 2" of `projects/talknavi/docs/mac-checklist.md`, including refusing each
  permission in turn
- [ ] T024 [maintainer] Mac check 2: run Round 2 and report the levels and what a refused permission shows
- [ ] T025 Record T024's result; settle how a refused system-audio permission is detected and shown,
  and update `spec.md` FR-020 if the finding of research R12 holds
- [ ] T026 [maintainer] If agreed in T002: push the macOS job to `.github/workflows/ci.yml` from the
  diff the agent supplies in the pull request (research R11)

**Checkpoint**: lines come out of audio on Linux in tests; on the Mac the engine is fast enough and
both sources deliver sound.

## Phase 3: User Story 1 — See what is being said, as it is said (P1) 🎯 MVP

**Goal**: Start, and labelled lines appear in an always-on-top window within 5 s of each pause.

**Independent Test**: on the Mac, start a session while a video plays and speak; both sides' words
appear with the right label.

- [ ] T027 [US1] Test first, in `projects/talknavi/crates/app/src/session.rs`: `Idle → Running →
  Finishing → Idle`; Start is refused in `Finishing` and when no source can be captured; no capture
  exists outside `Running` (data-model.md: `Session` states, `Session.sources`; FR-001, FR-004,
  FR-020). Then implement the session, wiring `capture`, the pipeline and the recogniser; the model
  is loaded when the app starts, not at Start, so that a session begins at once (SC-005)
- [ ] T028 [US1] Test first, in `projects/talknavi/crates/app/src/view.rs`: lines are added in
  order; the view follows the newest line unless scrolled back, and "jump to newest" restores it;
  the status text for each `SourceState` (FR-002, FR-011, FR-021). Then implement the view state
- [ ] T029 [US1] Implement the window in `projects/talknavi/crates/app/src/window.rs`: always on
  top, movable and resizable, the Start/Stop control, the per-source status, the line list, failures
  shown in plain words (FR-010, FR-021, research R2); only the visible rows are drawn, so a
  two-hour list stays responsive (SC-007)
- [ ] T030 [US1] Handle a device change and a source failing during a session: `SourceState::Failed`
  shown, the other source continues; after the Mac sleeps the session continues or is shown as
  stopped, with the file intact (spec edge cases, FR-021), with a test in
  `projects/talknavi/crates/app/src/session.rs` using a capture stub

**Checkpoint**: the MVP runs on the Mac with a model already downloaded.

## Phase 4: User Story 2 — Keep the transcript after the meeting (P2)

**Goal**: Stop leaves a text file with every line.

**Independent Test**: run a short session, press Stop, open the file shown and compare it with the window.

- [ ] T031 [P] [US2] Test first, in `projects/talknavi/crates/core/src/transcript_file.rs`: the name
  from the start time, `-2` when taken; the heading and line format; each line flushed; no file
  without a line; lines missed while writing failed are written first on recovery
  (contracts/transcript-file.md; data-model.md: `Session.file`; FR-012, FR-013). Then implement the
  writer as a `LineStream` subscriber
- [ ] T032 [US2] In `projects/talknavi/crates/app/src/session.rs`: on Stop, end capture, recognise
  waiting utterances, then mark the file complete and set `Session.ended` (data-model.md:
  `Session.ended`); test that lines produced after Stop reach the file (US2 scenario 1)
- [ ] T033 [US2] In `projects/talknavi/crates/app/src/window.rs`: after Stop show the file's
  location and a "Reveal" action (`open -R`), and show a write failure at once (FR-014, FR-021)

## Phase 5: User Story 3 — First use without surprises (P3)

**Goal**: the model download and the permissions are explained, asked once, and failures are visible.

**Independent Test**: on a Mac without the model, start the app, follow it to a working session;
restart and nothing is asked.

- [ ] T034 [US3] Test first, in `projects/talknavi/crates/app/src/first_use.rs`: the steps shown for
  each combination of `Model` state and `SourceState`; the download starts only after agreeing; Start
  is available at once when everything is ready (US3 scenarios 1, 2, 5). Then implement the state
- [ ] T035 [US3] In `projects/talknavi/crates/app/src/window.rs`: the first-use view — what is
  downloaded, from where, its size, progress, resume; which permission is missing and how to grant
  it, with the result of T025 for the computer's audio (FR-019, FR-020)
- [ ] T036 [US3] Test in `projects/talknavi/crates/recognize/src/model.rs` that with the model
  `Ready` no network call is made, and confirm by reading that `reqwest` is used only in that module
  and that nothing reads a key or an account (FR-016, FR-017, FR-018)

## Phase 6: Polish and the final check

- [ ] T037 [P] Write `projects/talknavi/README.md`: what it does, macOS 14.6, headphones, how to
  build and run, where files go, the known limits (re-asked permissions after a rebuild, echo
  without headphones, "other" is everything the computer plays)
- [ ] T038 Write "Round 3" of `projects/talknavi/docs/mac-checklist.md`: every acceptance scenario
  that needs a Mac, FR-006, and SC-001 to SC-007 (quickstart; FR-024)
- [ ] T039 Run quickstart "In the container or CI", including step 5's deliberate breaks; report CI
  time and cache size on the pull request (research R13)
- [ ] T040 [maintainer] Mac check 3: run Round 3 and report
- [ ] T041 Fix what T040 finds; confirm `tasks.md` matches what was implemented; update the pull
  request's description, with decisions and "Changed from the plan"; mark it ready for review

## Dependencies & Execution Order

- Phase 1 → Phase 2 → Phases 3 to 5 → Phase 6. T002 gates everything after it.
- In Phase 2: T006–T008 in parallel; T009, T010 → T011; T012, T013 → T014 → T015; T016 needs T011
  and T012; T018 needs T016 and T017; T020–T022 → T024.
- T014 and T015 wait for the `huggingface.co` answer; everything else in Phase 2 proceeds without it
  using the scripted recogniser.
- US1 needs Phase 2. US2's T031 needs only T007 and can be done early; T032 and T033 need US1. US3
  needs US1 and T013.
- The maintainer's four tasks (T018, T024, T026, T040) are the only waits on a person after T002.

### Parallel opportunities

- T006, T007, T008; T021 beside T020; T031 beside Phase 3; T037 beside T038.

## Implementation Strategy

Risk first, then MVP: Phase 2 ends with the two Mac checks that decide the engine and the capture
method. US1 alone is then a usable transcript window; US2 adds the file; US3 makes first use clear.
If Mac check 1 fails for every model, work stops at T019 for a decision on the engine before any
window code is written.

## Notes

- Commit after each task or small group; run `bazel test //...` and the lint build before each push.
- A task marked `[maintainer]` is one paste-in block from the checklist and a short reply.
