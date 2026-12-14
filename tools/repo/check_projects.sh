#!/usr/bin/env bash
# The tool: checks the projects under ROOT/projects/ (specs/005-import-procedure,
# contracts/origin-record.md):
#   - every project directory has a complete ORIGIN record;
#   - (marks and the README list: see below)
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
  local source="" commit="" imported="" history=""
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

if ((problems > 0)); then
  echo "FAIL: $problems problem(s) in projects/" >&2
  exit 1
fi
echo "OK: $(printf '%s' "$projects" | grep -c . || true) project(s) checked"
