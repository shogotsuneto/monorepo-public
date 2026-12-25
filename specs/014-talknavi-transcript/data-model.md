# Data Model: talknavi — live transcript with "me" and "other"

Types live in `projects/talknavi/crates/core` unless noted; `Recorder` and `Session` are in `app`. Nothing here is stored except the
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

A session is always running or finishing: `Running` until Stop, then `Finishing` until the last
line: capture has ended, waiting utterances are still recognised (US2, scenario 1).

## Recorder (in `app`)

Lives as long as the app. Runs sessions, one at a time, and keeps what outlives them: the model, the
model's state, and the last session's file and any lines not in it.

Phases: `Idle → Starting → Running → Finishing → Idle` (`Idle`: no session; `Starting`: the
devices are being opened, without the recorder's lock, so the window's other commands answer
meanwhile; back to `Idle` when none opens). Start is refused unless `Idle`,
while the probe holds the devices, and until the model is `Ready`. Lines a session could not write
by its end are kept until the next Start, with "Try again" offered (review of #23).

## The model's setup (in `app`)

Where the model stands, from launch to `Ready`: `NeedsModel` (asked before any download, FR-019),
`Downloading`, `DownloadFailed` (agreeing again continues), `Loading` (every launch), `LoadFailed`,
`Ready` (with the reason when it runs without the GPU). "First use" is the user story; this runs on
every launch.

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

## LineView and AppView (in `view`)

What the window is told ([contracts/parts.md](contracts/parts.md)). `LineView` is a
`TranscriptLine` with its time already written as text. `AppView` carries the recorder's phase,
each source's state and the label of its lines (as the app gives it, so the window has no copy of
`Speaker`), the model's state and download progress, whether the probe runs, the file's
location, at most one failure of the session, and the file's failure with the number of lines not in
it. The states travel as snake-case names of enums that both sides share. The window's own state is which lines it holds, and `following`: true while the
newest line is kept visible, false once the person scrolls back, true again on "jump to newest"
(FR-011).

## Transcript file

One per session with at least one line. Format and location: [contracts/transcript-file.md](contracts/transcript-file.md).
