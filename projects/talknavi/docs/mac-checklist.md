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

## Round 3 — one short session

About five minutes. It answers the one question nothing else can: does the app, as a whole, turn
what is said on both sides into labelled lines and a file? Everything in it has only been tested in
parts, on Linux, with fake devices.

What is said is fixed, so that the transcript can be compared with it: the Mac speaks two sentences
(they are the computer's audio, so `other`), and you read two (`me`). Wear headphones: through the
speakers the microphone hears the Mac's voice too.

```sh
log=/tmp/talknavi-round3.txt
bazel run -c opt //projects/talknavi:run > "$log" 2>&1 &
echo "== The app opens in a moment. Headphones on, press Start (allow if macOS asks), then press Enter here"
read
date +"== %H:%M:%S the Mac speaks two sentences: they should appear as other"
say "Good morning. Can you hear me well today?"
sleep 3
say -v Kyoko "今日の会議は三時から始めます。" || echo "(no Japanese voice on this Mac: skipped)"
sleep 3
echo "== Now you. Read these two aloud, with a pause between; they should appear as me:"
echo "   Let us move the release to next Thursday."
echo "   来週の木曜日にリリースを延期しましょう。"
echo "== Then press Stop, wait for Saved, quit the app with Cmd-Q, and press Enter here"
read
wait
echo "== the transcript"
file=$(ls -t "$HOME/Documents/talknavi"/*.txt 2>/dev/null | head -1)
basename "$file"
cat "$file"
echo "== the end of the app's output"
tail -5 "$log" | cut -c1-300
```

What to report: the output from `== ... the Mac speaks` on, and three answers.

| Look at | Why |
|---|---|
| Did each line appear within a few seconds of the end of its sentence? | The delay is the point of the app (SC-001), and the file does not record it. |
| Did the two meters, `me` and `other`, move with the right side? | It shows the two sources are not swapped or mixed before recognition. |
| After Stop: did "Saved:" appear, and are the window's lines the ones in the output? | The window and the file read the same stream separately; this is the first time both run. |

The words and the labels are read from the output; you do not need to judge them.

The checks left out of this round, with why each matters, are in
[issue #27](https://github.com/shogotsuneto/monorepo-public/issues/27); ideas for making all of
this lighter are in [issue #28](https://github.com/shogotsuneto/monorepo-public/issues/28).
