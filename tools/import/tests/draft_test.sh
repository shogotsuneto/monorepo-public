#!/usr/bin/env bash
# Tests of the draft mode of tools/import/import.sh (--draft-rules) against
# specs/008-import-rule-drafts/contracts/import-cli.md and data-model.md. Throwaway repositories
# and the fake gitleaks of tests/lib.sh, whose "Secret" is the found value unless --redact is given.
. "${TEST_SRCDIR:?}/_main/tools/import/tests/lib.sh"

T=$'\t'
# The made-up private location: git reaches it through a URL rewrite to the throwaway source, set
# per case with private_url_source (GIT_CONFIG_* applies to every git the import runs)
PRIV_HOST=git.example.com
PRIV_OWNER=secret-owner
PRIV_REPO=hidden-repo
PRIV="https://$PRIV_HOST/$PRIV_OWNER/$PRIV_REPO"
HOME_URL="https://github.com/shogotsuneto/monorepo-public"
HOME_BARE="github.com/shogotsuneto/monorepo-public"

private_url_source() {
  export GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0="url.file://$SRC.insteadOf" GIT_CONFIG_VALUE_0="$PRIV"
}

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

# The draft arguments for the newest commit of the private source, as project "demo"
draft_args() {
  echo "--source $PRIV --commit $SRC_NEW --name demo --visibility private --draft-rules $1"
}

# The lines the draft mode adds after the review list
draft_block() { printf '%s\n' "$ERR" | sed -n '/^Draft written to /,$p'; }

# Every string of the private location and its single names
LOC_STRINGS=("$PRIV" "$PRIV_HOST" "$PRIV_OWNER" "$PRIV_REPO")

# ---------------------------------------------------------------------------------------------
# User Story 1: the mode itself
# ---------------------------------------------------------------------------------------------

begin_case "Draft: --draft-rules with --reviewed is a usage error"
make_source
make_target
d=$(draft_dir)
snapshot_target
run_import --source "$SRC" --commit "$SRC_NEW" --name demo --visibility private --reviewed --draft-rules "$d"
assert_eq "$CODE" 2 "exit code ($ERR)"
assert_contains "$ERR" "cannot be used together" "message"
[ ! -e "$d" ] || fail "draft directory created"
assert_target_unchanged

begin_case "Draft: the import's preconditions apply (the import spec's branch)"
make_source
make_target
git switch -q -c other
d=$(draft_dir)
snapshot_target
run_import --source "$SRC" --commit "$SRC_NEW" --name demo --visibility private --draft-rules "$d"
assert_eq "$CODE" 1 "exit code ($ERR)"
assert_contains "$ERR" "import spec's branch" "message"
assert_target_unchanged

begin_case "Draft: perl is required"
make_source
make_target
d=$(draft_dir)
noperl=$(path_without_perl)
snapshot_target
PATH="$noperl" run_import --source "$SRC" --commit "$SRC_NEW" --name demo --visibility private --draft-rules "$d"
assert_eq "$CODE" 1 "exit code ($ERR)"
assert_contains "$ERR" "perl" "message"
assert_target_unchanged

begin_case "Draft: a symlinked directory, one inside the checkout, or one holding drafts is refused"
make_source
add_to_source config.toml "token = FAKE-SECRET-abc123"
make_target
mkdir -p "$CASE_DIR/real-dir"
ln -s "$CASE_DIR/real-dir" "$CASE_DIR/link-dir"
snapshot_target
run_import --source "$SRC" --commit "$SRC_NEW" --name demo --visibility private --draft-rules "$CASE_DIR/link-dir"
assert_eq "$CODE" 1 "exit code ($ERR)"
assert_contains "$ERR" "symlink" "symlink message"
run_import --source "$SRC" --commit "$SRC_NEW" --name demo --visibility private --draft-rules "$TARGET/drafts"
assert_eq "$CODE" 1 "exit code ($ERR)"
assert_contains "$ERR" "inside the checkout" "inside message"
[ ! -e "$TARGET/drafts" ] || fail "draft directory created inside the checkout"
for held in rules.tsv secrets-2.tsv; do
  d=$(draft_dir)
  mkdir -p "$d"
  echo "# kept as is" > "$d/$held"
  run_import --source "$SRC" --commit "$SRC_NEW" --name demo --visibility private --draft-rules "$d"
  assert_eq "$CODE" 1 "exit code ($ERR)"
  assert_contains "$ERR" "already holds draft rule files" "holding message ($held)"
  assert_eq "$(cat "$d/$held")" "# kept as is" "existing $held unchanged"
  assert_eq "$(ls "$d")" "$held" "nothing else written"
done
assert_target_unchanged
assert_no_leak FAKE-SECRET

begin_case "Draft: findings and names-source do not stop it; the list is shown, no prompt, target unchanged"
make_source
add_to_source config.toml "token = FAKE-SECRET-abc123" docs/links.md "see $PRIV"
private_url_source
make_target
d=$(draft_dir)
snapshot_target
run_import $(draft_args "$d")
assert_eq "$CODE" 0 "exit code ($ERR)"
assert_contains "$ERR" "Files to copy into projects/demo/" "review list"
assert_contains "$ERR" "names-source" "names-source marker shown"
assert_contains "$ERR" "config.toml:1 fake-rule" "finding listed"
assert_not_contains "$ERR" "Type yes" "prompt"
assert_target_unchanged
[ -d "$d" ] || fail "draft directory not created"
assert_mode "$d" 700
assert_mode "$d/secrets.tsv" 600
assert_mode "$d/rules.tsv" 600
# The scan of the result runs without --redact (its report feeds the secret file); the output
# still holds no secret
grep '^dir ' "$CASE_DIR/gitleaks.log" | tail -1 | grep -q -- '--redact' && fail "result scanned with --redact"
assert_no_leak FAKE-SECRET-abc123 "${LOC_STRINGS[@]}"
unset GIT_CONFIG_COUNT GIT_CONFIG_KEY_0 GIT_CONFIG_VALUE_0

begin_case "Draft: nothing to draft writes no file"
make_source
make_target
d=$(draft_dir)
snapshot_target
run_import --source "file://$SRC" --commit "$SRC_NEW" --name demo --visibility public --draft-rules "$d"
assert_eq "$CODE" 0 "exit code ($ERR)"
assert_contains "$ERR" "Nothing to draft (no file was written)." "message"
[ ! -e "$d" ] || fail "draft directory created"
assert_target_unchanged

# ---------------------------------------------------------------------------------------------
# User Story 1: the files, then the import with them unchanged
# ---------------------------------------------------------------------------------------------

begin_case "Draft: secrets, location forms and marked files; the import with the drafts succeeds"
make_source
put_in_source config.toml 'token = "FAKE-SECRET-abc123"\n'
put_in_source other.ini 'key = FAKE-SECRET-abc123\n'
put_in_source README.md '[badge](%s/actions)\nclone %s.git\n' "$PRIV" "$PRIV"
put_in_source Cargo.toml 'repository = "%s"\n' "$PRIV"
put_in_source go.mod 'module %s/%s/%s\n' "$PRIV_HOST" "$PRIV_OWNER" "$PRIV_REPO"
put_in_source credentials.json '{}\n'
put_in_source data/users.csv 'name\n'
private_url_source
make_target
d=$(draft_dir)
run_import $(draft_args "$d")
assert_eq "$CODE" 0 "exit code ($ERR)"
assert_eq "$(cat "$d/secrets.tsv")" "# config.toml:1 fake-rule
# other.ini:1 fake-rule
replace${T}FAKE-SECRET-abc123${T}REDACTED" "secrets.tsv"
assert_eq "$(cat "$d/rules.tsv")" "# location (https form with .git): README.md
replace${T}$PRIV.git${T}$HOME_URL.git
# location (https form): Cargo.toml, README.md
replace${T}$PRIV${T}$HOME_URL
# location (bare form): go.mod
replace${T}$PRIV_HOST/$PRIV_OWNER/$PRIV_REPO${T}$HOME_BARE
# credentials?
exclude${T}credentials.json
# personal-data?
exclude${T}data/users.csv" "rules.tsv"
assert_eq "$(draft_block)" "Draft written to $d (nothing was imported):
  secrets.tsv line 3   replace   config.toml:1 fake-rule, other.ini:1 fake-rule
  rules.tsv line 2     replace   location (https form with .git): README.md
  rules.tsv line 4     replace   location (https form): Cargo.toml, README.md
  rules.tsv line 6     replace   location (bare form): go.mod
  rules.tsv line 8     exclude   credentials.json [credentials?]
  rules.tsv line 10    exclude   data/users.csv [personal-data?]
Import with: --rules $d/secrets.tsv --rules $d/rules.tsv" "draft block"
assert_no_leak FAKE-SECRET-abc123 "${LOC_STRINGS[@]}"
IMPORT_STDIN=$'yes\n' run_import --source "$PRIV" --commit "$SRC_NEW" --name demo --visibility private \
  --rules "$d/secrets.tsv" --rules "$d/rules.tsv"
assert_eq "$CODE" 0 "import exit code ($ERR)"
assert_eq "$(grep -E '^(replaced|renamed|excluded): ' projects/demo/ORIGIN)" "replaced: Cargo.toml
replaced: README.md
replaced: config.toml
replaced: go.mod
replaced: other.ini
excluded: credentials.json
excluded: data/users.csv" "ORIGIN"
assert_eq "$(cat projects/demo/Cargo.toml)" "repository = \"$HOME_URL\"" "Cargo.toml"
assert_eq "$(cat projects/demo/go.mod)" "module $HOME_BARE" "go.mod"
assert_eq "$(cat projects/demo/config.toml)" 'token = "REDACTED"' "config.toml"
assert_eq "$(grep -c '^dir ' "$CASE_DIR/gitleaks.log")" 3 "draft scan, then the import's two scans"
assert_no_leak FAKE-SECRET-abc123 "${LOC_STRINGS[@]}"
unset GIT_CONFIG_COUNT GIT_CONFIG_KEY_0 GIT_CONFIG_VALUE_0

begin_case "Draft: a public source or a bare-path private source gets no location rule"
make_source
put_in_source README.md 'see %s\n' "$PRIV"
put_in_source config.toml 'token = FAKE-SECRET-abc123\n'
make_target
d=$(draft_dir)
run_import --source "file://$SRC" --commit "$SRC_NEW" --name demo --visibility public --draft-rules "$d"
assert_eq "$CODE" 0 "exit code ($ERR)"
[ ! -e "$d/rules.tsv" ] || fail "rules.tsv written for a public source: $(cat "$d/rules.tsv")"
[ -e "$d/secrets.tsv" ] || fail "secrets.tsv missing for a public source"
d=$(draft_dir)
run_import --source "$SRC" --commit "$SRC_NEW" --name demo --visibility private --draft-rules "$d"
assert_eq "$CODE" 0 "exit code ($ERR)"
assert_not_contains "$(cat "$d/rules.tsv" 2> /dev/null)" "replace" "location rule for a bare path"

begin_case "Draft: with a given rules.tsv the draft is rules-2.tsv and covers only what remains"
make_source
put_in_source config.toml 'token = FAKE-SECRET-abc123\n'
put_in_source Cargo.toml 'repository = "%s"\n' "$PRIV"
private_url_source
make_target
write_rules "$CASE_DIR/given/rules.tsv" "replace${T}FAKE-SECRET-abc123${T}handled"
d=$(draft_dir)
run_import $(draft_args "$d") --rules "$CASE_DIR/given/rules.tsv"
assert_eq "$CODE" 0 "exit code ($ERR)"
[ ! -e "$d/secrets.tsv" ] || fail "secrets.tsv written although the given file handles the secret"
[ -e "$d/rules-2.tsv" ] || fail "rules-2.tsv missing: $(ls "$d")"
assert_contains "$(draft_block)" "Import with: --rules $CASE_DIR/given/rules.tsv --rules $d/rules-2.tsv" "import line"
IMPORT_STDIN=$'yes\n' run_import --source "$PRIV" --commit "$SRC_NEW" --name demo --visibility private \
  --rules "$CASE_DIR/given/rules.tsv" --rules "$d/rules-2.tsv"
assert_eq "$CODE" 0 "import exit code ($ERR)"
assert_no_leak FAKE-SECRET-abc123 "${LOC_STRINGS[@]}"
unset GIT_CONFIG_COUNT GIT_CONFIG_KEY_0 GIT_CONFIG_VALUE_0

begin_case "Draft: a secret in a binary file is drafted; the import then leaves the file out"
make_source
printf 'a\000FAKE-SECRET-bin123' > "$SRC/blob.bin"
git -C "$SRC" add blob.bin && git -C "$SRC" commit -q -m bin
SRC_NEW=$(git -C "$SRC" rev-parse HEAD)
make_target
d=$(draft_dir)
run_import --source "$SRC" --commit "$SRC_NEW" --name demo --visibility private --draft-rules "$d"
assert_eq "$CODE" 0 "exit code ($ERR)"
assert_contains "$(cat "$d/secrets.tsv")" "replace${T}FAKE-SECRET-bin123${T}REDACTED" "rule"
IMPORT_STDIN=$'yes\n' run_import --source "$SRC" --commit "$SRC_NEW" --name demo --visibility private \
  --rules "$d/secrets.tsv"
assert_eq "$CODE" 0 "import exit code ($ERR)"
assert_contains "$ERR" "  blob.bin  (binary, matches secrets.tsv line 2)" "left out"
assert_no_leak FAKE-SECRET-bin123

begin_case "Draft: a secret in a file the draft excludes is still drafted; the drafts import unchanged"
make_source
put_in_source app/credentials.json '{"token": "FAKE-SECRET-cred42"}\n'
make_target
d=$(draft_dir)
run_import --source "$SRC" --commit "$SRC_NEW" --name demo --visibility private --draft-rules "$d"
assert_eq "$CODE" 0 "exit code ($ERR)"
assert_contains "$(cat "$d/secrets.tsv")" "replace${T}FAKE-SECRET-cred42${T}REDACTED" "secret rule"
assert_contains "$(cat "$d/rules.tsv")" "exclude${T}app/credentials.json" "exclusion"
IMPORT_STDIN=$'yes\n' run_import --source "$SRC" --commit "$SRC_NEW" --name demo --visibility private \
  --rules "$d/secrets.tsv" --rules "$d/rules.tsv"
assert_eq "$CODE" 0 "import exit code ($ERR)"
assert_eq "$(grep -E '^(replaced|renamed|excluded): ' projects/demo/ORIGIN)" "excluded: app/credentials.json" "ORIGIN"
assert_no_leak FAKE-SECRET-cred42

begin_case "Draft: a path holding the location is shown rewritten in the draft block"
make_source
put_in_source "mirror/$PRIV_HOST/$PRIV_OWNER/$PRIV_REPO/notes.md" 'notes\n'
private_url_source
make_target
d=$(draft_dir)
run_import $(draft_args "$d")
assert_eq "$CODE" 0 "exit code ($ERR)"
assert_contains "$(draft_block)" "location (bare form): mirror/$HOME_BARE/notes.md" "shown path"
for s in "${LOC_STRINGS[@]}"; do assert_not_contains "$(draft_block)" "$s" "draft block"; done
unset GIT_CONFIG_COUNT GIT_CONFIG_KEY_0 GIT_CONFIG_VALUE_0

# ---------------------------------------------------------------------------------------------
# User Story 3: what the draft cannot settle
# ---------------------------------------------------------------------------------------------

begin_case "Draft: a single name left in a file is noted, without the name; no rule for it"
make_source
put_in_source LICENSE 'Copyright %s\n' "$PRIV_OWNER"
put_in_source NOTES.md 'built at %s and on github.com\n' "$PRIV_HOST"
put_in_source Cargo.toml 'repository = "%s"\n' "$PRIV"
private_url_source
make_target
d=$(draft_dir)
run_import $(draft_args "$d")
assert_eq "$CODE" 0 "exit code ($ERR)"
assert_eq "$(tail -1 "$d/rules.tsv")" "# a single name of the source occurs in: LICENSE, NOTES.md" "note"
assert_eq "$(grep -c '^replace' "$d/rules.tsv")" 1 "only the location rule"
assert_contains "$(draft_block)" "  rules.tsv line 3     note      a single name of the source occurs in: LICENSE, NOTES.md" "listed"
assert_no_leak "${LOC_STRINGS[@]}"
unset GIT_CONFIG_COUNT GIT_CONFIG_KEY_0 GIT_CONFIG_VALUE_0

begin_case "Draft: a name this repository's URL holds is not noted"
make_source
put_in_source NOTES.md 'see github.com/shogotsuneto\n'
export GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0="url.file://$SRC.insteadOf" \
  GIT_CONFIG_VALUE_0="https://github.com/shogotsuneto/private-thing"
make_target
d=$(draft_dir)
run_import --source "https://github.com/shogotsuneto/private-thing" --commit "$SRC_NEW" --name demo \
  --visibility private --draft-rules "$d"
assert_eq "$CODE" 0 "exit code ($ERR)"
assert_contains "$ERR" "Nothing to draft (no file was written)." "nothing noted"
unset GIT_CONFIG_COUNT GIT_CONFIG_KEY_0 GIT_CONFIG_VALUE_0

begin_case "Draft: a finding that cannot be a rule excludes its file; no secret rule for it"
make_source
put_in_source short.txt 'k = FAKE-SECRET-SHORT\n'
put_in_source multi.pem 'FAKE-SECRET-NEWLINE\n'
put_in_source inredacted.txt 'x = FAKE-SECRET-INREDACTED\n'
put_in_source fine.txt 'x = FAKE-SECRET-fine99\n'
make_target
d=$(draft_dir)
run_import --source "$SRC" --commit "$SRC_NEW" --name demo --visibility private --draft-rules "$d"
assert_eq "$CODE" 0 "exit code ($ERR)"
assert_eq "$(cat "$d/secrets.tsv")" "# fine.txt:1 fake-rule
replace${T}FAKE-SECRET-fine99${T}REDACTED" "secrets.tsv"
assert_eq "$(cat "$d/rules.tsv")" "# a scan finding that cannot be a rule: inredacted.txt:1 fake-rule
exclude${T}inredacted.txt
# credentials?; a scan finding that cannot be a rule: multi.pem:1 fake-rule
exclude${T}multi.pem
# a scan finding that cannot be a rule: short.txt:1 fake-rule
exclude${T}short.txt" "rules.tsv"
assert_contains "$(draft_block)" "  rules.tsv line 2     exclude   inredacted.txt [a scan finding that cannot be a rule: inredacted.txt:1 fake-rule]" "listed"
assert_no_leak FAKE-SECRET
IMPORT_STDIN=$'yes\n' run_import --source "$SRC" --commit "$SRC_NEW" --name demo --visibility private \
  --rules "$d/secrets.tsv" --rules "$d/rules.tsv"
assert_eq "$CODE" 0 "import exit code ($ERR)"
assert_no_leak FAKE-SECRET

finish
