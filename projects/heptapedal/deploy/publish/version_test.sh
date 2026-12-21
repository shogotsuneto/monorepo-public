#!/usr/bin/env bash
# Tests version.sh against specs/016-heptapedal-publish/contracts/publishing.md.
set -uo pipefail

# --- Arguments and the helper that runs one case --------------------------------------------------
version=$1  # path to version.sh
failures=0

# expect NAME WANT_EXIT WANT_OUTPUT_PART TAGS -- ARGS...
expect() {
  local name=$1 want_code=$2 want=$3 tags=$4 out code
  shift 4
  out=$(printf '%s' "$tags" | bash "$version" "$@" 2>&1)
  code=$?
  if [[ $code -ne $want_code || "$out" != *"$want"* ]]; then
    echo "FAIL [$name]: exit $code, want $want_code with '$want'; output:"$'\n'"$out" >&2
    failures=$((failures + 1))
  else
    echo "ok   [$name]"
  fi
}
c=abc1234def5678

# --- dev: the development version and the image tags ----------------------------------------------
expect "no tags: the committed version" 0 "version=0.3.7-dev.gabc1234" "" dev 0.3.7 $c
expect "the image tag names the commit" 0 "image_tag=sha-abc1234" "" dev 0.3.7 $c
expect "the moving names" 0 $'moving_version=0.0.0-main\nmoving_image_tag=main' "" dev 0.3.7 $c
expect "after a release: the next patch" 0 "version=0.3.8-dev.gabc1234" $'heptapedal/v0.3.7\n' dev 0.3.7 $c
expect "the highest tag, whatever the order" 0 "version=0.10.1-dev.gabc1234" \
  $'heptapedal/v0.9.3\nheptapedal/v0.10.0\nheptapedal/v0.3.7\n' dev 0.3.7 $c
expect "numbers, not text: 1.0.0 is above 0.10.0" 0 "version=1.0.1-dev.gabc1234" \
  $'heptapedal/v1.0.0\nheptapedal/v0.10.0\n' dev 0.3.7 $c
expect "pre-release tags do not move the next version" 0 "version=0.3.8-dev.gabc1234" \
  $'heptapedal/v0.3.7\nheptapedal/v0.4.0-rc.1\n' dev 0.3.7 $c
expect "a committed version above the tags" 0 "version=0.4.0-dev.gabc1234" \
  $'heptapedal/v0.3.7\n' dev 0.4.0 $c
expect "a committed version equal to the highest tag" 0 "version=0.3.8-dev.gabc1234" \
  $'heptapedal/v0.3.7\n' dev 0.3.7 $c
expect "other tags are ignored" 0 "version=0.3.8-dev.gabc1234" \
  $'talknavi/v9.0.0\nv8.0.0\nheptapedal/v0.3.7\nheptapedal/v0.3.7^{}\nheptapedal/vnext\n' dev 0.3.7 $c
expect "full ref names are accepted" 0 "version=0.3.8-dev.gabc1234" \
  $'refs/tags/heptapedal/v0.3.7\n' dev 0.3.7 $c
# A pre-release part that is all digits may not start with 0 (semantic versioning; Helm refuses it),
# so the commit is written after a letter.
expect "a commit starting with digits and 0" 0 $'version=0.3.7-dev.g0123456\nimage_tag=sha-0123456' \
  "" dev 0.3.7 0123456789abcdef
# --- dev: wrong arguments are refused -------------------------------------------------------------
expect "a malformed committed version" 1 "not a version" "" dev 0.3 $c
expect "a commit that is too short" 1 "commit" "" dev 0.3.7 abc12
expect "a commit that is not hexadecimal" 1 "commit" "" dev 0.3.7 zzzzzzzzzz

# --- release: the version a tag names, and tags of other forms ------------------------------------
expect "a release" 0 $'version=0.3.7\nimage_tag=0.3.7\nprerelease=false' "" release heptapedal/v0.3.7
expect "a pre-release" 0 $'version=0.4.0-rc.1\nimage_tag=0.4.0-rc.1\nprerelease=true' "" release heptapedal/v0.4.0-rc.1
expect "a release from a full ref name" 0 "version=1.2.3" "" release refs/tags/heptapedal/v1.2.3
expect "a tag without the project" 1 "not a release tag" "" release v0.3.7
expect "a tag of another project" 1 "not a release tag" "" release talknavi/v0.3.7
expect "a tag with two numbers" 1 "not a release tag" "" release heptapedal/v0.3
expect "a tag with a leading zero" 1 "not a release tag" "" release heptapedal/v0.03.7
expect "a tag with an empty pre-release" 1 "not a release tag" "" release heptapedal/v0.3.7-
expect "a pre-release number with a leading zero" 1 "not a release tag" "" release heptapedal/v0.3.7-rc.01
expect "a pre-release of digits with a leading zero" 1 "not a release tag" "" release heptapedal/v0.3.7-01
expect "a pre-release part of digits without a leading zero" 0 "version=0.3.7-rc.10" "" release heptapedal/v0.3.7-rc.10
expect "a pre-release part with a letter after 0" 0 "version=0.3.7-0a" "" release heptapedal/v0.3.7-0a
expect "a tag with characters a registry refuses" 1 "not a release tag" "" release 'heptapedal/v0.3.7-rc+1'
# --- Usage ----------------------------------------------------------------------------------------
expect "no mode" 2 "usage" ""
expect "an unknown mode" 2 "usage" "" publish x

# --- Result ---------------------------------------------------------------------------------------
if [[ $failures -gt 0 ]]; then
  echo "$failures case(s) failed" >&2
  exit 1
fi
