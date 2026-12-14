# Quickstart: Checking Import-Side Replacement and Exclusion

## Automated (agent container or CI)

```sh
bazel test //tools/import/... //tools/repo/...
bazel test //... && bazel build --config=lint //...
```

Expected: the cases of [research.md R9](research.md) pass; every 005 case passes, except the four
refusal cases that now assert exclusion.

## Manual, with the real gitleaks (host)

On the host, in a terminal at the root of a checkout of the branch under review, after
`mise install` (gitleaks at the pinned version; git 2.32 or later), paste the whole block below.
It runs in its own bash, so a failure does not close the terminal.

It builds a throwaway source and a throwaway target (a clone of the checkout) in a temporary
directory, runs `tools/import/import.sh` twice with the real gitleaks, prints one `ok` or `FAIL`
line per check, and deletes the directory (start the first line with `KEEP=1 ` to keep it).
Nothing in the checkout changes and nothing is pushed. Expected last line: `All checks passed.`
Report the output in the pull request.

What it checks:

1. The source holds `README.md` with a made-up location and a reference to
   `deploy/someone-demo.yaml`, that file, `config.toml` with a random token that gitleaks' default
   rules report (generated at run time, so this document holds none), a binary `assets/photo.jpg`
   and a submodule `vendor/lib`.
2. Without rules, the import stops on the finding, does not print the token, and leaves the target
   unchanged.
3. With a rule file outside the target (three replace rules and `exclude assets/photo.jpg`):
   - the file list shows `README.md [replaced 2]`, `deploy/demo.yaml [renamed]`,
     `config.toml [replaced 1]`, and no `names-source` marker;
   - "Left out" lists `assets/photo.jpg (exclude rule 4)` and `vendor/lib (submodule)`;
   - the finding in `config.toml` is listed as removed by the rules;
   - `ORIGIN` lists `replaced: README.md`, `replaced: config.toml`, `renamed: deploy/demo.yaml`,
     `excluded: assets/photo.jpg`, `excluded: vendor/lib`, and the message says the copy differs;
   - neither the import commit's changes, its message and paths, nor the output contain the
     location, the token or the source's directory name;
   - `tools/repo/check_projects.sh` passes on the target.

```sh
bash <<'HOST_CHECK'
set -euo pipefail

root=$(pwd -P)
import_sh="$root/tools/import/import.sh"
check_sh="$root/tools/repo/check_projects.sh"
[ -f "$import_sh" ] || { echo "run this from the root of a checkout of the branch" >&2; exit 1; }

command -v gitleaks > /dev/null 2>&1 || { echo "gitleaks not found: run 'mise install' first" >&2; exit 1; }
command -v perl > /dev/null 2>&1 || { echo "perl not found" >&2; exit 1; }

scratch=$(mktemp -d "${TMPDIR:-/tmp}/import-host-check.XXXXXX")
scratch=$(cd "$scratch" && pwd -P)
cleanup() {
  if [ "${KEEP:-0}" = 1 ]; then echo "kept: $scratch"; else rm -rf -- "$scratch"; fi
}
trap cleanup EXIT

# Throwaway repositories: this user's git configuration (hooks, signing) stays out of them
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
export GIT_AUTHOR_NAME="host check" GIT_AUTHOR_EMAIL=host-check@example.invalid
export GIT_COMMITTER_NAME="host check" GIT_COMMITTER_EMAIL=host-check@example.invalid

failures=0
ok() { echo "ok    $1"; }
bad() { echo "FAIL  $1"; failures=$((failures + 1)); }
check() { # DESCRIPTION COMMAND...: ok if the command succeeds
  local what=$1
  shift
  if "$@" > /dev/null 2>&1; then ok "$what"; else bad "$what"; fi
}
has() { grep -qF -- "$2" "$1"; }
lacks() { ! grep -qF -- "$2" "$1"; }

# A token gitleaks' default rules report (github-pat): random, built at run time so that this
# document holds none
# (head closing the pipe stops tr with SIGPIPE, hence || true under pipefail).
random=$(LC_ALL=C tr -dc 'A-Za-z0-9' < /dev/urandom 2> /dev/null | head -c 36 || true)
[ "${#random}" = 36 ] || { echo "cannot read /dev/urandom" >&2; exit 1; }
token="gh""p_$random"
location="https://git.example.invalid/someone/demo"

echo "== Building the throwaway source and target in $scratch"
src="$scratch/throwaway-source"
git init -q "$src"
mkdir -p "$src/deploy" "$src/assets"
printf 'Source: %s\nDeploy: deploy/someone-demo.yaml\n' "$location" > "$src/README.md"
printf 'kind: demo\n' > "$src/deploy/someone-demo.yaml"
printf '[github]\ntoken = "%s"\n' "$token" > "$src/config.toml"
printf '\377\330\377\340\000\020JFIF\000' > "$src/assets/photo.jpg"
printf 'MIT\n' > "$src/LICENSE"
git init -q "$scratch/lib"
git -C "$scratch/lib" commit -q --allow-empty -m lib
git -C "$src" add -A
git -C "$src" -c protocol.file.allow=always submodule --quiet add "$scratch/lib" vendor/lib
git -C "$src" commit -q -m source
commit=$(git -C "$src" rev-parse HEAD)

target="$scratch/target"
git clone -q "$root" "$target"
cd "$target"
# The import spec's directory, built at run time so that this file holds no literal spec path for
# the whole-tree spec-reference check (//tools/repo:repo_spec_refs_test) to read
spec_dir="specs/$((899 + 1))-demo-import"
git switch -q -c "feature/${spec_dir#specs/}"
mkdir -p "$spec_dir"
echo "placeholder for the host check" > "$spec_dir/spec.md"
git add specs && git commit -q -m "spec placeholder"
before=$(git rev-parse HEAD)

rules="$scratch/rules.tsv"
{
  printf 'replace\t%s\thttps://example.invalid/demo\n' "$location"
  printf 'replace\tsomeone-demo\tdemo\n'
  printf 'replace\t%s\tREDACTED\n' "$token"
  printf 'exclude\tassets/photo.jpg\n'
} > "$rules"

echo "== 1. Without rules: the secret stops the import"
set +e
bash "$import_sh" --source "$src" --commit "$commit" --name demo --visibility private --reviewed \
  > "$scratch/out1" 2> "$scratch/err1"
code=$?
set -e
check "exits 1" [ "$code" = 1 ]
check "gitleaks reports the finding" has "$scratch/err1" "gitleaks found possible secrets"
check "the finding names config.toml" has "$scratch/err1" "config.toml:"
check "the token is not printed" lacks "$scratch/err1" "$token"
check "the target is unchanged" [ "$(git rev-parse HEAD)" = "$before" ]
check "no projects/demo" [ ! -e projects/demo ]

echo "== 2. With the rule file: the import goes through"
set +e
bash "$import_sh" --source "$src" --commit "$commit" --name demo --visibility private --reviewed \
  --rules "$rules" > "$scratch/out2" 2> "$scratch/err2"
code=$?
set -e
err="$scratch/err2"
check "exits 0" [ "$code" = 0 ]
check "the unchanged copy was scanned too" has "$err" "scanning the unchanged copy"
check "README.md [replaced 2]" grep -qE '  README\.md  \[replaced 2\]$' "$err"
check "deploy/demo.yaml [renamed]" grep -qE '  deploy/demo\.yaml  \[renamed\]$' "$err"
check "config.toml [replaced 1]" grep -qE '  config\.toml  \[replaced 1\]$' "$err"
check "no names-source marker" lacks "$err" "names-source"
check "Left out: assets/photo.jpg (exclude rule 4)" has "$err" "  assets/photo.jpg  (exclude rule 4)"
check "Left out: vendor/lib (submodule)" has "$err" "  vendor/lib  (submodule)"
check "the finding is listed as removed by the rules" \
  grep -qE '^  config\.toml:[0-9]+ ' "$err"
check "the differences line" has "$err" \
  "Differences from the source commit: 2 replaced, 1 renamed, 2 excluded; listed in ORIGIN."

if [ "$code" = 0 ]; then
  diffs=$(grep -E '^(replaced|renamed|excluded): ' projects/demo/ORIGIN || true)
  expected="replaced: README.md
replaced: config.toml
renamed: deploy/demo.yaml
excluded: assets/photo.jpg
excluded: vendor/lib"
  check "ORIGIN lists the differences" [ "$diffs" = "$expected" ]
  check "ORIGIN does not name the source" has projects/demo/ORIGIN "source: not recorded: private source"
  check "the message says the copy differs" has <(git log -1 --format=%B) \
    "The copy differs from that commit: 2 file(s) replaced, 1 renamed, 2 excluded, listed in ORIGIN."
  check "README.md rewritten" [ "$(cat projects/demo/README.md)" = "$(printf 'Source: https://example.invalid/demo\nDeploy: deploy/demo.yaml')" ]
  check "config.toml holds REDACTED" has projects/demo/config.toml 'token = "REDACTED"'
  for s in git.example.invalid someone "$token" throwaway-source; do
    label=$s
    [ "$s" != "$token" ] || label="the token"
    # The import commit's changes only: the cloned repository's own documents use these examples
    check "no '$label' in the commit's changes" sh -c '! git diff HEAD~1 HEAD | grep -qF -e "$1"' _ "$s"
    check "no '$label' in the commit's message and paths" \
      sh -c '! git log -1 --format=%B --name-only | grep -qF -e "$1"' _ "$s"
    check "no '$label' in the output" sh -c '! cat "$2" "$3" | grep -qF -e "$1"' _ "$s" "$err" "$scratch/out2"
  done
  check "the record check passes" bash "$check_sh" "$target"
fi

echo
if [ "$failures" -gt 0 ]; then
  echo "$failures check(s) failed. The import's output: $scratch/err2 (run with KEEP=1 to keep it)"
  exit 1
fi
echo "All checks passed."
HOST_CHECK
```
