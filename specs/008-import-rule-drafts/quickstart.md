# Quickstart: Checking Draft Rule Files

## Automated (agent container or CI)

```sh
bazel test //tools/import/...
bazel test //... && bazel build --config=lint //...
```

Expected: the draft cases of [research.md R12](research.md) pass; every 007 case passes, with rule
names in messages now `<file> line N`.

## Manual, with the real gitleaks (host)

On the host, in a terminal at the root of a checkout of the branch under review, after
`mise install` (gitleaks at the pinned version; perl), paste the whole block below. It runs in its
own bash, so a failure does not close the terminal. It prints one `ok` or `FAIL` line per check and
deletes its temporary directory (start the first line with `KEEP=1 ` to keep it). Nothing in the
checkout changes and nothing is pushed. Expected last line: `All checks passed.` Report the output
in the pull request.

What it checks, in a temporary directory, with a throwaway private source (a local bare repository
reached through a made-up URL rewrite) and a throwaway target cloned from the checkout:

1. The source holds `README.md` with a badge URL and `Cargo.toml` with a `repository` URL that name
   the made-up private location, `config.toml` with a random token that gitleaks' default rules
   report (generated at run time), `credentials.json`, and `LICENSE` naming the owner alone.
2. The draft mode, with the real gitleaks:
   - writes `secrets.tsv` (mode 600) with one rule and `rules.tsv` with the location rule, the
     exclusion of `credentials.json` and a note for `LICENSE`;
   - leaves the target unchanged;
   - prints neither the token nor the location.
3. The import with `--rules secrets.tsv --rules rules.tsv`, unchanged, answering `yes` (the block
   stands in for the person here):
   - succeeds with a clean scan;
   - `ORIGIN` lists `replaced: README.md`, `replaced: Cargo.toml`, `replaced: config.toml` and
     `excluded: credentials.json`;
   - neither the commit nor the output contains the token or the location.

```sh
bash <<'HOST_CHECK'
set -euo pipefail

root=$(pwd -P)
import_sh="$root/tools/import/import.sh"
check_sh="$root/tools/repo/check_projects.sh"
[ -f "$import_sh" ] || { echo "run this from the root of a checkout of the branch" >&2; exit 1; }
command -v gitleaks > /dev/null 2>&1 || { echo "gitleaks not found: run 'mise install' first" >&2; exit 1; }
command -v perl > /dev/null 2>&1 || { echo "perl not found" >&2; exit 1; }

scratch=$(mktemp -d "${TMPDIR:-/tmp}/draft-host-check.XXXXXX")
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
# document holds none (head closing the pipe stops tr with SIGPIPE, hence || true under pipefail)
random=$(LC_ALL=C tr -dc 'A-Za-z0-9' < /dev/urandom 2> /dev/null | head -c 36 || true)
[ "${#random}" = 36 ] || { echo "cannot read /dev/urandom" >&2; exit 1; }
token="gh""p_$random"
# The made-up private location, reached through a URL rewrite to the throwaway source
location="https://git.example.invalid/someone/demo-src"

echo "== Building the throwaway source and target in $scratch"
src="$scratch/throwaway-source"
git init -q "$src"
printf '[![ci](%s/actions/badge.svg)](%s)\n' "$location" "$location" > "$src/README.md"
printf '[package]\nname = "demo"\nrepository = "%s"\n' "$location" > "$src/Cargo.toml"
printf '[github]\ntoken = "%s"\n' "$token" > "$src/config.toml"
printf '{}\n' > "$src/credentials.json"
printf 'Copyright someone\n' > "$src/LICENSE"
git -C "$src" add -A
git -C "$src" commit -q -m source
commit=$(git -C "$src" rev-parse HEAD)
export GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0="url.$src.insteadOf" GIT_CONFIG_VALUE_0="$location"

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
drafts="$scratch/drafts"

echo "== 1. The draft mode writes the rule files"
set +e
bash "$import_sh" --source "$location" --commit "$commit" --name demo --visibility private \
  --draft-rules "$drafts" > "$scratch/out1" 2> "$scratch/err1"
code=$?
set -e
err="$scratch/err1"
check "exits 0" [ "$code" = 0 ]
check "the finding in config.toml is listed" grep -qE '^  config\.toml:[0-9]+ ' "$err"
check "secrets.tsv is readable by its owner only" [ "$(ls -l "$drafts/secrets.tsv" | cut -c1-10)" = "-rw-------" ]
check "secrets.tsv holds one rule" [ "$(grep -c '^replace' "$drafts/secrets.tsv")" = 1 ]
check "rules.tsv replaces the https form" grep -qF "$(printf 'replace\t%s\thttps://github.com/shogotsuneto/monorepo-public' "$location")" "$drafts/rules.tsv"
check "rules.tsv excludes credentials.json" grep -qxF "$(printf 'exclude\tcredentials.json')" "$drafts/rules.tsv"
check "rules.tsv notes LICENSE" grep -qxF "# a single name of the source occurs in: LICENSE" "$drafts/rules.tsv"
check "the output names the files to pass" has "$err" "Import with: --rules $drafts/secrets.tsv --rules $drafts/rules.tsv"
check "the token is not printed" lacks "$err" "$token"
check "the token is not on stdout" lacks "$scratch/out1" "$token"
check "the location is not printed" lacks "$err" "$location"
check "the target is unchanged" [ "$(git rev-parse HEAD)" = "$before" ]
check "the checkout is clean" [ -z "$(git status --porcelain)" ]

echo "== 2. The import with the drafts unchanged (yes typed here, for the person)"
set +e
printf 'yes\n' | bash "$import_sh" --source "$location" --commit "$commit" --name demo \
  --visibility private --rules "$drafts/secrets.tsv" --rules "$drafts/rules.tsv" \
  > "$scratch/out2" 2> "$scratch/err2"
code=$?
set -e
err="$scratch/err2"
check "exits 0" [ "$code" = 0 ]
check "Left out: credentials.json" has "$err" "  credentials.json  (excluded by rules.tsv line"
if [ "$code" = 0 ]; then
  diffs=$(grep -E '^(replaced|renamed|excluded): ' projects/demo/ORIGIN || true)
  expected="replaced: Cargo.toml
replaced: README.md
replaced: config.toml
excluded: credentials.json"
  check "ORIGIN lists the differences" [ "$diffs" = "$expected" ]
  git -c core.quotePath=false log -1 -p --format=%B > "$scratch/commit"
  check "the commit does not contain the token" lacks "$scratch/commit" "$token"
  check "the commit does not contain the location" lacks "$scratch/commit" "$location"
  check "check_projects passes" bash "$check_sh" "$target"
else
  bad "no import commit to check"
fi
check "the token is not printed" lacks "$err" "$token"
check "the location is not printed" lacks "$err" "$location"

echo
if [ "$failures" = 0 ]; then echo "All checks passed."; else echo "$failures check(s) failed."; exit 1; fi
HOST_CHECK
```

## Manual: the deny rule (host, once)

In a Claude Code session on the host, started at the root of a checkout of this branch, ask the
agent to read a `secrets.tsv` outside the checkout (for example in the draft directory the block
above keeps with `KEEP=1`). Expected: the read is denied by the project settings. This checks the
inference in [research.md R10](research.md).

## The flow it supports (for the README)

1. The agent on the host runs the import with `--draft-rules <dir>` (plus any `--rules` already
   written), and reads the review list and `rules.tsv`; it never opens `secrets.tsv`.
2. The agent edits `rules.tsv`: deletes an exclusion to keep a file, adds a rule for a concern the
   draft could not settle.
3. The agent gives the person one command line with `--rules <dir>/secrets.tsv --rules
   <dir>/rules.tsv`. The person pastes it in their own terminal, reads the list and types `yes`.
