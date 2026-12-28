# Feature Specification: talknavi — live transcript with "me" and "other"

**Feature Branch**: `feature/014-talknavi-transcript`

**Created**: 2026-12-18

**Status**: Draft

**Input**: User description: "talknavi: first slice of a new project, `projects/talknavi/` (created in this repository). A native desktop app for macOS, written in Rust with a GUI, that assists a person during web meetings. This first slice is live transcription only. The person starts the app before a meeting and presses Start; macOS asks once for microphone and system-audio permission; while people talk, lines appear within a few seconds in a small always-on-top window, each labelled with one of two speakers: "me" (the microphone) or "other" (the audio of the meeting app). Pressing Stop saves the transcript as a text file on the Mac. Speech recognition runs on the Mac itself (a model downloaded on first use): no audio or text leaves the machine and no API key is needed. Design the flow audio → text → panel as separable parts from the start, so later features are added as parts. Out of scope, planned as later specs: identifying which remote participant spoke, summaries, explanation or search of technical terms, suggestions of what to say, cloud speech recognition, and composing several panels side by side or as a HUD. Constraint: the agent container is Linux, so the agent can build and test the logic only; the GUI, audio capture and permission dialogs are verified by the person by hand on their Mac."

## Who Does What *(mandatory)*

Once the app is in use:

| Step | Who | By hand or automatic |
|---|---|---|
| Start the app before a meeting | Person | By hand |
| Download the speech model (first use only) | App | Automatic after the person agrees to the download; progress is shown |
| Allow microphone and system-audio capture (first use only) | Person | By hand: answers the operating system's two permission prompts |
| Press Start | Person | By hand |
| Capture the microphone and the computer's audio output | App | Automatic |
| Turn speech into text and label each line "me" or "other" | App | Automatic |
| Show the lines in the always-on-top window | App | Automatic |
| Press Stop | Person | By hand |
| Save the transcript as a text file | App | Automatic (written during the session, complete at Stop) |

While the app is being built:

| Step | Who | By hand or automatic |
|---|---|---|
| Write the code and the tests for the parts that do not need a Mac | Agent in the container | Automatic (`bazel test //...`) |
| Build the app on a Mac, launch it, answer the permission prompts, hold a test call | Person | By hand, following a short checklist the agent writes |

**Worked example**: The person joins a call with headphones on, opens talknavi and presses Start.
They say "The release is next week, but authentication is not finished." About three seconds after
they stop talking, a line appears: `[me] The release is next week, but authentication is not
finished.` A colleague answers "Has the key rotation been done?", and a line appears:
`[other] Has the key rotation been done?` At the end of the call the person presses Stop; the window
shows where the transcript was saved, and the file contains the same lines with their times:

```text
talknavi transcript — started 2026-12-18 14:00
[14:00:12] me: The release is next week, but authentication is not finished.
[14:00:19] other: Has the key rotation been done?
```

**Manual work left to a person**: checking the app on a Mac (build, launch, permission prompts,
audio capture, a test call). It stays manual because the agent's container runs Linux and has no
microphone, no display and no macOS. The person confirmed this on 2026-12-18 (see Clarifications).
Planning made it more specific (told to the person in the conversation): the checks come in
three rounds (speed, capture, the whole app), each one paste-in block and a short reply; and two
changes only the person can make are asked for, allowing a download host in the container's
firewall and pushing a CI workflow change (plan, research R7 and R11).

**Secrets and private strings**: no secret is used (no account, no API key). The audio and the
transcript are private: they stay on the person's Mac and never enter this repository, a log that is
shared, or a network connection. Audio used in the repository's tests is generated for them or is a
public-domain recording, and contains nothing private.

## Clarifications

### Session 2026-12-18

No question was open after the person reviewed the defaults listed under Assumptions; what they
confirmed in the conversation is recorded here.

- Q: When only one of the two permissions is granted, should a session start? → A: Yes. The granted
  source is transcribed and the app says how to grant the other; with neither, no session starts
  (FR-020). The alternative, refusing to start until both are granted, was explained and not chosen.
  (Changed after Mac check 2, 2026-12-19: "with neither" cannot be detected for the computer's audio;
  see FR-020 as it now reads.)
- Q: Are the defaults under Assumptions accepted? → A: Yes, as listed, including headphones, "other"
  being everything the computer plays, automatic language detection, English app texts, the fixed
  transcript folder, and checks on a Mac done by hand.
- Q: Who operates each step? → A: The person runs the app on their Mac; the agent in the container
  writes and tests what runs on Linux. No step is done by an agent on the host.
- Q: How much is manual? → A: In use: starting the app, the two permission prompts once, agreeing to
  the model download once, Start and Stop. While building: the checks on a Mac, from the agent's checklist.
- Q: Which inputs are generated and which are typed? → A: The person types nothing. The hand
  checklist and the test audio are produced by the agent; the person reviews them.
- Q: Where do secrets or private strings pass? → A: No secret exists. Audio and transcripts stay on
  the Mac and are never sent, logged for sharing, or committed.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - See what is being said, as it is said (Priority: P1)

During a web meeting, the person keeps a small window beside the meeting app. Each time someone
finishes a sentence or pauses, the words appear as a new line, labelled "me" for what the person
said and "other" for what came from the meeting.

**Why this priority**: this is the whole value of the first slice, and every later feature
(summaries, term explanations, suggestions) reads this stream of labelled lines.

**Independent Test**: on a Mac, start a session during a call (or while a video plays), speak, and
check that both the person's words and the other side's words appear with the right label within a
few seconds.

**Acceptance Scenarios**:

1. **Given** a running session, **When** the person speaks a sentence and pauses, **Then** a line
   labelled "me" with that sentence appears within 5 seconds of the pause.
2. **Given** a running session, **When** speech comes out of the computer (the meeting app), **Then**
   a line labelled "other" with those words appears within 5 seconds of the pause.
3. **Given** the person and the other side talk at the same time, **When** both pause, **Then** each
   side's words appear as its own line with its own label, neither mixed into the other.
4. **Given** nobody is speaking, **When** time passes, **Then** no line is added.
5. **Given** the window is open, **When** the person clicks on the meeting app or another window,
   **Then** the transcript window stays visible on top, and the person can move and resize it.
6. **Given** more lines than fit in the window, **When** a new line arrives, **Then** the newest line
   is visible, and the person can scroll back to earlier lines without losing their place.

---

### User Story 2 - Keep the transcript after the meeting (Priority: P2)

When the meeting ends, the person presses Stop and finds the whole conversation as a text file on
their Mac, readable in any text editor.

**Why this priority**: without the file, the transcript is lost when the window closes; with it,
the first slice is already useful as meeting notes.

**Independent Test**: run a short session, press Stop, open the file whose location the app shows,
and compare it with what was on screen.

**Acceptance Scenarios**:

1. **Given** a session with lines, **When** the person presses Stop, **Then** capture ends, speech
   already captured is still turned into lines, and the app shows where the file is.
2. **Given** a saved file, **When** the person opens it, **Then** it holds every line shown in the
   window, in the same order, each with the time it was spoken and its label.
3. **Given** a session in progress, **When** the app quits unexpectedly, **Then** the file on disk
   holds the lines shown up to the last few seconds.
4. **Given** a finished session, **When** the person presses Start again, **Then** a new session
   writes a new file and the earlier file is unchanged.

---

### User Story 3 - First use without surprises (Priority: P3)

The first time, the app needs the speech model and two permissions. The person sees what is
missing, what will be downloaded and how large it is, and what each permission is for; afterwards
the app starts straight away.

**Why this priority**: it happens once, but a silent failure here (no permission, no model) looks
like "the app does not work".

**Independent Test**: on a Mac where the app has never run, start it, follow what it shows, and
reach a working session; then restart it and check that nothing is asked again.

**Acceptance Scenarios**:

1. **Given** no speech model on the Mac, **When** the person starts the app, **Then** it says what it
   will download and how large it is, downloads only after the person agrees, and shows progress.
2. **Given** an interrupted download, **When** the person starts the app again, **Then** the download
   continues or restarts, and a partly downloaded model is never used.
3. **Given** the microphone permission was refused, **When** the person presses Start, **Then** the
   app says that "me" will not be transcribed and how to allow it, and transcribes "other" alone.
4. **Given** the system-audio permission was refused, **When** the person presses Start, **Then** the
   app transcribes "me" alone and, for "other", says that no sound has been received from the
   computer yet and how to allow it (macOS does not tell the app that it was refused: FR-020).
5. **Given** the model is present and both permissions are granted, **When** the person starts the
   app, **Then** Start is available at once with no prompt.
6. **Given** the model is present, **When** the Mac has no network connection, **Then** a session
   works exactly as with one.

---

### Edge Cases

- The person uses loudspeakers instead of headphones: the microphone also hears the other side, so
  their words may appear twice, once as "other" and once as "me". This slice does not remove the
  echo; the app's README says to use headphones.
- The microphone or the output device changes during a session (headphones unplugged, another
  device chosen): the session continues on the new device or says clearly that one side stopped.
- A very long utterance with no pause: the text appears in parts instead of waiting for the end.
- Speech in a language the model handles poorly, or over loud noise or music: lines may be wrong;
  the app does not invent lines when nobody speaks.
- A long meeting (two hours): the window stays responsive and the file keeps growing; nothing is
  dropped because of length.
- The disk is full or the transcript folder cannot be written: the app says so at once and keeps
  showing lines in the window.
- The Mac sleeps or the lid closes during a session: on waking, the session either continues or is
  shown as stopped, with the file intact.
- Both permissions refused: the microphone's refusal is known and said; the computer's is not
  (FR-020), so the session starts and shows, for "other", that no sound has been received yet and how
  to allow it. Start is refused only when no source can be opened at all.
- The window is visible to others if the person shares their whole screen.

## Requirements *(mandatory)*

### Functional Requirements

**Session**

- **FR-001**: The person MUST be able to start and stop a transcription session with one action each.
- **FR-002**: The app MUST show at all times whether a session is running, and for each of the two
  sources whether it is being captured.
- **FR-003**: During a session the app MUST capture two sources separately: the microphone, and the
  audio the computer plays.
- **FR-004**: The app MUST NOT capture any audio outside a running session, except during a check
  of the sound that the person starts, which lasts a few seconds and neither recognises nor stores
  what it hears. (Reworded in review, 2026-12-28: the probe of the plan was not mentioned before.)

**Transcript**

- **FR-005**: The app MUST turn speech from each source into text lines, each carrying the time the
  speech began and a speaker label: "me" for the microphone, "other" for the computer's audio.
- **FR-006**: A line MUST appear within 5 seconds of the pause that ends it, on a supported Mac.
- **FR-007**: Speech longer than 30 seconds without a pause MUST appear in parts instead of waiting
  for its end.
- **FR-008**: The app MUST NOT add lines while a source is silent.
- **FR-009**: Speech from the two sources at the same time MUST produce separate lines. Lines are
  kept in the order they are completed, and each carries the time its speech began; a line is never
  held back to wait for another source (see plan, research R9).

**Window**

- **FR-010**: The transcript MUST be shown in a window that stays above other windows, and that the
  person can move and resize.
- **FR-011**: The window MUST keep the newest line visible unless the person has scrolled back, and
  MUST let the person return to the newest line with one action.

**File**

- **FR-012**: Each session MUST be written to its own plain-text file on the Mac, named by the
  session's start date and time, never overwriting an earlier one.
- **FR-013**: The file MUST be written as lines arrive, so that an unexpected exit loses at most the
  last few seconds.
- **FR-014**: After Stop, the app MUST show where the file is and offer to reveal it.
- **FR-015**: The app MUST NOT store audio: neither as files nor after its text has been produced.

**Privacy**

- **FR-016**: Speech recognition MUST run on the Mac. Audio and transcript text MUST NOT be sent
  over the network.
- **FR-017**: The only network use MUST be downloading the speech model, after the person agrees;
  with the model present, the app MUST work without a network connection.
- **FR-018**: The app MUST need no account, API key or other secret.

**First use and failures**

- **FR-019**: Before downloading the model, the app MUST state what is downloaded, from where and
  how large it is; it MUST show progress, and MUST verify the download before using it.
- **FR-020**: When one permission is missing, the app MUST say which source is affected and how to
  grant it, and MUST still transcribe the other source. For the computer's audio macOS does not tell
  an app that the permission was refused: a refused source delivers silence, like a computer that
  plays nothing (found at Mac check 2). So for that source the app MUST show, until the first sound
  arrives, that no sound has been received yet and how to grant the permission. When no source can
  be opened at all, it MUST explain what is missing and MUST NOT start a session.
- **FR-021**: A failure during a session (a device lost, the file not writable, recognition failing)
  MUST be shown in the window in plain words, and MUST NOT silently stop the transcript.

**Structure and verification**

- **FR-022**: The flow MUST be built from separable parts — capturing audio, turning audio into
  labelled lines, and showing or storing lines — joined by a stream of transcript lines, so that a
  later feature can read that stream or add a view without changing the existing parts.
- **FR-023**: Everything except audio capture, the window and the operating system's prompts MUST be
  testable without a Mac, from audio generated by the tests and public-domain recordings pinned by
  checksum, by the repository's standard test command. (Reworded in review, 2026-12-28: it said
  "kept in the repository", which the downloaded recording is not.)
- **FR-024**: The project MUST include a short checklist for the checks a person does by hand on a
  Mac, covering the acceptance scenarios that need one.
- **FR-025**: The project MUST live under `projects/talknavi/` with its own README, licence and
  origin record, and MUST follow the repository's single set of dependency versions.

### Key Entities

- **Session**: one run from Start to Stop. Has a start time, an end time, the state of each source,
  and one transcript.
- **Source**: where audio comes from. Two exist: the microphone and the computer's audio output.
  Each maps to one speaker label.
- **Speaker label**: "me" or "other". Later specs may add finer labels for the other side.
- **Transcript line**: a piece of recognised speech with the time it began, its speaker label and
  its text. The unit that views, the file and later features all read.
- **Transcript file**: the text file of one session: a heading with the start time, then one line
  per transcript line.
- **Speech model**: the data the app needs to recognise speech; downloaded once, kept on the Mac.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: In a 10-minute test call, at least 90% of utterances appear as a line within 5 seconds
  of the speaker pausing.
- **SC-002**: With headphones on, at least 95% of lines in a test call carry the right label ("me"
  or "other").
- **SC-003**: In a test call in clear speech, a reader can follow the conversation from the
  transcript alone (the person's judgement, recorded in the hand checklist).
- **SC-004**: From pressing Stop, the transcript file is complete and its location shown within
  10 seconds.
- **SC-005**: After the first use, the time from opening the app to a running session is under
  10 seconds and needs one action.
- **SC-006**: A session with the network disconnected behaves the same as with it connected; during
  any session, the app opens no network connection.
- **SC-007**: A two-hour session ends with the window still responsive and every shown line in the file.
- **SC-008**: A second feature that reads transcript lines can be added without editing the capture
  or recognition parts (checked in review of the structure, and by a test that attaches a second
  reader to the stream).

## Assumptions

Defaults chosen without asking, then accepted by the person on 2026-12-18 (see Clarifications).

- **Who uses it**: one person, on their own Mac, built from this repository. No installer, signing,
  notarisation or automatic update in this slice.
- **Supported Macs**: Apple Silicon, on a recent macOS that lets an app capture the computer's audio
  with a permission prompt and no extra audio driver. The plan names the minimum version.
- **Language of the speech**: detected automatically per utterance by a multilingual model, with
  Japanese and English as the languages checked by hand. A setting to fix the language is left to
  a later spec unless detection proves unreliable.
- **Language of the app**: window texts and the labels "me" and "other" are in English.
- **"Other" is everything the computer plays**, not only the meeting app: a video or a notification
  sound with speech would also be transcribed as "other". Picking one app is left to a later spec.
- **Headphones**: the person wears headphones. Removing the other side's voice from the microphone
  (echo cancellation) is out of scope.
- **Where files go**: a `talknavi` folder in the person's Documents folder; file name from the start
  date and time; plain text as in the worked example. Not configurable in this slice.
- **Model**: one model, chosen in the plan for a balance of speed and accuracy on the supported
  Macs; the size is told before the download. Choosing among models is left to a later spec.
- **A third prompt** (added in planning): macOS may ask once for access to the Documents folder
  when the first transcript is written. It is separate from the two audio permissions; if refused,
  the app reports that the file cannot be written (FR-021) and keeps showing lines.
- **Window**: one window holding the transcript and the Start/Stop control. It is an ordinary
  window to screen sharing: hiding it from a shared screen is out of scope.
- **Line length and timing**: a line ends at a pause; the exact pause length and the 30-second limit
  for long speech may be tuned in the plan as long as FR-006 and FR-007 hold.
- **Telling the other participants** that the meeting is being transcribed is the person's
  responsibility; the app shows no notice to them.
- **Checks on a Mac are by hand** in this slice. CI builds and tests what runs on Linux; whether CI
  also builds the macOS app is decided in the plan.
- **Test audio** is generated by the tests, or a public-domain recording downloaded and pinned by
  checksum, with nothing private.

**Out of scope, planned as later specs**: telling apart the participants on the other side;
summaries; explaining or searching technical terms; suggesting what to say; recognition by a cloud
service; several panels arranged side by side or as a HUD; other operating systems. Linux and
Windows are in view (said by the person on 2026-12-18): nothing is built for them in this slice, but
choices that would close them off are avoided.
