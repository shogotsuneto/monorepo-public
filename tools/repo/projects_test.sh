#!/usr/bin/env bash
# The repository check: runs check_projects.sh on the real checkout
# (specs/005-import-procedure/contracts/origin-record.md).
#
# Tagged `local` and `external` in BUILD.bazel: its input is projects/, README.md and .bazelignore
# of the checkout, which Bazel cannot declare, so it runs outside the sandbox and is never cached.
set -euo pipefail

check=$1         # path to check_projects.sh
module_bazel=$2  # path to the root MODULE.bazel, used only to locate the root

# Outside the sandbox the MODULE.bazel Bazel hands us is a symlink to the real file in the
# checkout. Follow it and drop the file name: what is left is the root of the checkout.
root=$(cd "$(dirname "$(realpath "$module_bazel")")" && pwd)
bash "$check" "$root"
