# Data Model: talknavi — live transcript with "me" and "other"

Types live in `projects/talknavi/crates/core` unless noted; `Session` is in `app`. Nothing here is stored except the
transcript file and the model files.

## Source

Where audio comes from. `Microphone` or `ComputerAudio`. Fixed at two in this slice.

## Speaker

The label on a line. `Me` or `Other`. Derived from the source: `Microphone → Me`,
`ComputerAudio → Other`. A separate type from `Source` because later specs add finer labels for the
other side without adding sources.

## SourceState

What the window shows per source (FR-002, FR-020, FR-021).

| State | Meaning |
|---|---|
| `Off` | no session |
| `Capturing` | audio is arriving |
| `Waiting` | opened, but no sound received yet (the computer's audio before anything plays, or a refused permission: research R12) |
| `NotPermitted` | the permission is known to be refused (microphone) |
| `Failed(reason)` | the device was lost or could not be opened |

## Utterance (in memory only)

A stretch of speech from one source, cut by the cutter (research R9).

| Field | Type | Rule |
|---|---|---|
| `source` | Source | |
| `started` | time | when the speech began |
| `samples` | 16 kHz mono `f32` | 0.3 s to 25 s; dropped after recognition (FR-015) |

## TranscriptLine

The unit every consumer reads (FR-005).

| Field | Type | Rule |
|---|---|---|
| `started` | local date and time | the utterance's start |
| `speaker` | Speaker | from the utterance's source |
| `text` | string | not empty; trimmed; one line (line breaks become spaces) |
| `sequence` | integer | counts from 1 within a session, in the order lines are completed (FR-009) |

## Session

One run from Start to Stop.

| Field | Type | Rule |
|---|---|---|
| `started`, `ended` | local date and time | `ended` is set when the last line after Stop has been written |
| `sources` | SourceState per Source | at least one not `NotPermitted`/`Failed`, or the session does not start (FR-020) |
| `file` | path, optional | set when the first line is written (research R10) |

States: `Idle → Running → Finishing → Idle`. `Finishing` is between Stop and the last line: capture
has ended, waiting utterances are still recognised (US2, scenario 1). Start is refused in `Finishing`.

## Line stream

The join between the parts (FR-022). The recognition side publishes `TranscriptLine`s; any number of
subscribers each receive every line, in `sequence` order, from the moment they subscribe. Subscribers
in this slice: the window and the transcript file. See [contracts/parts.md](contracts/parts.md).

## Model (in `recognize`)

| Field | Rule |
|---|---|
| `name` | one of `tiny`, `base`, `small`, `large-v3-turbo`; the app uses the one research R5 names |
| `files` | for each of `config.json`, `tokenizer.json`, `model.safetensors`: address at a pinned revision, size, SHA-256 |
| state on disk | `Missing`, `Partial(bytes)`, `Ready` (all files present under their final names, checksums verified at download) |

## LineView and SessionView (in `view`)

What the window is told ([contracts/parts.md](contracts/parts.md)). `LineView` is a
`TranscriptLine` with its time already written as text. `SessionView` carries the session's state,
each `SourceState`, the first-use step, download progress, the file's location and at most one
failure message. The window's own state is which lines it holds, and `following`: true while the
newest line is kept visible, false once the person scrolls back, true again on "jump to newest"
(FR-011).

## Transcript file

One per session with at least one line. Format and location: [contracts/transcript-file.md](contracts/transcript-file.md).
