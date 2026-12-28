#!/bin/bash
# `bazel run //projects/talknavi:run [-- ARGUMENT...]`: opens talknavi.app and waits until it quits
# (specs/014-talknavi-transcript/contracts/parts.md).
#
# It is opened as an app, not started as a program: started from a terminal, it would borrow the
# terminal's permissions and usage texts (research.md, R12). What the app prints is shown when it
# quits; its exit status is not: `open -W` waits for the app but exits with its own status, which
# says only whether the app could be opened. A crash still exits 0 here.
set -euo pipefail

# The app bundle, as an absolute path; the rest of the arguments go to the app.
app=$(cd "$1" && pwd -P)
shift

# Open the app and wait until it quits, with what it prints going to a temporary file.
log=$(mktemp -t talknavi)
trap 'rm -f "$log"' EXIT
echo "Opening $app (quit the app to come back here)"
code=0
/usr/bin/open -n -W --stdout "$log" --stderr "$log" "$app" --args "$@" || code=$?
# Show what the app printed, and pass on whether `open` succeeded.
if [[ -s "$log" ]]; then
  echo "--- what the app printed ---"
  cat "$log"
fi
exit "$code"
