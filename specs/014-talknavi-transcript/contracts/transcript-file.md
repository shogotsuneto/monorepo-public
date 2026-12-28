# Contract: the transcript file

What a person, or a later tool, may rely on.

## Location and name

`~/Documents/talknavi/talknavi-YYYY-MM-DD-HHMMSS.txt`, from the session's start in local time. The
folder is created when missing. An existing file is never opened for writing: if the name is taken,
`-2`, `-3`, … is added before `.txt` (FR-012).

A session in which nothing was recognised leaves no file.

## Content

UTF-8, lines ending in `\n`.

```text
talknavi transcript — started 2026-12-18 14:00
[14:00:12] me: The release is next week, but authentication is not finished.
[14:00:19] other: Has the key rotation been done?
```

- Line 1: `talknavi transcript — started YYYY-MM-DD HH:MM`.
- Every other line: `[HH:MM:SS] <speaker>: <text>`, where `<speaker>` is `me` or `other`, the time is
  when the speech began, and `<text>` holds no line break.
- Lines are in the order they were completed, which is the order shown in the window (FR-009). Times
  can therefore step back by a few seconds where two people spoke at once.
- Past midnight the time wraps; the date is in the heading only.

## Writing

Each line is appended and flushed when it is produced (FR-013). Nothing is rewritten. After Stop the
file is complete once the last waiting utterance has been recognised. The file holds text only
(FR-015).

## Failure

If the folder or the file cannot be written (no permission for Documents, disk full), the window
says so at once and keeps showing lines; writing is tried again with each new line, and the lines
missed in between are written first, so the file has no gap once writing works again (FR-021).
