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

### Round 3 — one short session

Cut down on 2026-12-19 at the maintainer's request: the full list was too heavy for a person. One
session with fixed sentences, two spoken by the Mac (`other`) and two read by the person (`me`),
then Stop; the block prints the transcript file. It proves that the app as a whole produces
labelled lines and a file (US1, US2 scenario 1).

Not run before the merge, listed with reasons in issue #27: first use in the window (US3), a
refused permission during a session, quitting during a session, unplugging, no network (SC-006),
the window's following, the times of SC-004 and SC-005, a real ten-minute call (SC-001 to SC-003),
and two hours (SC-007).
