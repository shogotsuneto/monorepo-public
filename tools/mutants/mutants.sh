#!/usr/bin/env bash
# Mutation testing with Bazel. cargo-mutants lists the mutants (small changes to the code, one at a
# time); each one is applied to the work tree, the mutated crate's tests run with `bazel test`, and
# the file is put back. A mutant the tests do not catch shows where a test is missing.
# The result is a report: it never decides whether a change is done.
# Why Bazel and not cargo test, and every decision here: specs/020-mutation-testing/research.md
# (R3, R4, R6, R10); the commands and the report: specs/020-mutation-testing/contracts/commands.md.
#
#   tools/mutants/mutants.sh -p <crate>         every mutant of a crate (its package name)
#   tools/mutants/mutants.sh --diff <a>...<b>   only the mutants on lines the diff changes, in every
#                                               crate it touches (<b> may be empty: HEAD)
#
# Run from a clean work tree, and do not edit files while it runs.
set -euo pipefail

usage() {
  echo "usage: tools/mutants/mutants.sh -p <crate> | --diff <a>...<b>   (for example --diff origin/main...)" >&2
  exit 2
}

# --- Arguments ---
[ $# -eq 2 ] || usage
case "$1" in
  -p)
    scope="-p $2"
    list_args=(--package "$2")
    ;;
  --diff)
    # A three-dot range compares with where the branch left <a>: changes made on <a> since then
    # are not counted.
    case "$2" in *...*) ;; *) usage ;; esac
    scope="--diff $2"
    range=$2
    ;;
  *) usage ;;
esac

root=$(git rev-parse --show-toplevel)
cd "$root"
marker='~ changed by cargo-mutants ~'

# --- Checks before starting: nothing to lose, and no mutant left by a killed run ---
leftover=$(git grep -l -F "$marker" -- '*.rs' || true)
if [ -n "$leftover" ]; then
  echo "mutants.sh: a mutant from an earlier run is still in these files; restore them with git checkout -- <file> (or undo the change by hand if it is committed):" >&2
  echo "$leftover" >&2
  exit 1
fi
changed=$(git status --porcelain --untracked-files=no)
if [ -n "$changed" ]; then
  echo "mutants.sh: commit or stash your changes first; a run changes files in place:" >&2
  echo "$changed" >&2
  exit 1
fi

# --- Working files, and putting a mutated file back whatever happens ---
out=mutants.out
work=$(mktemp -d)
current=""  # the file that holds a mutant right now, if any
restore() {
  if [ -n "$current" ]; then
    cp "$work/original" "$current"
    current=""
  fi
}
trap 'restore; rm -rf "$work"' EXIT
trap 'restore; exit 130' INT
trap 'restore; exit 143' TERM
rm -rf "$out"
mkdir -p "$out"

# --- The mutants, from cargo-mutants ---
commit=$(git rev-parse HEAD)
base=null
if [ -n "${range:-}" ]; then
  left=${range%%...*}
  right=${range#*...}
  base=\"$(git merge-base "$left" "${right:-HEAD}")\"
  git diff "$range" > "$out/changes.diff"
  list_args=(--in-diff "$out/changes.diff")
fi
tool=$(cargo mutants --version)
cargo mutants --list --json --diff "${list_args[@]}" > "$work/list.json"
[ -s "$work/list.json" ] || echo "[]" > "$work/list.json"
count=$(jq length "$work/list.json")

# --- Each crate's test targets, without those tagged no-mutants ---
# The crate of a file is the nearest directory above it with a Cargo.toml.
crate_of() {
  local dir
  dir=$(dirname "$1")
  while [ "$dir" != "." ] && [ ! -f "$dir/Cargo.toml" ]; do
    dir=$(dirname "$dir")
  done
  echo "$dir"
}
: > "$work/crates"
i=0
while [ "$i" -lt "$count" ]; do
  crate_of "$(jq -r ".[$i].file" "$work/list.json")" >> "$work/crates"
  i=$((i + 1))
done
sort -u "$work/crates" -o "$work/crates"
# Per crate, in $work/targets/<n>: its targets; in $work/timeout/<n>: its test timeout
mkdir -p "$work/targets" "$work/timeout"
crate_number() {
  grep -nxF "$1" "$work/crates" | cut -d: -f1
}

# --- Baseline: the unmutated tests pass; their time sets the timeout ---
while read -r crate; do
  n=$(crate_number "$crate")
  expression="tests(//$crate/...) except attr(tags, \"no-mutants\", tests(//$crate/...))"
  bazel query "$expression" 2>/dev/null > "$work/targets/$n"
  if [ ! -s "$work/targets/$n" ]; then
    echo "mutants.sh: no Bazel test target under //$crate" >&2
    exit 1
  fi
  start=$SECONDS
  # shellcheck disable=SC2046 # one target per line
  if ! bazel test --nocache_test_results $(cat "$work/targets/$n") > "$work/log" 2>&1; then
    cat "$work/log" >&2
    echo "mutants.sh: the baseline (the unmutated tests of $crate) fails; fix it first" >&2
    exit 1
  fi
  timeout=$(((SECONDS - start) * 5))
  [ "$timeout" -ge 20 ] || timeout=20
  echo "$timeout" > "$work/timeout/$n"
  echo "ok       baseline of $crate in $((SECONDS - start))s"
done < "$work/crates"

# --- Each mutant: apply, test, put back, classify ---
: > "$work/outcomes"
for outcome in caught missed timeout unviable; do
  : > "$out/$outcome.txt"
done
begin=$SECONDS
i=0
while [ "$i" -lt "$count" ]; do
  name=$(jq -r ".[$i].name" "$work/list.json")
  file=$(jq -r ".[$i].file" "$work/list.json")
  jq -r ".[$i].diff" "$work/list.json" > "$work/mutant.diff"
  n=$(crate_number "$(crate_of "$file")")
  # The patch goes to a copy, which then replaces the file: patch leaves no backup in the tree.
  if ! patch -s -o "$work/mutated" "$file" < "$work/mutant.diff" > "$work/log" 2>&1; then
    cat "$work/log" >&2
    echo "mutants.sh: could not apply $name" >&2
    exit 1
  fi
  cp "$file" "$work/original"
  current=$file
  cp "$work/mutated" "$file"
  start=$SECONDS
  status=0
  # shellcheck disable=SC2046 # one target per line
  bazel test --test_timeout="$(cat "$work/timeout/$n")" $(cat "$work/targets/$n") > "$work/log" 2>&1 || status=$?
  restore
  case "$status" in
    0) outcome=missed ;;
    1) outcome=unviable ;;  # the build failed
    3) if grep -q TIMEOUT "$work/log"; then outcome=timeout; else outcome=caught; fi ;;
    *)
      cat "$work/log" >&2
      echo "mutants.sh: bazel ended with status $status on $name" >&2
      exit 1
      ;;
  esac
  echo "$name" >> "$out/$outcome.txt"
  printf '%s\t%s\n' "$outcome" "$name" >> "$work/outcomes"
  printf '%-8s %s in %ss\n' "$(echo "$outcome" | tr '[:lower:]' '[:upper:]')" "$name" "$((SECONDS - start))"
  i=$((i + 1))
done

# --- The report: summary, report.json, report.md ---
lines() { grep -c . "$out/$1.txt" || true; }
summary="$count mutants tested in $((SECONDS - begin))s: $(lines caught) caught, $(lines missed) missed, $(lines timeout) timeout, $(lines unviable) unviable"
jq -R -s 'split("\n") | map(select(length > 0) | split("\t") | {name: .[1], outcome: .[0]})' \
  "$work/outcomes" > "$work/mutants.json"
jq -n --arg tool "$tool" --arg commit "$commit" --argjson base "$base" --arg scope "$scope" \
  --slurpfile mutants "$work/mutants.json" \
  '{version: 1, tool: $tool, commit: $commit, base: $base, scope: $scope, mutants: $mutants[0]}' \
  > "$out/report.json"
{
  echo "<!-- mutants-report v1 -->"
  echo "Mutation testing (\`tools/mutants/mutants.sh $scope\`, at ${commit}): $summary"
  if [ -s "$out/missed.txt" ] || [ -s "$out/timeout.txt" ]; then
    echo
    sed 's/.*/- missed: `&`/' "$out/missed.txt"
    sed 's/.*/- timeout: `&`/' "$out/timeout.txt"
  fi
  echo
  echo "<details><summary>report.json</summary>"
  echo
  echo '```json'
  cat "$out/report.json"
  echo '```'
  echo
  echo "</details>"
} > "$out/report.md"
echo "$summary"
