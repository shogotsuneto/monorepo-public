#!/usr/bin/env bash
# Checks that mutation testing's scope stays in step with the Cargo workspace
# (specs/020-mutation-testing/research.md, R5, R7):
#   - every workspace member under projects/ is either excluded in .cargo/mutants.toml
#     (exclude_globs "<dir>/**") or has a unit test (#[test] or #[tokio::test]) under its directory;
#   - every path named in exclude_globs exists;
#   - .mise.toml pins cargo-mutants, and .gitignore ignores mutants.out/.
#
# Tagged `local` and `external` in BUILD.bazel: it reads the sources of every crate, which live in
# packages with their own BUILD files and so cannot be declared as data. Like
# //tools/repo:repo_spec_refs_test (specs/001-decision-records/research.md, R4), it finds the
# checkout through the MODULE.bazel symlink and runs outside the sandbox, never cached.
set -euo pipefail
set -f  # the lists hold glob patterns such as tools/**: never expand them

module_bazel=$1  # the root MODULE.bazel, used only to locate the root
root=$(cd "$(dirname "$(realpath "$module_bazel")")" && pwd)
cd "$root"

failures=0
fail() {
  echo "FAIL: $*" >&2
  failures=$((failures + 1))
}

# --- The two lists: workspace members under projects/, and the excluded paths ---
members=$(sed -n '/^members *= *\[/,/^\]/p' Cargo.toml | sed -n 's/^ *"\(projects\/[^"]*\)".*/\1/p')
[ -n "$members" ] || fail "no workspace member under projects/ found in Cargo.toml"

config=.cargo/mutants.toml
if [ -f "$config" ]; then
  globs=$(sed -n '/^exclude_globs *= *\[/,/^\]/p' "$config" | sed -n 's/^ *"\([^"]*\)".*/\1/p')
else
  fail "$config does not exist"
  globs=""
fi

# --- Each member: excluded, or tested ---
for member in $members; do
  if printf '%s\n' "$globs" | grep -qxF "$member/**"; then
    continue
  fi
  if ! grep -rqE '#\[(tokio::)?test' "$member"; then
    fail "$member has no unit test and is not excluded: add \"$member/**\" to exclude_globs in $config, or a test"
  fi
done

# --- Each excluded path exists ---
for glob in $globs; do
  path=${glob%/\*\*}
  [ -e "$path" ] || fail "exclude_globs names $glob, but $path does not exist"
done

# --- The pin and the ignore rule ---
grep -qE '^"cargo:cargo-mutants" *= *"[^"]+"' .mise.toml \
  || fail ".mise.toml does not pin \"cargo:cargo-mutants\""
grep -qxF '/mutants.out/' .gitignore \
  || fail ".gitignore does not ignore /mutants.out/"

if ((failures > 0)); then
  exit 1
fi
echo "OK: $(printf '%s\n' $members | wc -l | tr -d ' ') members, $(printf '%s\n' $globs | wc -l | tr -d ' ') exclusions"
