# Quickstart: Running and Checking the heptapedal Import

Steps 1–7 run on the host after the spec and plan are approved. Step 8 runs in the agent container.
Steps 1–3 may be done by an agent on the host whose every action the maintainer confirms; step 4
and the `yes` are the maintainer's (FR-007a).

## Prerequisites

- `mise install` done on the host (pinned gitleaks on `PATH`), and perl.
- The maintainer's own git can clone the private source.
- Claude Code on the host started at the root of this checkout, so that `.claude/settings.json`
  denies reading `secrets*.tsv` (008).

## 1. Check out the approved branch

```sh
git fetch origin
git switch feature/006-heptapedal-import && git pull --ff-only
git status --short          # must be empty
```

The draft pull request has the maintainer's approval of `specs/006-heptapedal-import/`.

## 2. Draft the rules

As in [contracts/import-run.md](contracts/import-run.md), step 1. Read the review list and the
draft block it prints. Nothing in the checkout changes.

## 3. Correct `rules.tsv` (never open `secrets.tsv`)

Following [research.md R4](research.md):

- an exclusion of a credentials-like or personal-data-like file: read the file in the review list's
  terms (its name and markers) and, if needed, in the source; keep the exclusion unless the file
  holds nothing that may not be published;
- a note on a single name: add a rule for a name that reveals the source, or keep it;
- files marked `binary`, `large`, `agent-instructions`, `inert-here` in the review list: read;
  third-party material that may not be published gets an exclude rule (research R3, R7).

Then report in the conversation, by file name and reason only, every correction (FR-012), and
prepare the import command of [contracts/import-run.md](contracts/import-run.md), step 2, as one
line.

## 4. Import (the maintainer, in their own terminal)

Paste the command line. Before typing `yes`, read the list:

- no scan finding in the result (the import stops by itself otherwise);
- `replaced`, `renamed` markers and "Left out" entries as the drafts and corrections intend;
- every file still marked `names-source`: reveals nothing beyond what step 3 kept;
- warnings: only the missing `LICENSE` (and, per FR-005, `README`) is accepted.

## 5. Tests

```sh
bazel test //... && bazel build --config=lint //...
```

## 6. Check the commit against the source (before pushing)

Paste the block below at the root of the checkout, with the private source's location in the first
line, the same as given to `--source`. It reads the source with your own git and never the draft
directory, so an agent may run it as well. It prints one `ok` or `FAIL` line per check and, for each
single name of the location (host, owner, repository name), how many files of the copy still hold
it, without the name: compare with what step 3 kept. Expected last line: `All checks passed.`

```sh
SOURCE='<private source>' bash <<'HOST_CHECK'
set -euo pipefail

project=heptapedal
commit=99bb63657300b453d1bb728e5af6f7d504b87bb8
dir="projects/$project"
[ -f "$dir/ORIGIN" ] || { echo "run this at the root of the checkout, after the import" >&2; exit 1; }
[ "$SOURCE" != '<private source>' ] || { echo "put the source's location in the first line" >&2; exit 1; }

scratch=$(mktemp -d "${TMPDIR:-/tmp}/import-commit-check.XXXXXX")
trap 'rm -rf -- "$scratch"' EXIT
tab=$(printf '\t')

failures=0
ok() { echo "ok    $1"; }
bad() { echo "FAIL  $1"; failures=$((failures + 1)); }
check() { # DESCRIPTION COMMAND...
  local what=$1
  shift
  if "$@" > /dev/null 2>&1; then ok "$what"; else bad "$what"; fi
}

echo "== The commit"
check "one commit not yet pushed" [ "$(git rev-list --count '@{u}..HEAD')" = 1 ]
others=$(git diff --name-only HEAD~1 HEAD | grep -v "^$dir/" | sort | tr '\n' ' ')
check "only $dir/, .bazelignore and README.md changed" [ "$others" = ".bazelignore README.md " ]
check "ORIGIN records the approved commit" grep -qx "commit: $commit" "$dir/ORIGIN"
check "ORIGIN records no source" grep -qx "source: not recorded: private source" "$dir/ORIGIN"

echo "== The copy against the source commit"
git clone --bare -q -- "$SOURCE" "$scratch/src.git"
src() { git --git-dir="$scratch/src.git" "$@"; }
check "the source has the approved commit" src cat-file -e "$commit^{commit}"
listed() { grep -qxF -- "$1: $2" "$dir/ORIGIN"; } # KEY PATH
# The copy's entries, "mode type object<TAB>path", one per line
git ls-tree -r HEAD -- "$dir/" > "$scratch/mine"
# Succeeds if the source entry MODE OID at PATH is in the copy unchanged, at the same path
same() {
  local mode=$1 oid=$2 path=$3 line
  line=$(awk -v p="$dir/$path" -F "$tab" '$2 == p { print $1; exit }' "$scratch/mine")
  [ -n "$line" ] && [ "${line%% *}" = "$mode" ] || return 1
  cmp -s <(src cat-file blob "$oid") <(git cat-file blob "${line##* }")
}
in_copy() { awk -v p="$dir/$1" -F "$tab" '$2 == p { f = 1 } END { exit !f }' "$scratch/mine"; }
unmatched=0
inplace=0
: > "$scratch/same"
while IFS= read -r -d '' entry; do
  mode=${entry%% *}
  rest=${entry#* }
  rest=${rest#* }
  oid=${rest%%"$tab"*}
  path=${rest#*"$tab"}
  if [ "$mode" != 160000 ] && same "$mode" "$oid" "$path"; then
    printf '%s\n' "$path" >> "$scratch/same"
  elif listed replaced "$path" && ! listed renamed "$path" && in_copy "$path"; then
    inplace=$((inplace + 1))
  else
    unmatched=$((unmatched + 1))
  fi
done < <(src ls-tree -r -z --full-tree "$commit")
foreign=0
while IFS= read -r line; do
  path=${line#*"$tab"}
  path=${path#"$dir/"}
  [ "$path" != ORIGIN ] || continue
  grep -qxF -- "$path" "$scratch/same" || listed replaced "$path" || listed renamed "$path" \
    || foreign=$((foreign + 1))
done < "$scratch/mine"
check "every entry of the copy is the source's, or listed replaced or renamed" [ "$foreign" = 0 ]
n_renamed=$(grep -c '^renamed: ' "$dir/ORIGIN" || true)
n_excluded=$(grep -c '^excluded: ' "$dir/ORIGIN" || true)
check "every other source entry is listed renamed or excluded" [ "$unmatched" = "$((n_renamed + n_excluded))" ]
echo "      ($(grep -c . "$scratch/same" || true) identical, $inplace replaced in place, $n_renamed renamed, $n_excluded excluded)"

echo "== The location"
# Parsed as tools/import/import.sh parses --source
loc=${SOURCE%/}
repo=$(basename "$loc")
repo=${repo%.git}
host=""
owner=""
lpath=""
is_url=0
case "$loc" in
  [A-Za-z]*://*) is_url=1 ;;
  /* | ./* | ../*) ;;
  *:*) case "${loc%%:*}" in */*) ;; *) is_url=1 ;; esac ;;
esac
if [ "$is_url" = 1 ]; then
  rest=${loc#*://}
  rest=${rest#*@}
  host=${rest%%[/:]*}
  lpath=${rest#"$host"}
  lpath=${lpath#[/:]}
  lpath=${lpath%.git}
  owner=${lpath%%/*}
  [ "$owner" != "$lpath" ] || owner=""
fi
git log -1 --format=%B > "$scratch/message"
git ls-tree -r --name-only HEAD -- "$dir/" > "$scratch/paths"
absent() { ! git grep -q -F -e "$1" HEAD -- "$dir/" && ! grep -qF -- "$1" "$scratch/message" "$scratch/paths"; }
check "the location as given is in no file, path or message" absent "$loc"
if [ -n "$host" ] && [ -n "$lpath" ]; then
  check "host/path of the location is in no file, path or message" absent "$host/$lpath"
  check "host:path of the location is in no file, path or message" absent "$host:$lpath"
fi
for role in host owner repository; do
  case "$role" in host) n=$host ;; owner) n=$owner ;; repository) n=$repo ;; esac
  [ "${#n}" -ge 3 ] && [ "$n" != "$project" ] || continue
  count=$({ git grep -l -w -F -e "$n" HEAD -- "$dir/" || true; } | wc -l | tr -d ' ')
  echo "      the source's $role name occurs in $count file(s) of the copy"
done

echo
if [ "$failures" = 0 ]; then echo "All checks passed."; else echo "$failures check(s) failed."; exit 1; fi
HOST_CHECK
```

## 7. Push from the host

```sh
git push
```

The maintainer pushes (an agent on the host may, with the maintainer's confirmation). Keep the
draft directory until the pull request merges (FR-012).

## 8. Finish in the container

```sh
git pull --ff-only
bazel test //... && bazel build --config=lint //...
gh pr checks                 # CI, including the secret scan, passes
```

Then commit the README roadmap update (FR-010), record the results of steps 4–6 in the pull
request (without strings), and mark it ready for review.

## After the merge (optional)

- Archive the source (FR-011). Deleting it instead loses the earlier history.
- Delete `~/import-drafts/heptapedal` (FR-012): advised, since `secrets.tsv` holds real secrets.
