#!/bin/bash
# `bazel run //projects/talknavi:run [-- ARGUMENT...]`: opens talknavi.app and waits until it quits
# (specs/014-talknavi-transcript/contracts/parts.md).
#
# It is opened as an app, not started as a program: started from a terminal, it would borrow the
# terminal's permissions and usage texts (research.md, R12). What the app prints is shown when it quits.
set -euo pipefail
app=$(cd "$1" && pwd -P)
shift

log=$(mktemp -t talknavi)
trap 'rm -f "$log"' EXIT
echo "Opening $app (quit the app to come back here)"
code=0
/usr/bin/open -n -W --stdout "$log" --stderr "$log" "$app" --args "$@" || code=$?
if [[ -s "$log" ]]; then
  echo "--- what the app printed ---"
  cat "$log"
fi
exit "$code"
