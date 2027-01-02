#!/usr/bin/env bash
# Builds images with Bazel and copies each archive (the form `kind load image-archive` and
# `docker load` take) to its OUT. Called by the Makefile: directly on Linux, inside the builder
# container on macOS (specs/015-heptapedal-image-bazel/research.md, R6; the frontend's image,
# specs/021-heptapedal-web-deploy/research.md, R7).
#
#   build-image.sh OUT [LOAD_TARGET OUT]...
#
# The first OUT is the application's image (//projects/heptapedal:image_load); each further pair names
# another oci_load target and where its archive goes. All are built in one Bazel run.
#
# HEPTA_BAZEL_STARTUP and HEPTA_BAZEL_FLAGS add startup and build options (the builder container
# keeps Bazel's files on its cache volume and writes no bazel-* links into the checkout).
set -euo pipefail

# --- The targets and their archives, as absolute paths (the script moves to the repository) -----
targets=(//projects/heptapedal:image_load)
outs=("$1")
shift
while [[ $# -gt 0 ]]; do
  [[ $# -ge 2 ]] || { echo "build-image.sh: $1 has no OUT" >&2; exit 2; }
  targets+=("$1")
  outs+=("$2")
  shift 2
done
for i in "${!outs[@]}"; do
  mkdir -p "$(dirname "${outs[$i]}")"
  outs[i]=$(cd "$(dirname "${outs[$i]}")" && pwd)/$(basename "${outs[$i]}")
done
cd "$(dirname "$0")/../../.."

# --- Build them all, then copy each archive -------------------------------------------------------
# shellcheck disable=SC2086  # the two variables hold lists of options
bazel ${HEPTA_BAZEL_STARTUP:-} build ${HEPTA_BAZEL_FLAGS:-} "${targets[@]}" --output_groups=tarball
# shellcheck disable=SC2086
bin=$(bazel ${HEPTA_BAZEL_STARTUP:-} info ${HEPTA_BAZEL_FLAGS:-} bazel-bin)
for i in "${!targets[@]}"; do
  # //projects/heptapedal/web:image_load -> projects/heptapedal/web/image_load
  path=${targets[$i]#//}
  path=${path/://}
  cp -f "$bin/$path/tarball.tar" "${outs[$i]}"
  echo "wrote ${outs[$i]}"
done
