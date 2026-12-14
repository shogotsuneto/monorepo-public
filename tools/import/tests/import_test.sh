#!/usr/bin/env bash
# Tests of tools/import/import.sh against specs/005-import-procedure/contracts/import-cli.md and
# contracts/origin-record.md. Each case builds a throwaway SHA-1 source and SHA-256 target
# (tests/lib.sh), runs the script, and checks the result. gitleaks is a fake.
. "${TEST_SRCDIR:?}/_main/tools/import/tests/lib.sh"

# The arguments of a normal private import of the newest source commit, as project "demo"
private_args() {
  echo "--source $SRC --commit $SRC_NEW --name demo --visibility private --reviewed"
}

# ---------------------------------------------------------------------------------------------
# User Story 1: copying
# ---------------------------------------------------------------------------------------------

begin_case "Byte-exact copy of the tracked files: content, modes, symlinks; attributes ignored"
make_source
make_target
run_import $(private_args)
assert_eq "$CODE" 0 "exit code ($ERR)"
reconstruct "$SRC" "$CASE_DIR/expected" "$SRC_NEW"
mkdir -p "$CASE_DIR/actual"
(cd "$TARGET/projects/demo" && tar -cf - --exclude ./ORIGIN .) | (cd "$CASE_DIR/actual" && tar -xf -)
diff -r --no-dereference "$CASE_DIR/expected" "$CASE_DIR/actual" > "$CASE_DIR/diff" 2>&1 || fail "copy differs: $(cat "$CASE_DIR/diff")"
[ -x "$TARGET/projects/demo/bin/run.sh" ] || fail "executable bit lost"
[ -L "$TARGET/projects/demo/link" ] || fail "symlink not kept"
assert_eq "$(readlink "$TARGET/projects/demo/link")" "dir/nested/file.txt" "symlink target"
assert_eq "$(cat "$TARGET/projects/demo/subst.txt")" 'commit $Format:%H$' "export-subst applied"
[ -f "$TARGET/projects/demo/export.txt" ] || fail "export-ignore applied"
assert_eq "$(od -c < "$TARGET/projects/demo/crlf.txt" | grep -c '\\r' || true)" "0" "eol conversion applied"
# Tracked in the source although the target's .gitignore ignores *.log: still committed
git -C "$TARGET" ls-files --error-unmatch projects/demo/build.log > /dev/null 2>&1 || fail "build.log not committed"

begin_case "Nothing but the commit's tracked files: no ignored, untracked or uncommitted files"
make_source
make_target
run_import $(private_args)
assert_eq "$CODE" 0 "exit code ($ERR)"
[ ! -e "$TARGET/projects/demo/ignored.txt" ] || fail "ignored file copied"
[ ! -e "$TARGET/projects/demo/untracked.txt" ] || fail "untracked file copied"
assert_eq "$(cat "$TARGET/projects/demo/a.txt")" "new" "uncommitted change copied"

begin_case "The chosen commit, not the branch tip"
make_source
make_target
run_import --source "$SRC" --commit "$SRC_OLD" --name demo --visibility private --reviewed
assert_eq "$CODE" 0 "exit code ($ERR)"
assert_eq "$(cat "$TARGET/projects/demo/a.txt")" "old" "file version"
[ ! -e "$TARGET/projects/demo/bin" ] || fail "files of a later commit copied"

begin_case "One commit on the import branch, parent the old HEAD; no source tags or refs"
make_source
make_target
before=$(git rev-parse HEAD)
refs_before=$(git for-each-ref --format='%(refname)')
run_import $(private_args)
assert_eq "$CODE" 0 "exit code ($ERR)"
assert_eq "$(git rev-parse HEAD~1)" "$before" "parent"
assert_eq "$(git symbolic-ref --short HEAD)" "$TARGET_BRANCH" "branch"
assert_eq "$(git for-each-ref --format='%(refname)')" "$refs_before" "refs"
assert_eq "$OUT" "$(git rev-parse HEAD)" "stdout is the new commit"
[ -z "$(git tag -l)" ] || fail "tags brought over"

begin_case "The commit message names the source and the full commit ID (public, file:// URL)"
make_source
make_target
run_import --source "file://$SRC" --commit "$SRC_NEW" --name demo --visibility public --reviewed
assert_eq "$CODE" 0 "exit code ($ERR)"
msg=$(git log -1 --format=%B)
assert_contains "$msg" "Import demo from file://$SRC at ${SRC_NEW:0:12}" "subject"
assert_contains "$msg" "Source: file://$SRC" "Source trailer"
assert_contains "$msg" "Source-Commit: $SRC_NEW" "Source-Commit trailer"

begin_case "A SHA-1 source into a SHA-256 target: the 40-digit ID is recorded as given"
make_source
make_target
run_import --source "$SRC" --commit v1.0 --name demo --visibility private --reviewed
assert_eq "$CODE" 0 "exit code ($ERR)"
assert_eq "${#SRC_NEW}" 40 "source is SHA-1"
assert_eq "$(git rev-parse --show-object-format)" sha256 "target is SHA-256"
assert_contains "$(git log -1 --format=%B)" "Source-Commit: $SRC_NEW" "tag resolved to the full ID"

# Refusals: each leaves the target unchanged ------------------------------------------------------

refuse_case() {
  # refuse_case WANT_CODE WANT_TEXT ARGS...: runs the import, expects the code and text on stderr,
  # and an unchanged target
  local want_code=$1 want_text=$2
  shift 2
  snapshot_target
  run_import "$@"
  assert_eq "$CODE" "$want_code" "exit code ($ERR)"
  assert_contains "$ERR" "$want_text" "message"
  assert_target_unchanged
}

for bad in Foo a/b .. -x a--b x- ""; do
  begin_case "Invalid name '$bad' is refused"
  make_source
  make_target
  refuse_case 2 "name" --source "$SRC" --commit "$SRC_NEW" --name "$bad" --visibility private --reviewed
done

begin_case "An existing projects/<name> is refused"
make_source
make_target
mkdir -p projects/demo
refuse_case 1 "already exists" $(private_args)

begin_case "An existing tag prefix <name>/ is refused"
make_source
make_target
git tag demo/v1.0.0
refuse_case 1 "tag" $(private_args)

begin_case "A branch other than the import spec's is refused"
make_source
make_target
git switch -q -c feature/901-other
refuse_case 1 "branch" $(private_args)

begin_case "A missing spec directory is refused"
make_source
make_target
git rm -q -r "specs/$SPEC_NUM-demo-import"
git commit -q -m "drop spec"
refuse_case 1 "spec" $(private_args)

begin_case "Uncommitted changes to a tracked file are refused"
make_source
make_target
echo changed >> README.md
refuse_case 1 "uncommitted" $(private_args)

begin_case "Staged changes are refused"
make_source
make_target
echo new > staged.txt
git add staged.txt
refuse_case 1 "uncommitted" $(private_args)

begin_case "Not at the root of the checkout is refused"
make_source
make_target
mkdir -p sub
snapshot_target
(cd sub && run_import $(private_args) && echo "$CODE" > "$CASE_DIR/code")
assert_eq "$(cat "$CASE_DIR/code")" 1 "exit code"
assert_target_unchanged

begin_case "An unknown commit is refused"
make_source
make_target
refuse_case 1 "commit" --source "$SRC" --commit no-such-rev --name demo --visibility private --reviewed

begin_case "A submodule at the commit is refused, listed"
make_source
sub="$CASE_DIR/sub"
git init -q --object-format=sha1 "$sub"
git -C "$sub" commit -q --allow-empty -m sub
git -C "$SRC" -c protocol.file.allow=always submodule --quiet add "$sub" vendored
git -C "$SRC" commit -q -m "add submodule"
SRC_NEW=$(git -C "$SRC" rev-parse HEAD)
make_target
refuse_case 1 "vendored" $(private_args)
assert_contains "$ERR" "submodule"

begin_case "A Git LFS pointer at the commit is refused, listed"
make_source
add_to_source assets/big.bin "version https://git-lfs.github.com/spec/v1
oid sha256:0000000000000000000000000000000000000000000000000000000000000000
size 12345"
make_target
refuse_case 1 "assets/big.bin" $(private_args)
assert_contains "$ERR" "LFS"

begin_case "A symlink to an absolute path is refused"
make_source
ln -s /etc/passwd "$SRC/abs"
git -C "$SRC" add abs && git -C "$SRC" commit -q -m abs
SRC_NEW=$(git -C "$SRC" rev-parse HEAD)
make_target
refuse_case 1 "abs" $(private_args)

begin_case "A symlink that leaves the project with .. is refused"
make_source
mkdir -p "$SRC/d"
ln -s ../../outside "$SRC/d/up"
git -C "$SRC" add d/up && git -C "$SRC" commit -q -m up
SRC_NEW=$(git -C "$SRC" rev-parse HEAD)
make_target
refuse_case 1 "d/up" $(private_args)

begin_case "A symlink with .. that stays inside the project is copied"
make_source
mkdir -p "$SRC/d"
ln -s ../dir/nested/file.txt "$SRC/d/ok"
git -C "$SRC" add d/ok && git -C "$SRC" commit -q -m ok
SRC_NEW=$(git -C "$SRC" rev-parse HEAD)
make_target
run_import $(private_args)
assert_eq "$CODE" 0 "exit code ($ERR)"
[ -L "$TARGET/projects/demo/d/ok" ] || fail "symlink not copied"

begin_case "A top-level ORIGIN in the source is refused (it would be overwritten)"
make_source
add_to_source ORIGIN "something"
make_target
refuse_case 1 "ORIGIN" $(private_args)

begin_case "A public source given as a bare path is refused"
make_source
make_target
refuse_case 1 "URL" --source "$SRC" --commit "$SRC_NEW" --name demo --visibility public --reviewed

begin_case "--visibility private with --history reachable is refused"
make_source
make_target
refuse_case 2 "reachable" $(private_args) --history reachable

begin_case "Missing options are a usage error"
make_source
make_target
refuse_case 2 "usage" --source "$SRC" --name demo

begin_case "Missing gitleaks is refused"
make_source
make_target
mkdir -p "$CASE_DIR/nogl"
for cmd in bash sh git dirname basename cat sed grep awk tr sort mktemp rm cut head tail wc env \
  readlink ls mkdir printf mv cp chmod ln od date tar find rmdir; do
  path=$(command -v "$cmd" 2>/dev/null || true)
  case "$path" in /*) ln -sf "$path" "$CASE_DIR/nogl/$cmd" ;; esac
done
PATH="$CASE_DIR/nogl" refuse_case 1 "gitleaks" $(private_args)

begin_case "The wrong gitleaks version is refused"
make_source
make_target
GITLEAKS_FAKE_VERSION=8.0.0 refuse_case 1 "gitleaks" $(private_args)

begin_case "A failure while writing restores the target"
make_source
make_target
# A pre-commit hook that fails: the commit fails after the files were moved in and staged
printf '#!/bin/sh\necho hook refuses >&2\nexit 1\n' > .git/hooks/pre-commit
chmod +x .git/hooks/pre-commit
refuse_case 1 "hook refuses" $(private_args)
[ ! -e projects/demo ] || fail "projects/demo left behind"

begin_case "An interrupt while writing restores the target"
make_source
make_target
real_git=$(command -v git)
mkdir -p "$CASE_DIR/intr"
cat > "$CASE_DIR/intr/git" <<FAKE
#!/usr/bin/env bash
if [ "\$1" = add ]; then kill -INT \$PPID; sleep 1; fi
exec "$real_git" "\$@"
FAKE
chmod +x "$CASE_DIR/intr/git"
snapshot_target
PATH="$CASE_DIR/intr:$PATH" run_import $(private_args)
[ "$CODE" -ne 0 ] || fail "interrupted run exited 0"
assert_target_unchanged
[ ! -e projects/demo ] || fail "projects/demo left behind"

finish
