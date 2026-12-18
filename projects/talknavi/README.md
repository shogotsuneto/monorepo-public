# talknavi

A desktop app that helps during web meetings. This first slice shows what is said as lines of text,
as it is said: `me` for the microphone, `other` for what the computer plays. Speech is recognised on
the machine itself; no audio or text leaves it. Why it is built this way:
[specs/014-talknavi-transcript](../../specs/014-talknavi-transcript/).

Status: in progress. macOS 14.6 or later on Apple silicon; Linux and Windows are in view, not built.

## Layout

```text
crates/core       types, the line stream, cutting audio into utterances, the transcript file
crates/recognize  Whisper (candle), the model and its download
crates/capture    the microphone and the computer's audio (macOS)
crates/app        the session and first use, without a window; the `transcribe` command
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
```

On Linux this builds and tests the logic and compiles the window's content for wasm; the shell and
capture are macOS-only.
