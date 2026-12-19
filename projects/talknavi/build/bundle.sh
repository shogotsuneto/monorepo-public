#!/bin/bash
# The action of macos_app (app_bundle.bzl): assembles the bundle and signs it ad hoc
# (specs/014-talknavi-transcript/research.md, R12).
#
#   bundle.sh OUT.app BINARY INFO_PLIST NAME
set -euo pipefail
app=$1 binary=$2 plist=$3 name=$4

mkdir -p "$app/Contents/MacOS"
cp "$binary" "$app/Contents/MacOS/$name"
chmod 755 "$app/Contents/MacOS/$name"
cp "$plist" "$app/Contents/Info.plist"
chmod 644 "$app/Contents/Info.plist"

# "-": no identity, a signature made on this machine. Enough to be an app of its own to macOS; it
# changes with every build, so macOS may ask for the permissions again after a rebuild.
/usr/bin/codesign --force --sign - "$app"
