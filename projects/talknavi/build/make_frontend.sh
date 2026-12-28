#!/usr/bin/env bash
# The action of talknavi_frontend (frontend.bzl): the directory the shell embeds
# (specs/014-talknavi-transcript/research.md, R2).
#
#   make_frontend.sh WASM_BINDGEN WASM NAME OUT ASSET...
set -euo pipefail
bindgen=$1 wasm=$2 name=$3 out=$4
shift 4

mkdir -p "$out"
"$bindgen" --target web --no-typescript --out-dir "$out" --out-name "$name" "$wasm"
for asset in "$@"; do
  cp "$asset" "$out/"
done
