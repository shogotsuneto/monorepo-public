#!/usr/bin/env bash
# The repository check: runs check_cargo_versions.sh on the real checkout. Tagged `local` and
# `external` in BUILD.bazel, like projects_test.sh and for the same reason.
set -euo pipefail

check=$1         # path to check_cargo_versions.sh
module_bazel=$2  # path to the root MODULE.bazel, a symlink into the checkout

root=$(cd "$(dirname "$(realpath "$module_bazel")")" && pwd)
bash "$check" "$root"
