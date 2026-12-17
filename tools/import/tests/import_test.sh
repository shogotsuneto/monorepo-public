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

# Left-out entries (specs/007-import-replacement: these were refusals in 005). Checks that the
# import succeeded without PATH in the copy, that the summary lists it with REASON under
# "Left out", and that ORIGIN records it: assert_left_out PATH REASON
assert_left_out() {
  assert_eq "$CODE" 0 "exit code ($ERR)"
  { [ ! -e "$TARGET/projects/demo/$1" ] && [ ! -L "$TARGET/projects/demo/$1" ]; } || fail "$1 copied"
  assert_contains "$ERR" "Left out (not copied):" "Left out block"
  assert_contains "$ERR" "  $1  ($2)" "Left out entry"
  grep -qxF -- "excluded: $1" "$TARGET/projects/demo/ORIGIN" || fail "ORIGIN lacks 'excluded: $1': $(cat "$TARGET/projects/demo/ORIGIN")"
  bash "$CHECK_PROJECTS_SH" "$TARGET" > "$CASE_DIR/check" 2>&1 || fail "check_projects fails: $(cat "$CASE_DIR/check")"
}

# Adds a submodule at PATH to the source and commits it
add_submodule() {
  local sub="$CASE_DIR/sub"
  git init -q --object-format=sha1 "$sub"
  git -C "$sub" commit -q --allow-empty -m sub
  git -C "$SRC" -c protocol.file.allow=always submodule --quiet add "$sub" "$1"
  git -C "$SRC" commit -q -m "add submodule"
  SRC_NEW=$(git -C "$SRC" rev-parse HEAD)
}

begin_case "A submodule at the commit is left out, listed and recorded"
make_source
add_submodule vendored
make_target
run_import $(private_args)
assert_left_out vendored "submodule"
assert_contains "$(git log -1 --format=%B)" "0 file(s) replaced, 0 renamed, 1 excluded" "message"

begin_case "A Git LFS pointer at the commit is left out, listed and recorded"
make_source
add_to_source assets/big.bin "version https://git-lfs.github.com/spec/v1
oid sha256:0000000000000000000000000000000000000000000000000000000000000000
size 12345"
make_target
run_import $(private_args)
assert_left_out assets/big.bin "Git LFS pointer"

begin_case "A symlink to an absolute path is left out"
make_source
ln -s /etc/passwd "$SRC/abs"
git -C "$SRC" add abs && git -C "$SRC" commit -q -m abs
SRC_NEW=$(git -C "$SRC" rev-parse HEAD)
make_target
run_import $(private_args)
assert_left_out abs "symlink pointing outside the project"

begin_case "A symlink that leaves the project with .. is left out"
make_source
mkdir -p "$SRC/d"
ln -s ../../outside "$SRC/d/up"
git -C "$SRC" add d/up && git -C "$SRC" commit -q -m up
SRC_NEW=$(git -C "$SRC" rev-parse HEAD)
make_target
run_import $(private_args)
assert_left_out d/up "symlink pointing outside the project"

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

begin_case "A top-level ORIGIN in the source is left out and recorded under a free name"
make_source
add_to_source ORIGIN "something" sub/ORIGIN "kept"
make_target
run_import $(private_args)
assert_eq "$CODE" 0 "exit code ($ERR)"
assert_contains "$ERR" "  ORIGIN~2  (top-level ORIGIN, which the origin record would overwrite)" "Left out entry"
grep -qxF "excluded: ORIGIN~2" projects/demo/ORIGIN || fail "ORIGIN record: $(cat projects/demo/ORIGIN)"
assert_eq "$(cat projects/demo/sub/ORIGIN)" "kept" "a nested ORIGIN is copied"
assert_not_contains "$(cat projects/demo/ORIGIN)" "something" "the source's ORIGIN"
bash "$CHECK_PROJECTS_SH" "$TARGET" > "$CASE_DIR/check" 2>&1 || fail "check_projects fails: $(cat "$CASE_DIR/check")"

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

# ---------------------------------------------------------------------------------------------
# User Story 2: scan and review
# ---------------------------------------------------------------------------------------------

begin_case "A finding stops the import: file and rule printed, secret not printed, target unchanged"
make_source
add_to_source config/settings.ini "key = FAKE-SECRET-1234"
make_target
refuse_case 1 "config/settings.ini" $(private_args)
assert_contains "$ERR" "fake-rule" "rule"
assert_contains "$ERR" "Draft rules with --draft-rules <dir>, or replace or exclude them with --rules." "points to the draft mode"
assert_not_contains "$ERR" "FAKE-SECRET" "secret printed"
assert_not_contains "$OUT" "FAKE-SECRET" "secret printed on stdout"

begin_case "A secret only in an earlier source commit does not stop the import"
make_source
add_to_source old-secret.txt "FAKE-SECRET-old"
git -C "$SRC" rm -q old-secret.txt
git -C "$SRC" commit -q -m "remove secret"
SRC_NEW=$(git -C "$SRC" rev-parse HEAD)
make_target
run_import $(private_args)
assert_eq "$CODE" 0 "exit code ($ERR)"

begin_case "gitleaks runs with the hardened flags and a config holding only the defaults"
make_source
make_target
run_import $(private_args)
assert_eq "$CODE" 0 "exit code ($ERR)"
log=$(cat "$CASE_DIR/gitleaks.log")
for flag in "dir " --config --gitleaks-ignore-path --ignore-gitleaks-allow "--max-archive-depth 8" \
  --redact "--report-format json" --report-path; do
  assert_contains "$log" "$flag" "gitleaks flag"
done
assert_eq "$(grep -v '^[[:space:]]*#' "$CASE_DIR/gitleaks-config.toml" | grep -v '^[[:space:]]*$')" \
  "$(printf '[extend]\nuseDefault = true')" "config"
assert_eq "$(cat "$CASE_DIR/gitleaks-ignore-dir.txt")" "" "ignore directory is empty"

begin_case "The source's .gitleaks.toml and .gitleaksignore do not hide a finding"
make_source
add_to_source .gitleaks.toml "[allowlist]
paths = ['.*']" .gitleaksignore "leak.txt:fake-rule:1" leak.txt "FAKE-SECRET-x gitleaks:allow"
make_target
refuse_case 1 "leak.txt" $(private_args)
assert_not_contains "$(cat "$CASE_DIR/gitleaks.log")" "stage/.gitleaks.toml" "source config used"

begin_case "The review list shows sizes and markers"
make_source
printf 'a\000b' > "$SRC/blob.bin"
head -c 1100000 < <(yes a) > "$SRC/big.txt" || true
git -C "$SRC" add blob.bin big.txt
add_to_source .env "X=1" data/users.csv "a,b" .github/workflows/ci.yml "on: push" \
  AGENTS.md "rules" .claude/settings.json "{}" keys/server.pem "pem"
make_target
run_import $(private_args)
assert_eq "$CODE" 0 "exit code ($ERR)"
line() { printf '%s\n' "$ERR" | grep -E "[[:space:]]$1([[:space:]]|$)" | head -1; }
assert_contains "$(line blob.bin)" "binary" "binary marker"
assert_contains "$(line big.txt)" "large" "large marker"
assert_contains "$(line big.txt)" "1100000" "size"
assert_contains "$(line .env)" "credentials?" "credentials marker"
assert_contains "$(line keys/server.pem)" "credentials?" "credentials marker"
assert_contains "$(line data/users.csv)" "personal-data?" "personal-data marker"
assert_contains "$(line .github/workflows/ci.yml)" "inert-here" "inert marker"
assert_contains "$(line AGENTS.md)" "agent-instructions" "agent marker"
assert_contains "$(line .claude/settings.json)" "agent-instructions" "agent marker"
assert_not_contains "$(line a.txt)" "[" "no marker on a plain file"

begin_case "Missing README and LICENSE are warned about; the licence warning names the root MIT licence"
make_source
make_target
run_import $(private_args)
assert_eq "$CODE" 0 "exit code ($ERR)"
assert_contains "$ERR" "no README" "README warning"
assert_contains "$ERR" "no LICENSE" "LICENSE warning"
assert_contains "$ERR" "MIT" "MIT"

begin_case "With README and LICENSE, no warning"
make_source
add_to_source README.md "readme" LICENSE "licence"
make_target
run_import $(private_args)
assert_eq "$CODE" 0 "exit code ($ERR)"
assert_not_contains "$ERR" "no README" "README warning"
assert_not_contains "$ERR" "no LICENSE" "LICENSE warning"

begin_case "Answering yes at the prompt imports"
make_source
make_target
IMPORT_STDIN=$'yes\n' run_import --source "$SRC" --commit "$SRC_NEW" --name demo --visibility private
assert_eq "$CODE" 0 "exit code ($ERR)"
assert_contains "$ERR" "spec" "the prompt mentions the approved spec"

begin_case "Declining at the prompt leaves the target unchanged"
make_source
make_target
IMPORT_STDIN=$'no\n' refuse_case 1 "declined" --source "$SRC" --commit "$SRC_NEW" --name demo --visibility private

begin_case "No answer and no --reviewed is refused"
make_source
make_target
IMPORT_STDIN="" refuse_case 1 "no answer" --source "$SRC" --commit "$SRC_NEW" --name demo --visibility private

# ---------------------------------------------------------------------------------------------
# User Story 3: the origin record
# ---------------------------------------------------------------------------------------------

begin_case "Public source: ORIGIN holds the URL, the full ID, today's UTC date and 'archived'"
make_source
make_target
run_import --source "file://$SRC" --commit "$SRC_NEW" --name demo --visibility public --reviewed
assert_eq "$CODE" 0 "exit code ($ERR)"
rec=$(cat "$TARGET/projects/demo/ORIGIN")
assert_contains "$rec" "source: file://$SRC" "source"
assert_contains "$rec" "commit: $SRC_NEW" "commit"
assert_contains "$rec" "imported: $(TZ=UTC git log -1 --date=format-local:%Y-%m-%d --format=%cd)" "UTC date of the commit"
assert_contains "$rec" "history: in the source repository, archived" "history"
assert_eq "$(TZ=UTC git log -1 --date=format-local:%Y-%m-%d --format=%cd)" "$(date -u +%Y-%m-%d)" "UTC date"
bash "$CHECK_PROJECTS_SH" "$TARGET" > /dev/null 2>&1 || fail "check_projects fails on the result"

begin_case "Private source: neither ORIGIN nor the message names the location, host, owner or name"
make_source
priv_root="$CASE_DIR/hostname.example/secret-owner"
mkdir -p "$priv_root"
mv "$SRC" "$priv_root/hidden-repo"
SRC="$priv_root/hidden-repo"
make_target
run_import --source "$SRC" --commit "$SRC_NEW" --name demo --visibility private --reviewed
assert_eq "$CODE" 0 "exit code ($ERR)"
rec=$(cat "$TARGET/projects/demo/ORIGIN")
msg=$(git log -1 --format=%B)
assert_contains "$rec" "source: not recorded: private source" "source"
assert_contains "$rec" "history: not readable here" "history"
assert_contains "$msg" "not recorded: private source" "message"
assert_contains "$msg" "$SRC_NEW" "message commit"
for token in "$SRC" hidden-repo; do
  assert_not_contains "$rec" "$token" "ORIGIN names the source"
  assert_not_contains "$msg" "$token" "message names the source"
done

begin_case "Private source given as a URL: host, owner and repository name stay out"
make_source
make_target
url="file://$SRC"
run_import --source "$url" --commit "$SRC_NEW" --name demo --visibility private --reviewed
assert_eq "$CODE" 0 "exit code ($ERR)"
assert_not_contains "$(cat "$TARGET/projects/demo/ORIGIN")" "$url" "ORIGIN names the URL"
assert_not_contains "$(git log -1 --format=%B)" "$url" "message names the URL"

begin_case "Private source: copied files that name it are marked names-source"
make_source
add_to_source docs/links.md "see https://git.example.com/secret-owner/hidden-repo" plain.md "nothing"
mkdir -p "$CASE_DIR/hostname.example/secret-owner"
mv "$SRC" "$CASE_DIR/hostname.example/secret-owner/hidden-repo"
SRC="$CASE_DIR/hostname.example/secret-owner/hidden-repo"
make_target
run_import --source "$SRC" --commit "$SRC_NEW" --name demo --visibility private --reviewed
assert_eq "$CODE" 0 "exit code ($ERR)"
line() { printf '%s\n' "$ERR" | grep -E "[[:space:]]$1([[:space:]]|$)" | head -1; }
assert_contains "$(line docs/links.md)" "names-source" "marker"
assert_not_contains "$(line plain.md)" "names-source" "no marker"

begin_case "Public source with --history not-reachable is recorded as not readable here"
make_source
make_target
run_import --source "file://$SRC" --commit "$SRC_NEW" --name demo --visibility public \
  --history not-reachable --reviewed
assert_eq "$CODE" 0 "exit code ($ERR)"
assert_contains "$(cat "$TARGET/projects/demo/ORIGIN")" "history: not readable here" "history"
assert_contains "$(git log -1 --format=%B)" "not readable here" "message"

# ---------------------------------------------------------------------------------------------
# User Story 4: the not-yet-integrated mark
# ---------------------------------------------------------------------------------------------

begin_case "The import marks the project in .bazelignore and lists it in the README"
make_source
make_target
run_import $(private_args)
assert_eq "$CODE" 0 "exit code ($ERR)"
grep -qxF "projects/demo" .bazelignore || fail ".bazelignore lacks projects/demo"
imported=$(sed -n 's/^imported: //p' projects/demo/ORIGIN)
grep -qxF -- "- \`projects/demo/\`: imported $imported" README.md || fail "README entry missing: $(cat README.md)"
bash "$CHECK_PROJECTS_SH" "$TARGET" > "$CASE_DIR/check" 2>&1 || fail "check_projects fails: $(cat "$CASE_DIR/check")"
changed=$(git diff --name-only HEAD~1 HEAD | grep -v '^projects/demo/' | sort | tr '\n' ' ')
assert_eq "$changed" ".bazelignore README.md " "paths changed outside the project"

begin_case "A second import keeps the README list sorted"
make_source
make_target zed
run_import --source "$SRC" --commit "$SRC_NEW" --name zed --visibility private --reviewed
assert_eq "$CODE" 0 "exit code ($ERR)"
git switch -q -c "feature/$((SPEC_NUM + 1))-app-import"
mkdir -p "specs/$((SPEC_NUM + 1))-app-import" && echo spec > "specs/$((SPEC_NUM + 1))-app-import/spec.md"
git add -A && git commit -q -m spec2
run_import --source "$SRC" --commit "$SRC_NEW" --name app --visibility private --reviewed
assert_eq "$CODE" 0 "exit code ($ERR)"
entries=$(sed -n '/not-yet-integrated:start/,/not-yet-integrated:end/p' README.md | grep '^- ' | cut -d'`' -f2 | tr '\n' ' ')
assert_eq "$entries" "projects/app/ projects/zed/ " "sorted"
bash "$CHECK_PROJECTS_SH" "$TARGET" > "$CASE_DIR/check" 2>&1 || fail "check_projects fails: $(cat "$CASE_DIR/check")"

begin_case "A README without the list markers fails the import and restores the target"
make_source
make_target
sed -i.bak '/not-yet-integrated/d' README.md && rm README.md.bak
git commit -q -am "drop markers"
refuse_case 1 "README" $(private_args)
[ ! -e projects/demo ] || fail "projects/demo left behind"

# =============================================================================================
# Import-side rules (specs/007-import-replacement/contracts/import-cli.md)
# =============================================================================================

T=$'\t'
RULES="$CASE_DIR/rules.tsv" # reset per case below


# --- Phase 2: the rule file --------------------------------------------------------------------

begin_case "Rules: a missing rule file is refused"
make_source
make_target
refuse_case 1 "rule file" $(private_args) --rules "$CASE_DIR/no-such-rules.tsv"

begin_case "Rules: a symlinked rule file is refused"
make_source
make_target
write_rules "$CASE_DIR/real-rules.tsv" "exclude${T}a.txt"
ln -s "$CASE_DIR/real-rules.tsv" "$CASE_DIR/rules.tsv"
refuse_case 1 "symlink" $(private_args) --rules "$CASE_DIR/rules.tsv"

begin_case "Rules: a rule file inside the target's work tree is refused"
make_source
make_target
mkdir -p "$TARGET/local"
write_rules "$TARGET/local/rules.tsv" "exclude${T}a.txt"
refuse_case 1 "inside" $(private_args) --rules "$TARGET/local/rules.tsv"

begin_case "Rules: a line with a wrong keyword or field count is refused by line number"
make_source
make_target
write_rules "$CASE_DIR/rules.tsv" "# fine" "substitute${T}hidden-text${T}x"
refuse_case 1 "rules.tsv line 2" $(private_args) --rules "$CASE_DIR/rules.tsv"
assert_not_contains "$ERR" "hidden-text" "the line's content printed"
write_rules "$CASE_DIR/rules.tsv" "" "# fine" "replace${T}only-two-fields"
refuse_case 1 "rules.tsv line 3" $(private_args) --rules "$CASE_DIR/rules.tsv"
assert_not_contains "$ERR" "only-two-fields" "the line's content printed"
write_rules "$CASE_DIR/rules.tsv" "exclude${T}a.txt${T}extra-field"
refuse_case 1 "rules.tsv line 1" $(private_args) --rules "$CASE_DIR/rules.tsv"
write_rules "$CASE_DIR/rules.tsv" "exclude${T}"
refuse_case 1 "rules.tsv line 1" $(private_args) --rules "$CASE_DIR/rules.tsv"

begin_case "Rules: comments and empty lines are ignored; a file without rules changes nothing"
make_source
make_target
write_rules "$CASE_DIR/rules.tsv" "# only a comment" "" "   # indented comment"
run_import $(private_args) --rules "$CASE_DIR/rules.tsv"
assert_eq "$CODE" 0 "exit code ($ERR)"
assert_not_contains "$(cat "$TARGET/projects/demo/ORIGIN")" "replaced:" "record"
assert_not_contains "$(git log -1 --format=%B)" "differs" "message"

begin_case "Rules: a replace rule without perl on PATH is refused"
make_source
make_target
write_rules "$CASE_DIR/rules.tsv" "replace${T}new${T}NEW"
noperl=$(path_without_perl)
PATH="$noperl" refuse_case 1 "perl" $(private_args) --rules "$CASE_DIR/rules.tsv"

# --- specs/008-import-rule-drafts: several rule files, rules named "<file> line N" --------------

begin_case "Several rule files: applied in the order given, a later file acting on an earlier result"
make_source
add_to_source order.txt "alpha-one" other.txt "delta-four"
make_target
write_rules "$CASE_DIR/first/secrets.tsv" "replace${T}alpha-one${T}beta-two"
write_rules "$CASE_DIR/second/rules.tsv" "# c" "replace${T}beta-two${T}gamma-3" "replace${T}delta-four${T}epsilon-5"
run_import $(private_args) --rules "$CASE_DIR/first/secrets.tsv" --rules "$CASE_DIR/second/rules.tsv"
assert_eq "$CODE" 0 "exit code ($ERR)"
assert_eq "$(cat projects/demo/order.txt)" "gamma-3" "order across files"
assert_eq "$(cat projects/demo/other.txt)" "epsilon-5" "second file applied"
assert_contains "$ERR" "import: applying 3 rule(s)" "rules announced"
assert_no_leak alpha-one beta-two delta-four

begin_case "Several rule files: a rule or a line in the second file is named by its file name"
make_source
add_to_source x.txt "present-text"
make_target
write_rules "$CASE_DIR/a/secrets.tsv" "replace${T}present-text${T}p-text"
write_rules "$CASE_DIR/b/rules.tsv" "# c" "replace${T}absent-text${T}a-text"
refuse_case 1 "rules.tsv line 2 matches nothing" $(private_args) \
  --rules "$CASE_DIR/a/secrets.tsv" --rules "$CASE_DIR/b/rules.tsv"
write_rules "$CASE_DIR/b/rules.tsv" "# c" "" "substitute${T}hidden-text${T}x"
refuse_case 1 "rules.tsv line 3: expected" $(private_args) \
  --rules "$CASE_DIR/a/secrets.tsv" --rules "$CASE_DIR/b/rules.tsv"
assert_no_leak present-text absent-text hidden-text

begin_case "Several rule files: the same file twice, or two files with the same name, are refused"
make_source
add_to_source x.txt "present-text"
make_target
write_rules "$CASE_DIR/a/rules.tsv" "replace${T}present-text${T}p-text"
write_rules "$CASE_DIR/b/rules.tsv" "exclude${T}a.txt"
refuse_case 1 "two rule files are named rules.tsv" $(private_args) \
  --rules "$CASE_DIR/a/rules.tsv" --rules "$CASE_DIR/a/rules.tsv"
refuse_case 1 "two rule files are named rules.tsv" $(private_args) \
  --rules "$CASE_DIR/a/rules.tsv" --rules "$CASE_DIR/b/rules.tsv"
assert_no_leak present-text

begin_case "Several rule files: a string a later file reintroduces is refused"
make_source
add_to_source re.txt "foo-bar baz"
make_target
write_rules "$CASE_DIR/a/one.tsv" "replace${T}foo-bar${T}baz-qux"
write_rules "$CASE_DIR/b/two.tsv" "replace${T}baz${T}foo-bar"
refuse_case 1 "one.tsv line 1" $(private_args) --rules "$CASE_DIR/a/one.tsv" --rules "$CASE_DIR/b/two.tsv"
assert_no_leak foo-bar

begin_case "Several rule files: a rule matching only inside a file an exclude rule leaves out is accepted"
make_source
add_to_source keep.txt "kept" creds/credentials.json "token FAKE-SECRET-xyz789" "hidden-dir/x.txt" "plain"
make_target
write_rules "$CASE_DIR/a/secrets.tsv" "replace${T}FAKE-SECRET-xyz789${T}REDACTED" "replace${T}hidden-dir${T}public-dir"
write_rules "$CASE_DIR/b/rules.tsv" "exclude${T}creds/credentials.json" "exclude${T}hidden-dir/x.txt"
run_import $(private_args) --rules "$CASE_DIR/a/secrets.tsv" --rules "$CASE_DIR/b/rules.tsv"
assert_eq "$CODE" 0 "exit code ($ERR)"
assert_eq "$(grep -E '^(replaced|renamed|excluded): ' projects/demo/ORIGIN)" "excluded: creds/credentials.json
excluded: public-dir/x.txt" "recorded as excluded only"
assert_no_leak FAKE-SECRET-xyz789 hidden-dir

begin_case "Several rule files: a rule matching nowhere, left-out files included, is still refused"
make_source
add_to_source creds/credentials.json "token FAKE-SECRET-xyz789"
make_target
write_rules "$CASE_DIR/a/secrets.tsv" "replace${T}absent-text${T}REDACTED"
write_rules "$CASE_DIR/b/rules.tsv" "exclude${T}creds/credentials.json"
refuse_case 1 "secrets.tsv line 1 matches nothing" $(private_args) \
  --rules "$CASE_DIR/a/secrets.tsv" --rules "$CASE_DIR/b/rules.tsv"
assert_no_leak absent-text FAKE-SECRET-xyz789

# --- User Story 1: replace a review concern in the copy -----------------------------------------

# Commits exact bytes into the source: put_in_source PATH PRINTF-FORMAT [ARGS...]
put_in_source() {
  local path=$1
  shift
  mkdir -p "$SRC/$(dirname "$path")"
  # shellcheck disable=SC2059
  printf "$@" > "$SRC/$path"
  git -C "$SRC" add -f -- "$path"
  git -C "$SRC" commit -q -m "put $path"
  SRC_NEW=$(git -C "$SRC" rev-parse HEAD)
}

# The line of the review list for a path
listed() { printf '%s\n' "$ERR" | grep -E "^ *[0-9]+  $1( |$)" | head -1; }

LOC="git.example.com/secret-owner/hidden-repo"

begin_case "Replace: every occurrence in two text files, bytes kept; listed, recorded, in the message"
make_source
put_in_source README.md 'badge https://%s/badge.svg\r\nclone https://%s\r\n' "$LOC" "$LOC"
put_in_source Cargo.toml 'repository = "https://%s"' "$LOC"
make_target
write_rules "$CASE_DIR/rules.tsv" "# the private location" "replace${T}${LOC}${T}example.invalid/project"
run_import $(private_args) --rules "$CASE_DIR/rules.tsv"
assert_eq "$CODE" 0 "exit code ($ERR)"
assert_eq "$(od -c < projects/demo/README.md)" \
  "$(printf 'badge https://example.invalid/project/badge.svg\r\nclone https://example.invalid/project\r\n' | od -c)" "README bytes"
assert_eq "$(od -c < projects/demo/Cargo.toml)" \
  "$(printf 'repository = "https://example.invalid/project"' | od -c)" "Cargo.toml bytes (no final newline)"
assert_contains "$(listed README.md)" "[replaced 2]" "README marker"
assert_contains "$(listed Cargo.toml)" "[replaced 1]" "Cargo.toml marker"
assert_contains "$ERR" "import: applying 1 rule(s)" "rules announced"
assert_contains "$ERR" "Differences from the source commit: 2 replaced, 0 renamed, 0 excluded; listed in ORIGIN." "summary"
imported=$(TZ=UTC git log -1 --date=format-local:%Y-%m-%d --format=%cd)
assert_eq "$(cat projects/demo/ORIGIN)" "# Where this project came from. Written by tools/import/import.sh (specs/005-import-procedure).
source: not recorded: private source
commit: $SRC_NEW
imported: $imported
history: not readable here
replaced: Cargo.toml
replaced: README.md" "the whole ORIGIN"
assert_contains "$(git log -1 --format=%B)" \
  "The copy differs from that commit: 2 file(s) replaced, 0 renamed, 0 excluded, listed in ORIGIN." "message"
bash "$CHECK_PROJECTS_SH" "$TARGET" > "$CASE_DIR/check" 2>&1 || fail "check_projects fails: $(cat "$CASE_DIR/check")"
assert_no_leak "$LOC" "hidden-repo"

begin_case "Replace: a string in the project name is warned about"
make_source
add_to_source notes.txt "the demo project"
make_target
write_rules "$CASE_DIR/rules.tsv" "replace${T}demo${T}sample"
run_import $(private_args) --rules "$CASE_DIR/rules.tsv"
assert_eq "$CODE" 0 "exit code ($ERR)"
assert_contains "$ERR" "warning: rules.tsv line 1 matches the project name" "warning"
assert_eq "$(cat projects/demo/notes.txt)" "the sample project" "replaced"

begin_case "Replace: rules apply in file order"
make_source
add_to_source order.txt "alpha-one"
make_target
write_rules "$CASE_DIR/rules.tsv" "replace${T}alpha-one${T}beta-two" "replace${T}beta-two${T}gamma-3"
run_import $(private_args) --rules "$CASE_DIR/rules.tsv"
assert_eq "$CODE" 0 "exit code ($ERR)"
assert_eq "$(cat projects/demo/order.txt)" "gamma-3" "order"
assert_no_leak alpha-one beta-two

begin_case "Replace: a rule that matches nothing is refused by number"
make_source
add_to_source x.txt "present-text"
make_target
write_rules "$CASE_DIR/rules.tsv" "replace${T}present-text${T}p" "replace${T}absent-text${T}a"
refuse_case 1 "rules.tsv line 2" $(private_args) --rules "$CASE_DIR/rules.tsv"
assert_no_leak present-text absent-text

begin_case "Replace: a string shorter than 3 bytes, or a value containing its string, is refused"
make_source
make_target
write_rules "$CASE_DIR/rules.tsv" "replace${T}ne${T}x"
refuse_case 1 "rules.tsv line 1" $(private_args) --rules "$CASE_DIR/rules.tsv"
write_rules "$CASE_DIR/rules.tsv" "# c" "replace${T}new${T}renew"
refuse_case 1 "rules.tsv line 2" $(private_args) --rules "$CASE_DIR/rules.tsv"
assert_not_contains "$ERR" "renew" "the value printed"

begin_case "Replace: a string reintroduced by a later rule is refused"
make_source
add_to_source re.txt "foo-bar baz"
make_target
write_rules "$CASE_DIR/rules.tsv" "replace${T}foo-bar${T}baz-qux" "replace${T}baz${T}foo-bar"
refuse_case 1 "rules.tsv line 1" $(private_args) --rules "$CASE_DIR/rules.tsv"
assert_no_leak foo-bar

begin_case "Replace: a private source's location replaced in a README is not marked names-source"
make_source
add_to_source docs/links.md "see https://git.example.com/secret-owner/hidden-repo" plain.md "nothing"
mkdir -p "$CASE_DIR/hostname.example/secret-owner"
mv "$SRC" "$CASE_DIR/hostname.example/secret-owner/hidden-repo"
SRC="$CASE_DIR/hostname.example/secret-owner/hidden-repo"
make_target
write_rules "$CASE_DIR/rules.tsv" "replace${T}git.example.com/secret-owner/hidden-repo${T}example.invalid/demo"
run_import --source "$SRC" --commit "$SRC_NEW" --name demo --visibility private --reviewed --rules "$CASE_DIR/rules.tsv"
assert_eq "$CODE" 0 "exit code ($ERR)"
assert_not_contains "$(listed docs/links.md)" "names-source" "marker"
assert_contains "$(listed docs/links.md)" "replaced 1" "replaced marker"
assert_no_leak hidden-repo secret-owner

begin_case "Replace: declining at the prompt leaves the target unchanged"
make_source
add_to_source x.txt "private-text"
make_target
write_rules "$CASE_DIR/rules.tsv" "replace${T}private-text${T}public-text"
IMPORT_STDIN=$'no\n' refuse_case 1 "declined" --source "$SRC" --commit "$SRC_NEW" --name demo \
  --visibility private --rules "$CASE_DIR/rules.tsv"
assert_no_leak private-text

# --- User Story 2: replace a secret-scan finding in the copy -------------------------------------

begin_case "Secret: a rule replacing it lets the import continue; the removed finding is listed"
make_source
add_to_source config/settings.ini "key = FAKE-SECRET-1234"
make_target
write_rules "$CASE_DIR/rules.tsv" "replace${T}FAKE-SECRET-1234${T}replace-me"
IMPORT_STDIN=$'yes\n' run_import --source "$SRC" --commit "$SRC_NEW" --name demo --visibility private \
  --rules "$CASE_DIR/rules.tsv"
assert_eq "$CODE" 0 "exit code ($ERR)"
assert_eq "$(cat projects/demo/config/settings.ini)" "key = replace-me" "replaced"
assert_contains "$ERR" "Scan findings in the unchanged copy, removed by the rules:
  config/settings.ini:1 fake-rule" "pre-scan listing"
assert_eq "$(grep -c '^dir ' "$CASE_DIR/gitleaks.log")" 2 "gitleaks runs on the unchanged copy and the result"
assert_not_contains "$ERR" "rotat" "rotation asked about"
assert_not_contains "$ERR" "revok" "revocation asked about"
assert_no_leak FAKE-SECRET

begin_case "Secret: paths are shown as published when TMPDIR ends in / (as on macOS)"
make_source
add_to_source config/settings.ini "key = FAKE-SECRET-1234"
make_target
mkdir -p "$CASE_DIR/tmpdir"
write_rules "$CASE_DIR/rules.tsv" "replace${T}FAKE-SECRET-1234${T}replace-me"
TMPDIR="$CASE_DIR/tmpdir/" run_import $(private_args) --rules "$CASE_DIR/rules.tsv"
assert_eq "$CODE" 0 "exit code ($ERR)"
assert_contains "$ERR" "Scan findings in the unchanged copy, removed by the rules:
  config/settings.ini:1 fake-rule" "pre-scan listing"
write_rules "$CASE_DIR/rules.tsv" "# nothing"
git reset -q --hard HEAD~1
TMPDIR="$CASE_DIR/tmpdir/" refuse_case 1 "
  config/settings.ini:1 fake-rule" $(private_args) --rules "$CASE_DIR/rules.tsv"

begin_case "Secret: a rule removing only part of it still stops the import"
make_source
add_to_source config/settings.ini "key = FAKE-SECRET-1234"
make_target
write_rules "$CASE_DIR/rules.tsv" "replace${T}1234${T}abcd"
refuse_case 1 "config/settings.ini" $(private_args) --rules "$CASE_DIR/rules.tsv"
assert_contains "$ERR" "gitleaks found possible secrets" "the result's scan decides"
assert_not_contains "$ERR" "FAKE-SECRET" "secret printed"

begin_case "Secret: gitleaks runs once when the copy does not differ"
make_source
make_target
write_rules "$CASE_DIR/rules.tsv" "# nothing to change"
run_import $(private_args) --rules "$CASE_DIR/rules.tsv"
assert_eq "$CODE" 0 "exit code ($ERR)"
assert_eq "$(grep -c '^dir ' "$CASE_DIR/gitleaks.log")" 1 "one scan"
assert_not_contains "$ERR" "Scan findings in the unchanged copy" "no pre-scan listing"

# --- User Story 3: leave out what cannot be published -------------------------------------------

begin_case "Exclude: a rule leaves a file out; listed with its rule, recorded, in the message"
make_source
add_to_source assets/team-photo.jpg "a face"
make_target
write_rules "$CASE_DIR/rules.tsv" "# people" "exclude${T}assets/team-photo.jpg"
run_import $(private_args) --rules "$CASE_DIR/rules.tsv"
assert_left_out assets/team-photo.jpg "excluded by rules.tsv line 2"
assert_contains "$(git log -1 --format=%B)" "0 file(s) replaced, 0 renamed, 1 excluded, listed in ORIGIN." "message"
assert_contains "$ERR" "Differences from the source commit: 0 replaced, 0 renamed, 1 excluded; listed in ORIGIN." "summary"

begin_case "Exclude: a symlink and a submodule can be named"
make_source
add_submodule vendored
make_target
write_rules "$CASE_DIR/rules.tsv" "exclude${T}link" "exclude${T}vendored"
run_import $(private_args) --rules "$CASE_DIR/rules.tsv"
assert_left_out link "excluded by rules.tsv line 1"
assert_left_out vendored "excluded by rules.tsv line 2"

begin_case "Exclude: a path that is not in the commit, or is a directory, is refused by number"
make_source
make_target
write_rules "$CASE_DIR/rules.tsv" "exclude${T}a.txt" "exclude${T}no/such-file"
refuse_case 1 "rules.tsv line 2" $(private_args) --rules "$CASE_DIR/rules.tsv"
assert_not_contains "$ERR" "such-file" "the path printed"
write_rules "$CASE_DIR/rules.tsv" "exclude${T}dir/nested"
refuse_case 1 "rules.tsv line 1" $(private_args) --rules "$CASE_DIR/rules.tsv"
assert_contains "$ERR" "directory" "reason"

begin_case "Exclude: leaving out every file is refused"
SRC="$CASE_DIR/src"
git init -q --object-format=sha1 "$SRC"
echo only > "$SRC/only.txt"
git -C "$SRC" add -A && git -C "$SRC" commit -q -m only
SRC_NEW=$(git -C "$SRC" rev-parse HEAD)
make_target
write_rules "$CASE_DIR/rules.tsv" "exclude${T}only.txt"
refuse_case 1 "no file" $(private_args) --rules "$CASE_DIR/rules.tsv"

begin_case "Exclude: a scan finding in a left-out file is listed as removed"
make_source
add_to_source secrets/token.txt "FAKE-SECRET-abc"
make_target
write_rules "$CASE_DIR/rules.tsv" "exclude${T}secrets/token.txt"
run_import $(private_args) --rules "$CASE_DIR/rules.tsv"
assert_left_out secrets/token.txt "excluded by rules.tsv line 1"
assert_contains "$ERR" "Scan findings in the unchanged copy, removed by the rules:
  secrets/token.txt:1 fake-rule" "pre-scan listing"
assert_no_leak FAKE-SECRET

# --- User Story 4: strings in names and binary files ---------------------------------------------

# The renamed and replaced lines of ORIGIN, in order
diff_lines() { grep -E '^(replaced|renamed|excluded): ' "$TARGET/projects/demo/ORIGIN" || true; }

begin_case "Names: a path holding a string is copied under the rewritten path; a reference to it too"
make_source
add_to_source deploy/hidden-corp.yaml "kind: x" README.md "see deploy/hidden-corp.yaml" \
  hidden-corp.txt "about hidden-corp"
make_target
write_rules "$CASE_DIR/rules.tsv" "replace${T}hidden-corp${T}example"
run_import $(private_args) --rules "$CASE_DIR/rules.tsv"
assert_eq "$CODE" 0 "exit code ($ERR)"
assert_eq "$(cat projects/demo/deploy/example.yaml)" "kind: x" "renamed file"
assert_eq "$(cat projects/demo/README.md)" "see deploy/example.yaml" "reference"
assert_eq "$(cat projects/demo/example.txt)" "about example" "renamed and replaced"
assert_contains "$(listed deploy/example.yaml)" "[renamed]" "renamed marker"
assert_contains "$(listed example.txt)" "[replaced 1 renamed]" "both markers"
assert_eq "$(diff_lines)" "replaced: README.md
replaced: example.txt
renamed: deploy/example.yaml
renamed: example.txt" "record"
assert_contains "$(git log -1 --format=%B)" "2 file(s) replaced, 2 renamed, 0 excluded" "message"
bash "$CHECK_PROJECTS_SH" "$TARGET" > "$CASE_DIR/check" 2>&1 || fail "check_projects fails: $(cat "$CASE_DIR/check")"
assert_no_leak hidden-corp

begin_case "Names: a value with & and a backslash is written literally, in paths and contents"
make_source
add_to_source "docs/odd-name.txt" "odd-name here"
make_target
write_rules "$CASE_DIR/rules.tsv" "replace${T}odd-name${T}a&b\\c"
run_import $(private_args) --rules "$CASE_DIR/rules.tsv"
assert_eq "$CODE" 0 "exit code ($ERR)"
assert_eq "$(cat 'projects/demo/docs/a&b\c.txt')" 'a&b\c here' "literal value"
assert_no_leak odd-name

begin_case "Names: colliding rewritten paths get ~2 and ~3 in source order, before the extension"
make_source
add_to_source x/one-name.png "1" x/two-name.png "2" x/zed-name.png "3"
make_target
write_rules "$CASE_DIR/rules.tsv" "replace${T}one-name${T}example" "replace${T}two-name${T}example" \
  "replace${T}zed-name${T}example"
run_import $(private_args) --rules "$CASE_DIR/rules.tsv"
assert_eq "$CODE" 0 "exit code ($ERR)"
assert_eq "$(cat projects/demo/x/example.png) $(cat projects/demo/x/example~2.png) $(cat projects/demo/x/example~3.png)" \
  "1 2 3" "names"
assert_eq "$(diff_lines)" "renamed: x/example.png
renamed: x/example~2.png
renamed: x/example~3.png" "record"
assert_no_leak one-name two-name zed-name

begin_case "Names: a rewritten path equal to a copied file, a directory or ORIGIN gets the suffix"
make_source
add_to_source x/example.png "kept" x/one-name.png "moved" hidden-dir "file" \
  "ORIGINhidden-word" "origin-like" .env-secret-name "env"
make_target
write_rules "$CASE_DIR/rules.tsv" "replace${T}one-name${T}example" "replace${T}hidden-dir${T}dir" \
  "replace${T}hidden-word${T}" "replace${T}-secret-name${T}"
run_import $(private_args) --rules "$CASE_DIR/rules.tsv"
assert_eq "$CODE" 0 "exit code ($ERR)"
assert_eq "$(cat projects/demo/x/example.png)" "kept" "the unchanged file keeps its name"
assert_eq "$(cat projects/demo/x/example~2.png)" "moved" "the rewritten file is suffixed"
assert_eq "$(cat projects/demo/dir~2)" "file" "a directory's name is taken"
assert_eq "$(cat projects/demo/ORIGIN~2)" "origin-like" "ORIGIN is taken"
assert_eq "$(cat projects/demo/.env)" "env" "a name with a leading dot"
bash "$CHECK_PROJECTS_SH" "$TARGET" > "$CASE_DIR/check" 2>&1 || fail "check_projects fails: $(cat "$CASE_DIR/check")"
assert_no_leak one-name hidden-dir hidden-word secret-name

begin_case "Names: a rewritten directory that is a copied file's name gets the suffix"
make_source
add_to_source x "a file" hidden-dir/z.txt "under"
make_target
write_rules "$CASE_DIR/rules.tsv" "replace${T}hidden-dir${T}x"
run_import $(private_args) --rules "$CASE_DIR/rules.tsv"
assert_eq "$CODE" 0 "exit code ($ERR)"
assert_eq "$(cat projects/demo/x)" "a file" "the file keeps its name"
assert_eq "$(cat projects/demo/x~2/z.txt)" "under" "the directory is suffixed"
assert_eq "$(diff_lines)" "renamed: x~2/z.txt" "record"
assert_no_leak hidden-dir

begin_case "Names: a left-out entry recorded under a copied file's name gets ~2"
make_source
add_to_source y/example.txt "kept" y/hidden-corp.txt "only-in-the-left-out-file"
make_target
write_rules "$CASE_DIR/rules.tsv" "replace${T}hidden-corp${T}example" "exclude${T}y/hidden-corp.txt"
run_import $(private_args) --rules "$CASE_DIR/rules.tsv"
assert_eq "$CODE" 0 "exit code ($ERR)"
assert_contains "$ERR" "  y/example~2.txt  (excluded by rules.tsv line 2)" "Left out entry with the rules applied"
assert_eq "$(diff_lines)" "excluded: y/example~2.txt" "record"
bash "$CHECK_PROJECTS_SH" "$TARGET" > "$CASE_DIR/check" 2>&1 || fail "check_projects fails: $(cat "$CASE_DIR/check")"
assert_no_leak hidden-corp

begin_case "Names: a rewritten path with an empty component, .. or a leading / is refused by number"
make_source
add_to_source a/bad-part/b.txt "1" up-dir/x.txt "2" lead-x/y.txt "3"
make_target
write_rules "$CASE_DIR/rules.tsv" "replace${T}bad-part${T}"
refuse_case 1 "rules.tsv line 1" $(private_args) --rules "$CASE_DIR/rules.tsv"
assert_contains "$ERR" "not a valid relative path" "reason"
write_rules "$CASE_DIR/rules.tsv" "# c" "replace${T}up-dir${T}.."
refuse_case 1 "rules.tsv line 2" $(private_args) --rules "$CASE_DIR/rules.tsv"
assert_contains "$ERR" "not a valid relative path" "reason"
write_rules "$CASE_DIR/rules.tsv" "replace${T}lead-x${T}/abs"
refuse_case 1 "rules.tsv line 1" $(private_args) --rules "$CASE_DIR/rules.tsv"
assert_contains "$ERR" "not a valid relative path" "reason"
assert_no_leak bad-part up-dir lead-x

begin_case "Names: a symlink target holding a string is rewritten; one that then leaves is left out"
make_source
add_to_source docs/hidden-corp.md "doc"
ln -s docs/hidden-corp.md "$SRC/ln"
ln -s inside-target "$SRC/up"
git -C "$SRC" add ln up && git -C "$SRC" commit -q -m links
SRC_NEW=$(git -C "$SRC" rev-parse HEAD)
make_target
write_rules "$CASE_DIR/rules.tsv" "replace${T}hidden-corp${T}example" "replace${T}inside-target${T}../../out"
run_import $(private_args) --rules "$CASE_DIR/rules.tsv"
assert_eq "$CODE" 0 "exit code ($ERR)"
assert_eq "$(readlink projects/demo/ln)" "docs/example.md" "target rewritten"
assert_eq "$(cat projects/demo/ln)" "doc" "the link still resolves"
assert_contains "$ERR" "  up  (symlink pointing outside the project)" "left out"
assert_eq "$(diff_lines)" "replaced: ln
renamed: docs/example.md
excluded: up" "record"
assert_no_leak hidden-corp inside-target

begin_case "Names: a binary file holding a string is left out, with the rules applied to its path"
make_source
printf 'a\000hidden-corp' > "$SRC/blob-hidden-corp.bin"
git -C "$SRC" add blob-hidden-corp.bin && git -C "$SRC" commit -q -m bin
SRC_NEW=$(git -C "$SRC" rev-parse HEAD)
make_target
write_rules "$CASE_DIR/rules.tsv" "replace${T}hidden-corp${T}example"
run_import $(private_args) --rules "$CASE_DIR/rules.tsv"
assert_left_out blob-example.bin "binary, matches rules.tsv line 1"
assert_no_leak hidden-corp

begin_case "Names: a path with a newline is refused, shown with \\n"
make_source
printf 'x' > "$SRC/new"$'\n'"line.txt"
git -C "$SRC" add -A && git -C "$SRC" commit -q -m newline
SRC_NEW=$(git -C "$SRC" rev-parse HEAD)
make_target
refuse_case 1 'new\nline.txt' $(private_args)

# --- User Story 5: an import without rules is as before ------------------------------------------

begin_case "Without --rules: the record, the message and the output are those of 005"
make_source
make_target
run_import $(private_args)
assert_eq "$CODE" 0 "exit code ($ERR)"
imported=$(TZ=UTC git log -1 --date=format-local:%Y-%m-%d --format=%cd)
assert_eq "$(cat projects/demo/ORIGIN)" "# Where this project came from. Written by tools/import/import.sh (specs/005-import-procedure).
source: not recorded: private source
commit: $SRC_NEW
imported: $imported
history: not readable here" "the whole ORIGIN"
assert_eq "$(git log -1 --format=%B)" "Import demo from not recorded: private source at ${SRC_NEW:0:12}

Files only: the tracked files of not recorded: private source
at commit $SRC_NEW,
copied by tools/import/import.sh (specs/005-import-procedure).
The project's earlier history is not readable here.

Source: not recorded: private source
Source-Commit: $SRC_NEW" "the whole message"
for text in "applying" "Left out" "Differences" "Scan findings in the unchanged" "[replaced" "renamed]"; do
  assert_not_contains "$ERR" "$text" "new output without rules"
done
assert_eq "$(grep -c '^dir ' "$CASE_DIR/gitleaks.log")" 1 "one scan"
bash "$CHECK_PROJECTS_SH" "$TARGET" > "$CASE_DIR/check" 2>&1 || fail "check_projects fails: $(cat "$CASE_DIR/check")"

begin_case "Rules: a replace string in a public source's URL is refused"
make_source
add_to_source x.txt "src"
make_target
write_rules "$CASE_DIR/rules.tsv" "replace${T}src${T}source"
refuse_case 1 "rules.tsv line 1" --source "file://$SRC" --commit "$SRC_NEW" --name demo --visibility public \
  --reviewed --rules "$CASE_DIR/rules.tsv"
assert_contains "$ERR" "source URL" "reason"

finish
