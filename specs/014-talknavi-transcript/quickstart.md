# Quickstart: Checking This Change

The checks on a Mac are also written, step by step with what to expect, in
`projects/talknavi/docs/mac-checklist.md` (FR-024). This file says what each round proves.

## In the container or CI

1. `bazel test //...` and `bazel build --config=lint //...` pass.
2. The pipeline without a model:
   `bazel test //projects/talknavi/crates/core/...` — the cutter, the stream with two subscribers,
   the file format ([contracts/transcript-file.md](contracts/transcript-file.md)).
3. Recognition with a real model (after the container is recreated with research R7's change):
   `bazel test //projects/talknavi/crates/recognize/...` — the known sentence comes out of the
   public recording.
4. `bazel run //projects/talknavi/crates/app:transcribe -- FILE.wav` prints lines and the speed
   ([contracts/parts.md](contracts/parts.md)).
5. Each of these fails a test, and passes again when reverted: a line with a line break in its text;
   a second subscriber that misses a line; a model file with one byte changed (checksum); silence
   that produces a line.
6. macOS-only code type-checks: `projects/talknavi/build/check-macos.sh` (a convenience, research
   R11). The front end builds for wasm: `bazel build //projects/talknavi:frontend`.

## On the Mac

Needs macOS 14.6 or later on Apple silicon, the repository checked out on the pull request's branch,
and headphones. Each round is one paste-in block in the checklist.

### Round 1 — build and speed (after the recogniser and an empty shell exist)

`bazel test //projects/talknavi/...` and `bazel run //projects/talknavi:run`: a small always-on-top
window opens and shows one line. Then `transcribe` on a recording of about one minute, once per
model. Report what the window shows and the printed ratios. Expected: the model of research R5
recognises a 10 s utterance in under 3 s. Decides the model, or the fallback engine, and proves the
shell's build (research R2).

### Round 2 — capture and permissions (after capture exists)

`bazel run //projects/talknavi:run`, choose "probe". Expected: two permission prompts; the
microphone's level moves when speaking; the computer's level moves when a video plays. Then refuse
each permission in turn (System Settings) and report what the probe shows. Settles the open point on
FR-020 (research R12).

### Round 3 — the app

The spec's acceptance scenarios, in the checklist's order, including:

- a test call or a played video: lines within 5 s, right labels (SC-001, SC-002); Japanese and English;
- Stop: the file is shown, opens, and matches the window (SC-004);
- first use on a Mac without the model: size shown, download after agreeing, progress, resume after
  quitting half-way (US3);
- network off: a session works (SC-006); with it on, `nettop -p <pid>` shows no connection during a session;
- quit the app during a session: the file holds the lines shown (US2, scenario 3);
- a two-hour session, once (SC-007).
