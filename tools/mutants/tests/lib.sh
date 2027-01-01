#!/usr/bin/env bash
# Shared helpers for the tools/mutants tests (sourced by each sh_test).
# - Replaces cargo and bazel with fakes that log their arguments and answer through a handler the
#   test writes: no real mutant is built or tested inside `bazel test`.
# - Builds a throwaway repository with one crate and writes cargo-mutants' list for it.
# - Assertions.
set -euo pipefail

: "${TEST_TMPDIR:=$(mktemp -d)}"
BASE_PATH=$PATH
export HOME="$TEST_TMPDIR/home"
mkdir -p "$HOME"
export GIT_CONFIG_NOSYSTEM=1
export GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@example.com
export GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@example.com

# Runfiles of the repository root and of the script under test
SRC_ROOT="${TEST_SRCDIR:?}/_main"
MUTANTS_SRC_DIR="$SRC_ROOT/tools/mutants"

_fail_count=0
_case_name=""

fail() {
  echo "FAIL [${_case_name}]: $*" >&2
  _fail_count=$((_fail_count + 1))
}

# Starts a test case: fresh fakes, logs and repository ($REPO, with one crate at $CRATE_DIR)
begin_case() {
  _case_name=$1
  export PATH="$BASE_PATH"
  CASE_DIR=$(mktemp -d "$TEST_TMPDIR/case.XXXXXX")
  FAKE_BIN="$CASE_DIR/bin"
  mkdir -p "$FAKE_BIN"
  for cmd in cargo bazel; do
    : > "$CASE_DIR/$cmd.log"
    # The handler ($CASE_DIR/<cmd>.handler) defines fake_<cmd>; the default one is below.
    cat > "$FAKE_BIN/$cmd" <<FAKE
#!/usr/bin/env bash
# Log the arguments on one line (newlines become spaces)
printf '%s ' "\$@" | tr '\n' ' ' >> "$CASE_DIR/$cmd.log"
echo >> "$CASE_DIR/$cmd.log"
CASE_DIR="$CASE_DIR"
. "$CASE_DIR/$cmd.handler"
fake_$cmd "\$@"
FAKE
    chmod +x "$FAKE_BIN/$cmd"
  done
  # cargo: the version, and the list written by add_mutant (or an empty one)
  set_handler cargo <<'END'
fake_cargo() {
  case "$*" in
    "mutants --version") echo "cargo-mutants 27.1.0" ;;
    *--list*) if [ -f "$CASE_DIR/list.json" ]; then cat "$CASE_DIR/list.json"; else echo "[]"; fi ;;
  esac
}
END
  # bazel: one test target per crate; `test` passes unless the handler says otherwise
  set_handler bazel <<'END'
fake_bazel() {
  case "$1" in
    query) echo "//${2#tests(//}" | sed 's|/\.\.\.).*|:c_test|' ;;
    test) return 0 ;;
  esac
}
END
  export PATH="$FAKE_BIN:$BASE_PATH"
  make_repo
}

# Sets how a fake behaves; the handler's body comes on stdin:
#   set_handler bazel <<'END'
#   fake_bazel() { ...; }
#   END
set_handler() {
  cat > "$CASE_DIR/$1.handler"
}

# A repository with one crate, projects/p/crates/c, committed, as the current directory
make_repo() {
  REPO="$CASE_DIR/repo"
  CRATE_DIR="projects/p/crates/c"
  mkdir -p "$REPO/$CRATE_DIR/src"
  git -C "$REPO" init -q -b main
  printf '[package]\nname = "c"\n' > "$REPO/$CRATE_DIR/Cargo.toml"
  printf 'fn one() -> u32 {\n    1\n}\n\nfn two() -> u32 {\n    2\n}\n' > "$REPO/$CRATE_DIR/src/lib.rs"
  git -C "$REPO" add -A
  git -C "$REPO" commit -q -m init
  cd "$REPO"
}

# Adds a crate (its directory, relative to the repository) and commits it
add_crate() {
  mkdir -p "$REPO/$1/src"
  printf '[package]\nname = "%s"\n' "$(basename "$1")" > "$REPO/$1/Cargo.toml"
  printf 'fn one() -> u32 {\n    1\n}\n' > "$REPO/$1/src/lib.rs"
  git -C "$REPO" add -A
  git -C "$REPO" commit -q -m "add $1"
}

# Adds a mutant to the list cargo-mutants gives: add_mutant <file> <line> <new text> <description>.
# Its name is "<file>:<line>:5: <description>", and its diff replaces that line with the new text
# and cargo-mutants' marker, in the tool's format (the "+++" line holds the description).
add_mutant() {
  local file=$1 line=$2 text=$3 description=$4 mutated diff name
  mutated="$CASE_DIR/mutated"
  awk -v n="$line" -v t="$text" 'NR == n { print "    " t " /* ~ changed by cargo-mutants ~ */"; next } { print }' \
    "$REPO/$file" > "$mutated"
  diff=$(diff -u --label "$file" --label "$description" "$REPO/$file" "$mutated" || true)
  name="$file:$line:5: $description"
  [ -f "$CASE_DIR/list.json" ] || echo "[]" > "$CASE_DIR/list.json"
  jq --arg name "$name" --arg file "$file" --arg diff "$diff" \
    '. + [{name: $name, file: $file, diff: $diff, package: "c"}]' \
    "$CASE_DIR/list.json" > "$CASE_DIR/list.next"
  mv "$CASE_DIR/list.next" "$CASE_DIR/list.json"
}

# Runs the script under test in $REPO; sets $out (stdout and stderr) and $status
run_mutants() {
  status=0
  out=$("$MUTANTS_SRC_DIR/mutants.sh" "$@" 2>&1) || status=$?
}

assert_eq() {
  [ "$1" = "$2" ] || fail "${3:-values differ}: expected '$2', got '$1'"
}

assert_contains() {
  case "$1" in *"$2"*) ;; *) fail "${3:-missing}: no '$2' in:
$1" ;; esac
}

assert_not_contains() {
  case "$1" in *"$2"*) fail "${3:-unexpected}: '$2' found in:
$1" ;; esac
}

# The fakes' call logs
calls() {
  cat "$CASE_DIR/$1.log"
}

assert_called() {
  grep -qF -- "$2" "$CASE_DIR/$1.log" || fail "${3:-not called}: $1 $2. Log:
$(calls "$1")"
}

assert_not_called() {
  if grep -qF -- "$2" "$CASE_DIR/$1.log"; then
    fail "${3:-called}: $1 $2. Log:
$(calls "$1")"
  fi
}

# The source files are back as committed
assert_clean() {
  local changed
  changed=$(git -C "$REPO" status --porcelain --untracked-files=no)
  [ -z "$changed" ] || fail "${1:-files left changed}: $changed"
}

finish() {
  if [ "$_fail_count" -gt 0 ]; then
    echo "$_fail_count failure(s)" >&2
    exit 1
  fi
  echo "OK"
}
