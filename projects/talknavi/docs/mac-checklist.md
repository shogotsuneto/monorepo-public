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
echo "== 0. the Mac: its macOS, then the SDK it builds with"
{ sw_vers -productVersion; xcrun --show-sdk-version; } 2>&1 | tee $out/0-mac.txt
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
