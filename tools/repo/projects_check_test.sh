#!/usr/bin/env bash
# Tests check_projects.sh against specs/005-import-procedure/contracts/origin-record.md,
# specs/007-import-replacement/contracts/origin-record.md ("//tools/repo:projects_test") and
# specs/009-heptapedal-bazel-build/contracts/not-yet-integrated-list.md. Each case builds a fixture tree in a temporary directory: a
# projects/ directory, a README with the list markers and a .bazelignore. It then runs the check
# and compares the exit code and output.
set -uo pipefail

check=$1  # path to check_projects.sh
failures=0

sha1=$(printf '%040d' 0 | tr 0 a)
sha256=$(printf '%064d' 0 | tr 0 b)

# new_tree: a fixture root with an empty projects/ (only .gitkeep), an empty list and a
# .bazelignore holding only a comment
new_tree() {
  local root
  root=$(mktemp -d "${TEST_TMPDIR:-/tmp}/tree.XXXXXX")
  mkdir -p "$root/projects"
  : > "$root/projects/.gitkeep"
  printf '# Repo\n\n<!-- not-yet-integrated:start -->\n<!-- not-yet-integrated:end -->\n' > "$root/README.md"
  printf '# comment\n' > "$root/.bazelignore"
  echo "$root"
}

# origin ROOT NAME LINES...: writes projects/NAME/ORIGIN with the given lines
origin() {
  local root=$1 name=$2
  shift 2
  mkdir -p "$root/projects/$name"
  printf '%s\n' "$@" > "$root/projects/$name/ORIGIN"
}

# imported ROOT NAME [DATE]: a valid public imported record
imported() {
  origin "$1" "$2" "# comment" "source: https://example.com/o/$2" "commit: $sha1" \
    "imported: ${3:-2026-12-20}" "history: in the source repository, archived"
}

# expect NAME WANT_EXIT WANT_OUTPUT ROOT
expect() {
  local name=$1 want_exit=$2 want_out=$3 root=$4 out code
  out=$(bash "$check" "$root" 2>&1)
  code=$?
  if [[ $code -ne $want_exit ]]; then
    echo "FAIL [$name]: exit $code, want $want_exit; output:"$'\n'"$out" >&2
    failures=$((failures + 1))
  elif [[ -n "$want_out" && "$out" != *"$want_out"* ]]; then
    echo "FAIL [$name]: output lacks '$want_out'; output:"$'\n'"$out" >&2
    failures=$((failures + 1))
  else
    echo "ok   [$name]"
  fi
}

# --- ORIGIN (items 1 and 2) ---------------------------------------------------------------------

t=$(new_tree)
expect "empty projects/ passes" 0 "" "$t"

t=$(new_tree); imported "$t" app
expect "valid public imported record" 0 "" "$t"

t=$(new_tree)
origin "$t" app "source: not recorded: private source" "commit: $sha256" "imported: 2026-12-20" \
  "history: not readable here"
expect "valid private imported record (SHA-256 ID)" 0 "" "$t"

t=$(new_tree)
origin "$t" app "source: https://example.com/o/app" "commit: $sha1" "imported: 2026-12-20" \
  "history: not readable here"
expect "public source whose history is not readable here" 0 "" "$t"

t=$(new_tree); origin "$t" app "source: created in this repository"
expect "valid created-here record" 0 "" "$t"

t=$(new_tree); mkdir -p "$t/projects/app"
expect "missing ORIGIN" 1 "projects/app: no ORIGIN" "$t"

t=$(new_tree)
origin "$t" app "source: https://example.com/o/app" "imported: 2026-12-20" \
  "history: in the source repository, archived"
expect "missing key" 1 "projects/app: ORIGIN: missing 'commit'" "$t"

t=$(new_tree)
origin "$t" app "source: https://example.com/o/app" "commit:" "imported: 2026-12-20" \
  "history: in the source repository, archived"
expect "empty value" 1 "projects/app: ORIGIN: empty 'commit'" "$t"

t=$(new_tree); imported "$t" app; echo "owner: me" >> "$t/projects/app/ORIGIN"
expect "unknown key" 1 "projects/app: ORIGIN: unknown key 'owner'" "$t"

t=$(new_tree); imported "$t" app; echo "imported: 2026-12-21" >> "$t/projects/app/ORIGIN"
expect "repeated key" 1 "projects/app: ORIGIN: repeated 'imported'" "$t"

t=$(new_tree); imported "$t" app; echo "this is not a key line" >> "$t/projects/app/ORIGIN"
expect "malformed line" 1 "projects/app: ORIGIN: malformed line" "$t"

t=$(new_tree)
origin "$t" app "source: https://example.com/o/app" "commit: abc123" "imported: 2026-12-20" \
  "history: in the source repository, archived"
expect "short commit ID" 1 "projects/app: ORIGIN: 'commit'" "$t"

t=$(new_tree)
origin "$t" app "source: https://example.com/o/app" "commit: $(printf '%040d' 0 | tr 0 A)" \
  "imported: 2026-12-20" "history: in the source repository, archived"
expect "uppercase commit ID" 1 "projects/app: ORIGIN: 'commit'" "$t"

t=$(new_tree)
origin "$t" app "source: https://example.com/o/app" "commit: $sha1" "imported: 20.12.2026" \
  "history: in the source repository, archived"
expect "malformed date" 1 "projects/app: ORIGIN: 'imported'" "$t"

t=$(new_tree)
origin "$t" app "source: https://example.com/o/app" "commit: $sha1" "imported: 2026-12-20" \
  "history: somewhere"
expect "unknown history value" 1 "projects/app: ORIGIN: 'history'" "$t"

t=$(new_tree)
origin "$t" app "source: not recorded: private source" "commit: $sha1" "imported: 2026-12-20" \
  "history: in the source repository, archived"
expect "private source marked archived" 1 "projects/app: ORIGIN: a private source" "$t"

t=$(new_tree); origin "$t" app "source: created in this repository" "commit: $sha1"
expect "created-here record with extra keys" 1 "projects/app: ORIGIN: 'created in this repository'" "$t"

t=$(new_tree); imported "$t" app; origin "$t" other "nonsense"
expect "every problem is reported, naming the project" 1 "projects/other" "$t"

# --- Differences from the source commit (specs/007-import-replacement, contracts/origin-record.md)

# with_diffs ROOT NAME LINES...: a valid private imported record followed by the given lines, and
# the files a correct import would have: a.txt, d/b.txt and the symlink ln
with_diffs() {
  local root=$1 name=$2
  shift 2
  origin "$root" "$name" "source: not recorded: private source" "commit: $sha1" \
    "imported: 2026-12-20" "history: not readable here" "$@"
  mkdir -p "$root/projects/$name/d"
  echo a > "$root/projects/$name/a.txt"
  echo b > "$root/projects/$name/d/b.txt"
  ln -s d/b.txt "$root/projects/$name/ln"
}

t=$(new_tree)
with_diffs "$t" app "replaced: a.txt" "replaced: ln" "renamed: d/b.txt" "excluded: gone.bin" \
  "excluded: d/gone~2.txt"
expect "a record with replaced, renamed and excluded lines" 0 "" "$t"

for key in replaced renamed excluded; do
  t=$(new_tree); origin "$t" app "source: created in this repository" "$key: a.txt"
  expect "'$key' in a created-here record" 1 "projects/app: ORIGIN: 'created in this repository'" "$t"

  t=$(new_tree); with_diffs "$t" app "$key:"
  expect "an empty '$key'" 1 "projects/app: ORIGIN: empty '$key'" "$t"
done

t=$(new_tree); with_diffs "$t" app "replaced: a.txt" "replaced: a.txt"
expect "a path repeated within 'replaced'" 1 "projects/app: ORIGIN: repeated 'replaced: a.txt'" "$t"

t=$(new_tree); with_diffs "$t" app "excluded: gone" "excluded: gone"
expect "a path repeated within 'excluded'" 1 "projects/app: ORIGIN: repeated 'excluded: gone'" "$t"

t=$(new_tree); with_diffs "$t" app "replaced: a.txt" "renamed: a.txt"
expect "one path under two keys" 0 "" "$t"

t=$(new_tree); with_diffs "$t" app "replaced: ORIGIN"
expect "'replaced' naming ORIGIN" 1 "projects/app: ORIGIN: 'replaced: ORIGIN'" "$t"

t=$(new_tree); with_diffs "$t" app "renamed: ORIGIN"
expect "'renamed' naming ORIGIN" 1 "projects/app: ORIGIN: 'renamed: ORIGIN'" "$t"

# The lines record the import commit; later changes to the files do not touch them
# (specs/007-import-replacement, contracts/origin-record.md)
t=$(new_tree); with_diffs "$t" app "replaced: missing.txt"
expect "'replaced' naming a file removed after the import" 0 "" "$t"

t=$(new_tree); with_diffs "$t" app "renamed: d"
expect "'renamed' naming a path that is now a directory" 0 "" "$t"

t=$(new_tree); with_diffs "$t" app "renamed: ../other/x"
expect "'renamed' naming a path outside the project" 1 "projects/app: ORIGIN: 'renamed: ../other/x'" "$t"

t=$(new_tree); with_diffs "$t" app "excluded: a.txt"
expect "'excluded' naming a file added after the import" 0 "" "$t"

t=$(new_tree); with_diffs "$t" app "excluded: d"
expect "'excluded' naming a directory added after the import" 0 "" "$t"

t=$(new_tree); with_diffs "$t" app "excluded: /etc/x"
expect "'excluded' naming an absolute path" 1 "projects/app: ORIGIN: 'excluded: /etc/x'" "$t"

t=$(new_tree); with_diffs "$t" app "replaced: a.txt" "commit: $sha1"
expect "'commit' still may not repeat" 1 "projects/app: ORIGIN: repeated 'commit'" "$t"

# --- The not-yet-integrated mark and the README list (items 3 to 5) -----------------------------

# mark ROOT NAME [DATE]: marks NAME as not yet integrated in .bazelignore and the README list
mark() {
  echo "projects/$2" >> "$1/.bazelignore"
  sed -i.bak "s|^<!-- not-yet-integrated:end -->|- \`projects/$2/\`: imported ${3:-2026-12-20}\n&|" "$1/README.md"
  rm -f "$1/README.md.bak"
}

t=$(new_tree); imported "$t" app; mkdir -p "$t/projects/app/src"; echo 'broken(' > "$t/projects/app/BUILD"
mark "$t" app
expect "a marked project with its own BUILD file passes" 0 "" "$t"

t=$(new_tree); imported "$t" app; imported "$t" zed; mark "$t" app; mark "$t" zed
expect "two marked projects" 0 "" "$t"

t=$(new_tree); echo "projects/ghost" >> "$t/.bazelignore"
expect ".bazelignore marks a project that does not exist" 1 "projects/ghost" "$t"

t=$(new_tree); imported "$t" app; mkdir -p "$t/projects/app/sub"; echo "projects/app/sub" >> "$t/.bazelignore"
expect ".bazelignore names a subdirectory of a project" 1 "projects/app/sub" "$t"

t=$(new_tree); imported "$t" app; echo "projects/app" >> "$t/.bazelignore"
expect "marked in .bazelignore but not in the README list" 1 "projects/app: marked in .bazelignore but not listed in README.md" "$t"

t=$(new_tree); imported "$t" app; mark "$t" app; sed -i.bak '/^projects\/app$/d' "$t/.bazelignore"
expect "listed as only imported, but Bazel loads it" 1 "projects/app: Bazel loads it, so its README.md entry must say what is missing" "$t"

# The second form, for a project that is half integrated
# (specs/009-heptapedal-bazel-build/contracts/not-yet-integrated-list.md)

# half ROOT NAME TEXT [DATE]: lists NAME with "; missing: TEXT", without a .bazelignore mark
half() {
  sed -i.bak "s|^<!-- not-yet-integrated:end -->|- \`projects/$2/\`: imported ${4:-2026-12-20}; missing: $3\n&|" "$1/README.md"
  rm -f "$1/README.md.bak"
}

t=$(new_tree); imported "$t" app; half "$t" app "the browser bundle; images, releases"
expect "half integrated: listed with what is missing, not marked" 0 "" "$t"

t=$(new_tree); imported "$t" app; imported "$t" zed; half "$t" app "images"; mark "$t" zed
expect "a half-integrated and an imported project" 0 "" "$t"

t=$(new_tree); imported "$t" app; half "$t" app "images"; echo "projects/app" >> "$t/.bazelignore"
expect "listed with what is missing, but Bazel does not load it" 1 "projects/app: marked in .bazelignore, so its README.md entry must not say what is missing" "$t"

t=$(new_tree); imported "$t" app
expect "integrated: neither marked nor listed" 0 "" "$t"

t=$(new_tree); imported "$t" app; half "$t" app ""
expect "an empty missing text" 1 "README.md: malformed entry" "$t"

t=$(new_tree); imported "$t" app; half "$t" app "   "
expect "a blank missing text" 1 "README.md: malformed entry" "$t"

t=$(new_tree); imported "$t" app 2026-12-20; half "$t" app "images" 2026-12-21
expect "a half-integrated project's date that differs from ORIGIN" 1 "projects/app: README.md says imported 2026-12-21, ORIGIN says 2026-12-20" "$t"

t=$(new_tree); half "$t" ghost "images"
expect "a listed project that does not exist" 1 "projects/ghost: listed in README.md but does not exist" "$t"

t=$(new_tree); imported "$t" app; mark "$t" app; half "$t" app "images"
expect "a project listed twice" 1 "projects/app: listed more than once in README.md" "$t"

t=$(new_tree); sed -i.bak '/not-yet-integrated:end/d' "$t/README.md"
expect "a missing marker" 1 "README.md: the not-yet-integrated list" "$t"

t=$(new_tree); echo '<!-- not-yet-integrated:start -->' >> "$t/README.md"
expect "a repeated marker" 1 "README.md: the not-yet-integrated list" "$t"

t=$(new_tree); imported "$t" app 2026-12-20; mark "$t" app 2026-12-21
expect "a README date that differs from ORIGIN" 1 "projects/app: README.md says imported 2026-12-21, ORIGIN says 2026-12-20" "$t"

t=$(new_tree); imported "$t" app; mark "$t" app; sed -i.bak 's/^- `projects\/app\/`.*/- app, sometime/' "$t/README.md"
expect "a malformed list entry" 1 "README.md: malformed entry" "$t"

if ((failures > 0)); then
  echo "$failures failure(s)" >&2
  exit 1
fi
echo "OK"
