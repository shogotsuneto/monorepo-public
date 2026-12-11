#!/usr/bin/env bash
# The repository check: runs find_broken_spec_refs.sh on every tracked file of
# the real checkout, minus files the Spec Kit CLI generates and overwrites on
# upgrade (their examples, such as a made-up spec directory, are not
# references we can fix).
#
# Tagged `local` and `external` in BUILD.bazel: its input is the whole tree,
# which Bazel cannot see, so it runs outside the sandbox and is never cached.
# Why: specs/001-decision-records/research.md (R4).
set -euo pipefail

tool=$1          # path to find_broken_spec_refs.sh
module_bazel=$2  # path to the root MODULE.bazel, used only to locate the root

# Outside the sandbox the MODULE.bazel Bazel hands us is a symlink to the real
# file in the checkout. Follow it (realpath), drop the file name (dirname):
# what is left is the root of the checkout.
root=$(cd "$(dirname "$(realpath "$module_bazel")")" && pwd)

# The root must be a git checkout, since the file list comes from git.
if ! git -C "$root" rev-parse --is-inside-work-tree > /dev/null 2>&1; then
  echo "FAIL: $root is not a git checkout; cannot list tracked files" >&2
  exit 1
fi

# File list: tracked files, minus the Spec Kit-managed ones:
#   .claude/skills/speckit-*        the Spec Kit skills
#   .specify/<managed dir>/...      templates, scripts, extensions, ...
#   .specify/<file>                 its config files at the top of .specify/
# .specify/memory/ (the constitution) is kept.
# The root goes to the tool as its argument, the list on its stdin.
git -C "$root" ls-files \
  | grep -vE '^\.claude/skills/speckit-|^\.specify/(extensions|integrations|scripts|templates|workflows)/|^\.specify/[^/]+$' \
  | bash "$tool" "$root"
