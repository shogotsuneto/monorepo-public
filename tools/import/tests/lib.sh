#!/usr/bin/env bash
# Shared helpers for the tools/import tests (sourced by each sh_test).
# - Builds throwaway repositories with real git: a SHA-1 source and a SHA-256 target, the
#   combination of a real import (specs/005-import-procedure/research.md R1).
# - Replaces gitleaks with a fake: CI's Bazel job has no gitleaks, and its version is pinned only in
#   .mise.toml (research.md R7).
# - Assertions.
set -euo pipefail

: "${TEST_TMPDIR:=$(mktemp -d)}"
export HOME="$TEST_TMPDIR/home"
mkdir -p "$HOME"
export GIT_CONFIG_NOSYSTEM=1
export GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@example.com
export GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@example.com
git config --global init.defaultBranch main
git config --global protocol.file.allow always

SRC_ROOT="${TEST_SRCDIR:?}/_main"
IMPORT_SH="$SRC_ROOT/tools/import/import.sh"
CHECK_PROJECTS_SH="$SRC_ROOT/tools/repo/check_projects.sh"
BASE_PATH=$PATH

# The gitleaks version the fake reports and the throwaway target pins
GITLEAKS_PIN=8.30.1

# The import spec's number, built at runtime so that this file holds no literal spec path for the
# whole-tree spec-reference check to read
SPEC_NUM=900

_fail_count=0
_case_name=""

fail() {
  echo "FAIL [${_case_name}]: $*" >&2
  _fail_count=$((_fail_count + 1))
}

# Starts a test case: a fresh case directory, the fake gitleaks first on PATH
begin_case() {
  _case_name=$1
  CASE_DIR=$(mktemp -d "$TEST_TMPDIR/case.XXXXXX")
  CASE_DIR=$(cd "$CASE_DIR" && pwd -P)
  fake_gitleaks
  export PATH="$CASE_DIR/gl:$BASE_PATH"
}

# The fake gitleaks:
#   gitleaks version            prints $GITLEAKS_FAKE_VERSION (default: the pin)
#   gitleaks dir ... PATH       logs its arguments to $CASE_DIR/gitleaks.log, copies the --config
#                               file to gitleaks-config.toml and lists the --gitleaks-ignore-path
#                               directory in gitleaks-ignore-dir.txt; writes a JSON report
#                               (--report-path) with one finding per file under PATH that contains
#                               FAKE-SECRET, laid out as gitleaks does (paths cleaned of "//");
#                               exits 1 if any. Like gitleaks, "Secret" is the found value
#                               (the first FAKE-SECRET... word of the file), or REDACTED with
#                               --redact. Three words stand for values that cannot be rules
#                               (specs/008-import-rule-drafts research.md R2): FAKE-SECRET-SHORT
#                               reports "ab", FAKE-SECRET-NEWLINE a value holding a newline,
#                               FAKE-SECRET-INREDACTED "DACT"
fake_gitleaks() {
  mkdir -p "$CASE_DIR/gl"
  : > "$CASE_DIR/gitleaks.log"
  cat > "$CASE_DIR/gl/gitleaks" <<FAKE
#!/usr/bin/env bash
case "\$1" in
  version) echo "\${GITLEAKS_FAKE_VERSION:-$GITLEAKS_PIN}"; exit 0 ;;
esac
printf '%s\n' "\$*" >> "$CASE_DIR/gitleaks.log"
report=""
prev=""
redact=0
for a in "\$@"; do
  [ "\$a" = "--redact" ] && redact=1
  [ "\$prev" = "--report-path" ] && report=\$a
  [ "\$prev" = "--config" ] && cp "\$a" "$CASE_DIR/gitleaks-config.toml"
  [ "\$prev" = "--gitleaks-ignore-path" ] && ls -A "\$a" > "$CASE_DIR/gitleaks-ignore-dir.txt"
  prev=\$a
  target=\$a
done
found=0
{
  echo "["
  sep=""
  while IFS= read -r f; do
    line=\$(grep -an FAKE-SECRET "\$f" | head -1 | cut -d: -f1)
    secret=\$(grep -ao 'FAKE-SECRET[A-Za-z0-9_-]*' "\$f" | head -1)
    case "\$secret" in
      FAKE-SECRET-SHORT) secret=ab ;;
      FAKE-SECRET-NEWLINE) secret='FAKE-SECRET-NEWLINE\\nnext' ;;
      FAKE-SECRET-INREDACTED) secret=DACT ;;
    esac
    [ "\$redact" = 0 ] || secret=REDACTED
    # Like gitleaks, the path is cleaned: "//" becomes "/"
    f=\$(printf '%s' "\$f" | sed 's|//*|/|g')
    printf '%s {\n  "RuleID": "fake-rule",\n  "StartLine": %s,\n  "Secret": "%s",\n  "File": "%s"\n }' "\$sep" "\$line" "\$secret" "\$f"
    sep=","
    found=1
  done < <(grep -rl FAKE-SECRET "\$target" 2>/dev/null | sort)
  echo "]"
} > "\${report:-/dev/null}"
[ "\$found" -eq 0 ] || { echo "leaks found" >&2; exit 1; }
FAKE
  chmod +x "$CASE_DIR/gl/gitleaks"
}

# Makes the SHA-1 source repository at $CASE_DIR/src and sets:
#   SRC        its path
#   SRC_OLD    the first commit (a.txt = "old")
#   SRC_NEW    the second commit, tagged v1.0, which has:
#     a.txt "new", bin/run.sh (executable), dir/nested/file.txt, link -> dir/nested/file.txt,
#     build.log (ignored by the target's .gitignore, tracked here), and a .gitattributes whose
#     export-ignore, export-subst and eol=crlf entries would change a copy made by git archive
#     or a checkout
# The working tree also holds an ignored file, an untracked file and an uncommitted change,
# none of which may be copied.
make_source() {
  SRC="$CASE_DIR/src"
  git init -q --object-format=sha1 "$SRC"
  echo old > "$SRC/a.txt"
  git -C "$SRC" add -A
  git -C "$SRC" commit -q -m first
  SRC_OLD=$(git -C "$SRC" rev-parse HEAD)

  echo new > "$SRC/a.txt"
  mkdir -p "$SRC/bin" "$SRC/dir/nested"
  printf '#!/bin/sh\necho run\n' > "$SRC/bin/run.sh"
  chmod +x "$SRC/bin/run.sh"
  echo nested > "$SRC/dir/nested/file.txt"
  ln -s dir/nested/file.txt "$SRC/link"
  echo 'log line' > "$SRC/build.log"
  printf 'export.txt export-ignore\nsubst.txt export-subst\ncrlf.txt text eol=crlf\n' > "$SRC/.gitattributes"
  echo 'dropped by git archive' > "$SRC/export.txt"
  echo 'commit $Format:%H$' > "$SRC/subst.txt"
  printf 'one\ntwo\n' > "$SRC/crlf.txt"
  printf 'ignored.txt\n' > "$SRC/.gitignore"
  git -C "$SRC" add -A
  git -C "$SRC" commit -q -m second
  git -C "$SRC" tag v1.0
  SRC_NEW=$(git -C "$SRC" rev-parse HEAD)

  echo ignored > "$SRC/ignored.txt"
  echo untracked > "$SRC/untracked.txt"
  echo uncommitted > "$SRC/a.txt"
}

# Commits files into the source: add_to_source PATH CONTENT [PATH CONTENT ...]
add_to_source() {
  while [ $# -gt 1 ]; do
    mkdir -p "$SRC/$(dirname "$1")"
    printf '%s\n' "$2" > "$SRC/$1"
    git -C "$SRC" add -f -- "$1"
    shift 2
  done
  git -C "$SRC" commit -q -m more
  SRC_NEW=$(git -C "$SRC" rev-parse HEAD)
}

# Makes the SHA-256 target repository at $CASE_DIR/target, on the import spec's branch for
# project $1 (default demo), with: projects/.gitkeep, a README with an empty list, a .mise.toml
# pinning gitleaks, a .bazelignore with a comment, and a .gitignore ignoring *.log. Sets TARGET
# and TARGET_BRANCH, and cds into the target.
make_target() {
  local name=${1:-demo}
  TARGET="$CASE_DIR/target"
  git init -q --object-format=sha256 "$TARGET"
  mkdir -p "$TARGET/projects"
  : > "$TARGET/projects/.gitkeep"
  printf '# Target\n\n<!-- not-yet-integrated:start -->\n<!-- not-yet-integrated:end -->\n\nEnd.\n' > "$TARGET/README.md"
  printf '[tools]\ngitleaks = "%s" # pinned\n' "$GITLEAKS_PIN" > "$TARGET/.mise.toml"
  printf '# ignored directories\n' > "$TARGET/.bazelignore"
  printf '*.log\n' > "$TARGET/.gitignore"
  git -C "$TARGET" add -A
  git -C "$TARGET" commit -q -m init
  TARGET_BRANCH="feature/$SPEC_NUM-$name-import"
  git -C "$TARGET" switch -q -c "$TARGET_BRANCH"
  mkdir -p "$TARGET/specs/$SPEC_NUM-$name-import"
  echo spec > "$TARGET/specs/$SPEC_NUM-$name-import/spec.md"
  git -C "$TARGET" add -A
  git -C "$TARGET" commit -q -m spec
  cd "$TARGET"
}

# Runs import.sh in the target with the given arguments (all passed through, --rules included);
# sets OUT (stdout), ERR (stderr), CODE. Stdin comes from $IMPORT_STDIN (default: empty).
run_import() {
  set +e
  OUT=$(printf '%s' "${IMPORT_STDIN:-}" | bash "$IMPORT_SH" "$@" 2> "$CASE_DIR/stderr")
  CODE=$?
  set -e
  ERR=$(cat "$CASE_DIR/stderr")
}

# Writes a rule file (specs/007-import-replacement/contracts/import-cli.md, "Rule file") outside
# the target: write_rules FILE LINE... Each LINE is written as given, so fields are separated with
# $'\t' by the caller; the file ends with a newline.
write_rules() {
  local file=$1
  shift
  mkdir -p "$(dirname "$file")"
  : > "$file"
  local l
  for l in "$@"; do printf '%s\n' "$l" >> "$file"; done
}

# A PATH holding the commands import.sh and git need, the fake gitleaks, and not perl
path_without_perl() {
  local dir="$CASE_DIR/noperl" cmd p
  mkdir -p "$dir"
  for cmd in bash sh git dirname basename cat sed grep awk tr sort mktemp rm cut head tail wc env \
    readlink ls mkdir printf mv cp chmod ln od date tar find rmdir; do
    p=$(command -v "$cmd" 2> /dev/null || true)
    case "$p" in /*) ln -sf "$p" "$dir/$cmd" ;; esac
  done
  # git runs helpers from its exec path, which stays reachable without PATH
  ln -sf "$CASE_DIR/gl/gitleaks" "$dir/gitleaks"
  echo "$dir"
}

# A fresh directory for draft rule files, outside the target; it does not exist yet: draft_dir
draft_dir() {
  printf '%s' "$(mktemp -d "$CASE_DIR/drafts.XXXXXX")/drafts"
}

# Fails unless FILE has the permission bits MODE (for example 600); GNU stat, as in CI
assert_mode() {
  local got
  got=$(stat -c %a "$1" 2> /dev/null || stat -f %Lp "$1" 2> /dev/null || echo missing)
  assert_eq "$got" "$2" "mode of $(basename "$1")"
}

# Fails if any of the given strings appears in what an import publishes or prints: the target's
# newest commit (message, paths and contents), the projects' ORIGIN records, the paths under
# projects/, and the stdout and stderr of the last run_import.
assert_no_leak() {
  local s where
  {
    git -C "$TARGET" -c core.quotePath=false log -1 -p --format=%B
    cat "$TARGET"/projects/*/ORIGIN 2> /dev/null || true
    (cd "$TARGET" && find projects)
    printf '%s\n%s\n' "$OUT" "$ERR"
  } > "$CASE_DIR/published" 2>&1
  for s in "$@"; do
    if grep -qF -- "$s" "$CASE_DIR/published"; then
      where=$(grep -nF -- "$s" "$CASE_DIR/published" | head -3)
      fail "rule string leaked ($s):
$where"
    fi
  done
}

# Snapshot of the target's state, for assert_target_unchanged
snapshot_target() {
  {
    git -C "$TARGET" rev-parse HEAD
    git -C "$TARGET" for-each-ref --format='%(refname) %(objectname)'
    git -C "$TARGET" status --porcelain --ignored
    ls -a "$TARGET/projects"
  } > "$CASE_DIR/snapshot"
}

assert_target_unchanged() {
  local now
  now=$({
    git -C "$TARGET" rev-parse HEAD
    git -C "$TARGET" for-each-ref --format='%(refname) %(objectname)'
    git -C "$TARGET" status --porcelain --ignored
    ls -a "$TARGET/projects"
  })
  [ "$now" = "$(cat "$CASE_DIR/snapshot")" ] || fail "${1:-target changed}:
before:
$(cat "$CASE_DIR/snapshot")
after:
$now"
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

# Rebuilds a commit's tree from git's objects (not archive or checkout) into $2
reconstruct() {
  local repo=$1 dir=$2 commit=$3 entry mode rest oid path
  mkdir -p "$dir"
  while IFS= read -r -d '' entry; do
    mode=${entry%% *}
    rest=${entry#* }
    rest=${rest#* }
    oid=${rest%%$'\t'*}
    path=${rest#*$'\t'}
    mkdir -p "$dir/$(dirname "$path")"
    case "$mode" in
      120000) ln -s "$(git -C "$repo" cat-file blob "$oid")" "$dir/$path" ;;
      *)
        git -C "$repo" cat-file blob "$oid" > "$dir/$path"
        [ "$mode" != 100755 ] || chmod +x "$dir/$path"
        ;;
    esac
  done < <(git -C "$repo" ls-tree -r -z --full-tree "$commit")
}

finish() {
  if [ "$_fail_count" -gt 0 ]; then
    echo "$_fail_count failure(s)" >&2
    exit 1
  fi
  echo "OK"
}
