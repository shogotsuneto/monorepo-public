#!/usr/bin/env bash
# The tool: checks the projects under ROOT/projects/ (specs/005-import-procedure,
# contracts/origin-record.md):
#   - every project directory has a complete ORIGIN record, with well-formed replaced/renamed/excluded
#     lines (specs/007-import-replacement, contracts/origin-record.md); they record the import commit
#     and are not compared with the project's files, which change after the import;
#   - the `projects/<name>` lines in .bazelignore (projects not yet integrated) name whole, existing
#     project directories;
#   - the list between the not-yet-integrated markers in README.md names those projects, and the
#     projects Bazel loads but that are only half integrated, whose entries say what is missing
#     (specs/009-heptapedal-bazel-build, contracts/not-yet-integrated-list.md); both with the import
#     dates of their ORIGIN records.
#
#   check_projects.sh ROOT
#
# Prints one line per problem, naming the project, and exits 1 if there is any. Compatible with
# macOS bash 3.2: it may run on the host too.
set -euo pipefail

if [[ $# -ne 1 || ! -d "$1" ]]; then
  echo "usage: check_projects.sh ROOT (ROOT must be a directory)" >&2
  exit 2
fi
root=$1
problems=0
problem() {
  echo "$*"
  problems=$((problems + 1))
}

private_source="not recorded: private source"
created_here="created in this repository"
archived="in the source repository, archived"
not_readable="not readable here"

# check_origin NAME: items 1 and 2 of the contract
check_origin() {
  local name=$1 file="$root/projects/$1/ORIGIN" line key value seen=" "
  local source="" commit="" imported="" history="" diffs="" path
  local p="projects/$name: ORIGIN:"
  if [[ ! -f "$file" ]]; then
    problem "projects/$name: no ORIGIN (contracts/origin-record.md)"
    return
  fi
  while IFS= read -r line || [[ -n "$line" ]]; do
    # Empty lines and comments are ignored
    [[ -z "${line//[[:space:]]/}" || "$line" =~ ^[[:space:]]*# ]] && continue
    if [[ ! "$line" =~ ^([a-z]+):[[:space:]]*(.*)$ ]]; then
      problem "$p malformed line '$line'"
      continue
    fi
    key=${BASH_REMATCH[1]}
    value=${BASH_REMATCH[2]}
    value=${value%"${value##*[![:space:]]}"} # trailing spaces
    case "$key" in
      source | commit | imported | history) ;;
      replaced | renamed | excluded)
        # Repeatable: one line per path (specs/007-import-replacement, contracts/origin-record.md)
        [[ "$seen" == *" $key "* ]] || seen="$seen$key "
        if [[ -z "$value" ]]; then
          problem "$p empty '$key'"
        elif grep -qxF -- "$key: $value" <<< "$diffs"; then
          problem "$p repeated '$key: $value'"
        else
          diffs="$diffs$key: $value"$'\n'
        fi
        continue
        ;;
      *) problem "$p unknown key '$key'"; continue ;;
    esac
    if [[ "$seen" == *" $key "* ]]; then
      problem "$p repeated '$key'"
      continue
    fi
    seen="$seen$key "
    if [[ -z "$value" ]]; then
      problem "$p empty '$key'"
      continue
    fi
    case "$key" in
      source) source=$value ;;
      commit) commit=$value ;;
      imported) imported=$value ;;
      history) history=$value ;;
    esac
  done < "$file"

  if [[ "$source" == "$created_here" ]]; then
    [[ "$seen" == " source " ]] || problem "$p '$created_here' takes no other keys"
    return
  fi
  for key in source commit imported history; do
    [[ "$seen" == *" $key "* ]] || problem "$p missing '$key'"
  done
  if [[ -n "$commit" && ! "$commit" =~ ^([0-9a-f]{40}|[0-9a-f]{64})$ ]]; then
    problem "$p 'commit' must be a full ID (40 or 64 lowercase hex digits), not '$commit'"
  fi
  if [[ -n "$imported" && ! "$imported" =~ ^[0-9]{4}-[0-9]{2}-[0-9]{2}$ ]]; then
    problem "$p 'imported' must be YYYY-MM-DD, not '$imported'"
  fi
  if [[ -n "$history" && "$history" != "$archived" && "$history" != "$not_readable" ]]; then
    problem "$p 'history' must be '$archived' or '$not_readable', not '$history'"
  fi
  if [[ "$source" == "$private_source" && "$history" == "$archived" ]]; then
    problem "$p a private source cannot be '$archived'"
  fi
  # The differences: paths inside the project; replaced and renamed never name ORIGIN
  while IFS= read -r line; do
    [[ -n "$line" ]] || continue
    key=${line%%: *}
    path=${line#*: }
    if [[ "/$path/" == *//* || "/$path/" == */../* || "/$path/" == */./* ]]; then
      problem "$p '$key: $path' is not a path inside the project"
    elif [[ "$key" != excluded && "$path" == ORIGIN ]]; then
      problem "$p '$key: $path' names the record itself"
    fi
  done <<< "$diffs"
  # Remembered for the README dates (item 5)
  eval "imported_$(printf '%s' "$name" | tr -c 'a-z0-9\n' _)=\$imported"
}

projects=""
for dir in "$root"/projects/*/; do
  [[ -d "$dir" ]] || continue # no project: the glob stays unexpanded
  name=$(basename "$dir")
  projects="$projects$name"$'\n'
  check_origin "$name"
done

# Item 3: the marks in .bazelignore
marked=""
if [[ -f "$root/.bazelignore" ]]; then
  while IFS= read -r line || [[ -n "$line" ]]; do
    line=${line%"${line##*[![:space:]]}"}
    [[ "$line" == projects/* ]] || continue
    if [[ ! "$line" =~ ^projects/([^/]+)/?$ ]]; then
      problem "$line: .bazelignore may name only whole project directories under projects/"
      continue
    fi
    name=${BASH_REMATCH[1]}
    if [[ ! -d "$root/projects/$name" ]]; then
      problem "projects/$name: marked in .bazelignore but does not exist"
      continue
    fi
    marked="$marked$name"$'\n'
  done < "$root/.bazelignore"
fi

# Items 4 and 5: the README list
start='<!-- not-yet-integrated:start -->'
end='<!-- not-yet-integrated:end -->'
listed=""   # every listed project
half=""     # those whose entry says what is missing
readme="$root/README.md"
n_start=$(grep -cxF -- "$start" "$readme" 2> /dev/null || true)
n_end=$(grep -cxF -- "$end" "$readme" 2> /dev/null || true)
if [[ "$n_start" != 1 || "$n_end" != 1 ]]; then
  problem "README.md: the not-yet-integrated list needs exactly one '$start' and one '$end' line"
else
  in_list=0
  while IFS= read -r line || [[ -n "$line" ]]; do
    if [[ "$line" == "$start" ]]; then in_list=1; continue; fi
    if [[ "$line" == "$end" ]]; then
      [[ $in_list == 1 ]] || problem "README.md: the not-yet-integrated list ends before it starts"
      break
    fi
    [[ $in_list == 1 && -n "${line//[[:space:]]/}" ]] || continue
    if [[ ! "$line" =~ ^-\ \`projects/([^/\`]+)/\`:\ imported\ ([0-9]{4}-[0-9]{2}-[0-9]{2})(\;\ missing:\ .*[^[:space:]].*)?$ ]]; then
      problem "README.md: malformed entry in the not-yet-integrated list: '$line'"
      continue
    fi
    name=${BASH_REMATCH[1]}
    date=${BASH_REMATCH[2]}
    if grep -qxF -- "$name" <<< "$listed"; then
      problem "projects/$name: listed more than once in README.md"
      continue
    fi
    listed="$listed$name"$'\n'
    [[ -z "${BASH_REMATCH[3]:-}" ]] || half="$half$name"$'\n'
    if [[ ! -d "$root/projects/$name" ]]; then
      problem "projects/$name: listed in README.md but does not exist"
      continue
    fi
    var="imported_$(printf '%s' "$name" | tr -c 'a-z0-9\n' _)"
    recorded=${!var:-}
    if [[ -n "$recorded" && "$recorded" != "$date" ]]; then
      problem "projects/$name: README.md says imported $date, ORIGIN says $recorded"
    fi
  done < "$readme"
fi
while IFS= read -r name; do
  [[ -n "$name" ]] || continue
  grep -qxF -- "$name" <<< "$listed" \
    || problem "projects/$name: marked in .bazelignore but not listed in README.md"
done <<< "$marked"
while IFS= read -r name; do
  [[ -n "$name" ]] || continue
  [[ -d "$root/projects/$name" ]] || continue # reported above
  if grep -qxF -- "$name" <<< "$marked"; then
    if grep -qxF -- "$name" <<< "$half"; then
      problem "projects/$name: marked in .bazelignore, so its README.md entry must not say what is missing"
    fi
  elif ! grep -qxF -- "$name" <<< "$half"; then
    problem "projects/$name: Bazel loads it, so its README.md entry must say what is missing"
  fi
done <<< "$listed"

if ((problems > 0)); then
  echo "FAIL: $problems problem(s) in projects/" >&2
  exit 1
fi
echo "OK: $(printf '%s' "$projects" | grep -c . || true) project(s) checked"
