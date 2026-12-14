#!/usr/bin/env bash
# The repository check: runs find_broken_spec_refs.sh on the files spec_refs_filelist.sh lists:
# the tracked files of the real checkout, minus the ones Spec Kit manages and the files of
# projects not yet integrated (see spec_refs_filelist.sh).
#
# Tagged `local` and `external` in BUILD.bazel: its input is the whole tree,
# which Bazel cannot see, so it runs outside the sandbox and is never cached.
# Why: specs/001-decision-records/research.md (R4).
set -euo pipefail

tool=$1          # path to find_broken_spec_refs.sh
lister=$2        # path to spec_refs_filelist.sh
module_bazel=$3  # path to the root MODULE.bazel, used only to locate the root

# Outside the sandbox the MODULE.bazel Bazel hands us is a symlink to the real
# file in the checkout. Follow it (realpath), drop the file name (dirname):
# what is left is the root of the checkout.
root=$(cd "$(dirname "$(realpath "$module_bazel")")" && pwd)

# The root goes to the tool as its argument, the list on its stdin.
bash "$lister" "$root" | bash "$tool" "$root"
