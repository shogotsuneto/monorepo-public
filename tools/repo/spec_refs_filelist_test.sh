#!/usr/bin/env bash
# Tests spec_refs_filelist.sh, which lists the files repo_spec_refs_test hands to
# find_broken_spec_refs.sh: the tracked files, minus the ones the Spec Kit CLI manages, minus the
# files of projects not yet integrated (marked in .bazelignore; specs/005-import-procedure,
# research.md R4).
set -uo pipefail

lister=$1  # path to spec_refs_filelist.sh
failures=0
export GIT_CONFIG_NOSYSTEM=1 HOME="${TEST_TMPDIR:-/tmp}/home"
mkdir -p "$HOME"
export GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@example.com
export GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@example.com

root=$(mktemp -d "${TEST_TMPDIR:-/tmp}/tree.XXXXXX")
git init -q "$root"
mkdir -p "$root/projects/marked" "$root/projects/integrated" "$root/projects/marked-two" \
  "$root/.claude/skills/speckit-plan" "$root/.specify/templates" "$root/.specify/memory" "$root/docs"
for f in projects/marked/a.md projects/marked-two/b.md projects/integrated/c.md \
  .claude/skills/speckit-plan/SKILL.md .specify/templates/t.md .specify/init-options.json \
  .specify/memory/constitution.md docs/d.md README.md; do
  echo x > "$root/$f"
done
printf '# comment\nprojects/marked\n' > "$root/.bazelignore"
git -C "$root" add -A
git -C "$root" commit -q -m init

out=$(bash "$lister" "$root")
code=$?

want_in="projects/integrated/c.md projects/marked-two/b.md .specify/memory/constitution.md docs/d.md README.md .bazelignore"
want_out="projects/marked/a.md .claude/skills/speckit-plan/SKILL.md .specify/templates/t.md .specify/init-options.json"

[[ $code -eq 0 ]] || { echo "FAIL: exit $code" >&2; failures=$((failures + 1)); }
for f in $want_in; do
  if grep -qxF "$f" <<< "$out"; then echo "ok   [listed: $f]"; else
    echo "FAIL [listed: $f]: missing from:"$'\n'"$out" >&2; failures=$((failures + 1)); fi
done
for f in $want_out; do
  if grep -qxF "$f" <<< "$out"; then
    echo "FAIL [left out: $f]: listed in:"$'\n'"$out" >&2; failures=$((failures + 1)); else echo "ok   [left out: $f]"; fi
done

if ((failures > 0)); then
  echo "$failures failure(s)" >&2
  exit 1
fi
echo "OK"
