# Checks on a Mac

What talknavi does with a microphone, the computer's audio, a window and macOS's permission prompts
cannot be tested in the agent container or in CI (Linux). A person checks it on a Mac, in rounds;
each round is one block to paste into a terminal, at the repository's root, and a few things to look
at. Why these rounds: [research.md](../../../specs/014-talknavi-transcript/research.md) (R12).

Needed: macOS 14.6 or later on Apple silicon, the Xcode command line tools, and Bazel as the root
README describes.

Report in the conversation with the agent, not in the pull request: the output holds paths of your
home folder. The agent writes the result into the pull request without them.

## Round 1 — the build, the window, and the speed of recognition

It answers three questions before anything is built on top: does the project build with Bazel on
macOS, does the window open and show what the program sends, and which model is fast enough.

- The first build takes a while (the window toolkit and the recognition library are compiled).
- The block downloads three models from huggingface.co, 2.7 GB in all (154 MB, 970 MB, 1.6 GB),
  into `~/Library/Application Support/talknavi/models/`. Pasting the block is your agreement to
  that; delete the folder to get the space back.
- One of the two recordings is made on the Mac by its own Japanese voice (`say`). If the voice
  "Kyoko" is not installed, the Japanese runs end with "is not a WAV file"; that is fine for this
  round.
- At step 2 a window opens. Look at it (below), then quit the app with ⌘Q: the block goes on.

```sh
out=/tmp/talknavi-round1; mkdir -p $out
echo "== 0. the Mac: its macOS (the SDK is in step 2's output)"
sw_vers -productVersion 2>&1 | tee $out/0-mac.txt
echo "== 1. tests"
bazel test //projects/talknavi/... 2>&1 | tail -12 | cut -c1-300 | tee $out/1-test.txt
echo "== 2. the window (quit it with Cmd-Q to go on)"
bazel run -c opt //projects/talknavi:run 2>&1 | tail -8 | cut -c1-300 | tee $out/2-window.txt
otool -l bazel-bin/projects/talknavi/talknavi.app/Contents/MacOS/talknavi | grep -A4 LC_BUILD_VERSION | tee -a $out/2-window.txt
echo "== 3. recordings"
curl -sL -o $out/en.wav https://raw.githubusercontent.com/ggerganov/whisper.cpp/master/samples/jfk.wav
say -v Kyoko -o $out/ja.wav --data-format=LEI16@16000 "おはようございます。それでは定例会議を始めます。まず、先週のリリースについて報告します。認証サービスの更新は予定どおり完了しました。一方で、鍵のローテーションに関する手順書がまだ更新されていません。今週中に対応をお願いします。次に、来月の計画です。検索機能の改善を優先し、性能の測定から着手します。何か質問はありますか。"
echo "== 4. speed"
for model in tiny small large-v3-turbo; do for recording in en ja; do echo "-- $model, $recording"; echo y | bazel run -c opt --ui_event_filters=-info --noshow_progress //projects/talknavi/crates/app:transcribe -- --model $model $out/$recording.wav 2>&1 | cut -c1-400 | head -60; done; done | tee $out/4-speed.txt
echo "== done: the output is in $out"
```

What to look at in the window:

- it is small, titled "talknavi", and stays above other windows when you click on another app;
- it shows one line: `00:00:00  me  The window works: this line came from the program. 日本語も表示できます。`

What to report:

- the files `0-mac.txt`, `1-test.txt`, `2-window.txt` and `4-speed.txt` in `/tmp/talknavi-round1` (or the
  terminal's output), in particular the first error if a step failed;
- what the window showed, and whether it stayed on top.

Each run of step 4 says where the model ran: `on metal`, or `on cpu (the GPU could not be used: …)`
when the Mac's shader compiler refuses the recognition library's kernels.

What is expected: the tests pass; the window shows the line; for `large-v3-turbo`, an utterance of
about ten seconds is recognised in under three (each line of step 4 says how long the speech was and
how long recognising it took), and the Japanese text is right. If the large model is too slow,
`small` is the fallback and the lines show what its Japanese is like.

## Round 2 — the microphone, the computer's audio, and the permissions

It answers: does talknavi receive both sources, and what does it see when a permission is refused.
Nothing is recognised or written in this round. The app is opened three times; each time it starts
the probe by itself: both sources are open for ten seconds, and the window shows for each its level,
the loudest sample so far, and its state. Quit the app with ⌘Q each time: the block goes on.

Have something that plays sound ready (a video, music), through the speakers or headphones.

```sh
echo "== 1. first run: allow both prompts, speak, and play something"
bazel run -c opt //projects/talknavi:run -- probe 2>&1 | tail -4 | cut -c1-300
echo "== 2. now refuse the microphone: System Settings > Privacy & Security > Microphone > talknavi off. Then press Return"
read
bazel run -c opt //projects/talknavi:run -- probe 2>&1 | tail -4 | cut -c1-300
echo "== 3. microphone back on; refuse the computer's audio: Privacy & Security > Screen & System Audio Recording > System Audio Recording Only > talknavi off. Then press Return"
read
bazel run -c opt //projects/talknavi:run -- probe 2>&1 | tail -4 | cut -c1-300
echo "== done. Switch both back on if you like"
```

What to look at, each time, while speaking and with something playing:

1. First run. macOS asks twice: for the microphone, and for the computer's audio. What do the two
   prompts say? After allowing, does `microphone` move when you speak, and `computer` when
   something plays? If a prompt came too late for the ten seconds, press the button in the window
   to probe again.
2. Microphone refused. What does `microphone` show: "not permitted", or "no sound received yet"?
   Does macOS ask again?
3. Computer's audio refused. What does `computer` show while something plays: "no sound received
   yet", "not permitted", or "failed" with a reason? Does macOS ask again?

Also, if you can: during a probe, plug in or unplug headphones. Does the source go on (the level
still moves), or does it show "failed"?

What to report: for each run, the two lines the window ends with (state and "loudest"), the
prompts' texts, and anything the terminal printed. A screenshot of the window is as good.

What is expected: in the first run both sources end with "sound received". In the second the
microphone shows "not permitted". The third is the open question (research.md, R12): macOS has no
call that tells whether the computer's audio was refused, so "no sound received yet" is the likely
answer, and what the app says to the person in that case is decided from this round.

## Round 3 — the app

The whole thing, as a person uses it. It takes about half an hour, plus a long session once. Have
headphones, something that plays speech (a video, a podcast; English and Japanese if you can), and
if possible a test call with another device or person.

The model `large-v3-turbo` is already on this Mac from Round 1. Step 1 moves it away to see first
use, and puts nothing back by itself: the app downloads it again (1.6 GB).

```sh
models="$HOME/Library/Application Support/talknavi/models"
echo "== 1. first use: the model is moved away. In the window: read what it says, press Download, quit (Cmd-Q) at about half"
mv "$models" "$models.round3" 2>/dev/null
bazel run -c opt //projects/talknavi:run 2>&1 | tail -3 | cut -c1-300
echo "== 2. first use, again: the download continues. Let it finish, then do steps A to F below, then quit"
bazel run -c opt //projects/talknavi:run 2>&1 | tail -3 | cut -c1-300
echo "== 3. the transcripts"
ls -l "$HOME/Documents/talknavi" | tail -5
echo "== 4. once the app works: the old copy of the model can go"
echo "rm -rf \"$models.round3\""
```

In step 1, look at:

- what the window says before anything is downloaded: the model's name, its size, where it comes
  from; that nothing is downloaded until you press Download; the progress while it runs.

In step 2, look at:

- the download goes on from where it stopped, and says so; when it finishes, "Loading the speech
  model…" and then Start becomes available by itself.

Then, in the same run:

- **A. Start.** With headphones on, press Start. macOS should not ask again (it asked in Round 2);
  if it does, allow. The two meters, `me` and `other`, move with your voice and with what plays.
- **B. Lines.** Speak a sentence and pause: a line labelled `me` within about five seconds of the
  pause? Play speech: lines labelled `other`? Speak while it plays: each side on its own lines, no
  words of one in the other's? Stay silent with nothing playing for a minute: no line? Try both
  languages. Are the words right enough to follow?
- **C. The window.** Click on another app: the window stays on top? Move it, resize it. When the
  lines fill it, the newest stays visible; scroll back: your place is kept while new lines arrive,
  and "Jump to newest" brings you back.
- **D. Unplug.** Take the headphones off or unplug them during the session: do lines go on?
- **E. Stop.** Press Stop in the middle of a sentence. The button says "Finishing…", the last words
  still arrive, and the window shows "Saved:" with the file. "Show in Finder" shows it. Open it: the
  same lines as in the window, in the same order? How long from Stop to "Saved:"?
- **F. Again.** Press Start again: the window starts empty, and a second file is written.

Then, each on its own run of `bazel run -c opt //projects/talknavi:run`:

- **G. Open to running.** Quit, open again: how long from the window appearing to Start being
  available? Is anything asked?
- **H. No network.** Turn Wi-Fi off, run a short session: the same as before?
- **I. Quit during a session.** Start, get a few lines, quit with ⌘Q without Stop. Does the file in
  `~/Documents/talknavi` hold the lines that were shown?
- **J. One permission refused.** As in Round 2, refuse the microphone, start a session, play
  something: `other` is transcribed, and the window says why `me` is not and where to allow it?
  Then the other way round: the window says that no sound was received from the computer, and where
  to allow it, while `me` is transcribed? Switch both back on.
- **K. A long session, once.** Leave a session running for two hours with something playing (a long
  talk). At the end: is the window still quick to scroll and to stop? Does the file have every line?

What to report: for each letter, "as written" or what differed; the times asked for in E and G;
two or three lines that came out wrong, if any; a screenshot of the window during a session.

What is expected, from the spec: lines within 5 s of the pause for at least nine utterances in ten;
the right label on at least 95% of lines with headphones on; Stop to the complete file within 10 s;
open to a running session in under 10 s once the model is there; no difference without a network.
