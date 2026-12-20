#!/usr/bin/env bash
# Builds the application image with Bazel and copies its archive (the form `kind load image-archive`
# and `docker load` take) to OUT. Called by the Makefile: directly on Linux, inside the builder
# container on macOS (specs/015-heptapedal-image-bazel/research.md, R6).
#
#   build-image.sh OUT
#
# HEPTA_BAZEL_STARTUP and HEPTA_BAZEL_FLAGS add startup and build options (the builder container
# keeps Bazel's files on its cache volume and writes no bazel-* links into the checkout).
set -euo pipefail
mkdir -p "$(dirname "$1")"
out=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
cd "$(dirname "$0")/../../.."

# shellcheck disable=SC2086  # the two variables hold lists of options
bazel ${HEPTA_BAZEL_STARTUP:-} build ${HEPTA_BAZEL_FLAGS:-} \
  //projects/heptapedal:image_load --output_groups=tarball
# shellcheck disable=SC2086
bin=$(bazel ${HEPTA_BAZEL_STARTUP:-} info ${HEPTA_BAZEL_FLAGS:-} bazel-bin)
cp -f "$bin/projects/heptapedal/image_load/tarball.tar" "$out"
echo "wrote $out"
