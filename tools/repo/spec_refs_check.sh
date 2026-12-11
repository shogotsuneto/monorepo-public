#!/usr/bin/env bash
# Runs check_spec_refs.sh on the real checkout: every tracked file, minus files
# the Spec Kit CLI generates and overwrites on upgrade (their examples, such as
# a made-up spec directory, are not references we can fix).
#
# Tagged `local` and `external` in BUILD.bazel: its input is the whole tree,
# which Bazel cannot see, so it runs outside the sandbox and is never cached.
# Why: specs/001-decision-records/research.md (R4).
set -euo pipefail

checker=$1
module_bazel=$2

# Outside the sandbox the runfile is a symlink to the source file, so its real
# directory is the workspace root.
root=$(cd "$(dirname "$(realpath "$module_bazel")")" && pwd)
if ! git -C "$root" rev-parse --is-inside-work-tree > /dev/null 2>&1; then
  echo "FAIL: $root is not a git checkout; cannot list tracked files" >&2
  exit 1
fi

# Spec Kit-managed paths: .specify/ except the constitution under memory/, and
# the speckit-* skills.
git -C "$root" ls-files \
  | grep -vE '^\.claude/skills/speckit-|^\.specify/(extensions|integrations|scripts|templates|workflows)/|^\.specify/[^/]+$' \
  | bash "$checker" "$root"
