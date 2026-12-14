#!/usr/bin/env bash
# Lists the files repo_spec_refs_test hands to find_broken_spec_refs.sh, one path per line,
# relative to ROOT:
#   - the tracked files of the checkout,
#   - minus files the Spec Kit CLI generates and overwrites on upgrade (their examples, such as a
#     made-up spec directory, are not references we can fix):
#       .claude/skills/speckit-*        the Spec Kit skills
#       .specify/<managed dir>/...      templates, scripts, extensions, ...
#       .specify/<file>                 its config files at the top of .specify/
#     .specify/memory/ (the constitution) is kept;
#   - minus the files of projects not yet integrated, marked `projects/<name>` in .bazelignore:
#     their references point into their source repository's own specs/ until their integration
#     (specs/005-import-procedure/research.md R4).
#
#   spec_refs_filelist.sh ROOT
set -euo pipefail

root=$1
git -C "$root" rev-parse --is-inside-work-tree > /dev/null 2>&1 \
  || { echo "FAIL: $root is not a git checkout; cannot list tracked files" >&2; exit 1; }

# The marked projects, as path prefixes "projects/<name>/"
marked=""
if [[ -f "$root/.bazelignore" ]]; then
  marked=$(sed -n 's|^\(projects/[^/[:space:]]*\)/\{0,1\}[[:space:]]*$|\1/|p' "$root/.bazelignore")
fi

git -C "$root" ls-files \
  | grep -vE '^\.claude/skills/speckit-|^\.specify/(extensions|integrations|scripts|templates|workflows)/|^\.specify/[^/]+$' \
  | awk -v marked="$marked" '
      BEGIN { n = split(marked, m, "\n") }
      {
        for (i = 1; i <= n; i++) if (m[i] != "" && index($0, m[i]) == 1) next
        print
      }'
