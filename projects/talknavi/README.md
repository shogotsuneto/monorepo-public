# talknavi

A desktop app that helps during web meetings. This first slice shows what is said as lines of text,
as it is said: `me` for the microphone, `other` for what the computer plays. Speech is recognised on
the machine itself; no audio or text leaves it. Why it is built this way:
[specs/014-talknavi-transcript](../../specs/014-talknavi-transcript/).

Status: in progress. macOS 14.6 or later on Apple silicon; Linux and Windows are in view, not built.

## Using it

Open the app before a meeting and press **Start**. A small window stays above the others; each time
somebody pauses, what was said appears as a line within a few seconds. **Stop** ends the session;
the lines still being recognised are added, and the window shows where the transcript was saved.

- **Wear headphones.** Without them the microphone also hears the other side, and their words
  appear twice, once as `me`.
- **The first time**, the app asks before downloading its speech model (`large-v3-turbo`, 1.6 GB,
  from huggingface.co, once), and macOS asks twice at the first Start: for the microphone, and for
  the computer's audio. With one of them refused the other side is still transcribed, and the
  window says what is missing. macOS does not tell an app that the computer's audio was refused:
  the window then says that no sound has been received from the computer yet, and where to allow it.
- **`other` is everything the computer plays**, not only the meeting: a video or a notification
  sound that holds speech becomes a line too.
- **Nothing leaves the Mac.** After the model's download the app makes no network connection; it
  needs no account and no key. The audio is not stored; only the text is.

Where files go:

| What | Where |
|---|---|
| Transcripts | `~/Documents/talknavi/talknavi-YYYY-MM-DD-HHMMSS.txt`, one per session with at least one line ([format](../../specs/014-talknavi-transcript/contracts/transcript-file.md)) |
| The model | `~/Library/Application Support/talknavi/models/` (delete the folder to get the space back) |

Known limits: the app is built on the Mac that runs it and signed without an identity, so macOS may
ask for the permissions again after a rebuild. Speech softer than the room in the first fifth of a
second of a session can be lost. Recognition is Whisper's: names and rare terms can come out wrong.

## Layout

```text
crates/core       types, the line stream, cutting audio into utterances, the transcript file
crates/recognize  Whisper (candle), the model and its download
crates/capture    the microphone and the computer's audio (macOS)
crates/app        the recorder and its sessions, the model's setup, without a window; `transcribe`
crates/view       the messages between the app and the window; the window's state
crates/ui         the window's content (Leptos, compiled to wasm)
crates/shell      the Tauri program that opens the window (macOS)
build/            the rules that lay out the window's content and assemble the app
docs/             the checks done by hand on a Mac
```

Every consumer reads transcript lines from one stream (`core`): the window and the file are two
readers, and a later feature is another.

## Build and test

```sh
bazel test //projects/talknavi/...            # everything that runs on this machine
bazel build --config=lint //projects/talknavi/...
projects/talknavi/build/check-macos.sh        # on Linux: type-checks the macOS-only code with Cargo
```

On Linux this builds and tests the logic and compiles the window's content for wasm; the shell, the
app bundle and capture are macOS-only and are skipped. The recognition test downloads the smallest
model and a short public recording (about 150 MB, pinned by checksum in the root `MODULE.bazel`).

## Run

```sh
bazel run -c opt //projects/talknavi:run                                    # macOS: builds talknavi.app and opens it
bazel run -c opt //projects/talknavi:run -- probe                           # the same, starting the probe
bazel run -c opt //projects/talknavi/crates/app:transcribe -- [--model NAME] [--cpu] FILE.wav
```

The probe (in the window under "Check the sound", while no session runs) opens the microphone and the computer's audio for ten
seconds and shows each one's level and state. It recognises nothing and writes nothing.

`transcribe` recognises a WAV file as the app would and prints each utterance with the time
recognising it took, then the speed. Models: `tiny`, `base`, `small`, `large-v3-turbo` (the default,
and the app's). A missing model is downloaded from huggingface.co after asking, into
`~/Library/Application Support/talknavi/models/` (on Linux `~/.local/share/talknavi/models/`), and
checked against the checksum in `crates/recognize/src/model.rs`. Exit codes: 0 done; 1 the file
cannot be read or is not WAV; 2 the model is missing and the download was declined or failed; 64 a
wrong command line.

What only a Mac can show is checked by hand: [docs/mac-checklist.md](docs/mac-checklist.md).

## Notes for whoever changes the build

- `crates/shell`'s build-script target is named `build/script` because Tauri's build script looks
  for a directory called `build` above its output directory.
- The window's content is a build output (`:frontend`); the shell learns its place through the
  `TAURI_CONFIG` variable, not from `tauri.conf.json`.
- `talknavi.app` is signed ad hoc with the system's `codesign`, outside Bazel's sandbox. The
  signature changes with every build, so macOS may ask for permissions again after a rebuild.
- The candle and gemm crates are always compiled optimised (root `MODULE.bazel`).
