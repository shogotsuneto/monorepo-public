#!/usr/bin/env bash
# Computes what heptapedal's publishing workflows publish under
# (specs/016-heptapedal-publish/contracts/publishing.md; why tags decide: research.md, R1).
#
#   version.sh dev COMMITTED_VERSION COMMIT < tags    after a merge to main
#   version.sh release TAG                            after a release tag
#
# dev reads the repository's tag names, one per line, and prints the development version: the patch
# after the highest release tag heptapedal/vX.Y.Z, or the chart's committed version if that is
# higher. release prints the version a tag names. Output is key=value lines. Exits 1 on a tag or
# version of another form, 2 on wrong usage.
set -euo pipefail

# --- Patterns and helpers ------------------------------------------------------------------------

# X.Y.Z: numbers without leading zeros.
number='(0|[1-9][0-9]*)'
core="$number\\.$number\\.$number"
# One dot-separated part of a pre-release: digits only without a leading zero, or letters and
# digits with at least one letter (semantic versioning; Helm refuses "01"). No "-" or "+", which
# some registries refuse in an image tag.
identifier='(0|[1-9][0-9]*|[0-9]*[A-Za-z][0-9A-Za-z]*)'

usage() {
  echo "usage: version.sh dev COMMITTED_VERSION COMMIT < tags | version.sh release TAG" >&2
  exit 2
}

# newer A B: true when version A (X.Y.Z) is above B, comparing numbers, not text.
newer() {
  local a b i
  IFS=. read -r -a a <<< "$1"
  IFS=. read -r -a b <<< "$2"
  for i in 0 1 2; do
    if ((a[i] > b[i])); then return 0; fi
    if ((a[i] < b[i])); then return 1; fi
  done
  return 1
}

case "${1:-}" in
  # --- dev: after a merge to main -----------------------------------------------------------------
  dev)
    # Check the arguments.
    [[ $# -eq 3 ]] || usage
    committed=$2 commit=$3
    if [[ ! "$committed" =~ ^$core$ ]]; then
      echo "the chart's committed version '$committed' is not a version X.Y.Z" >&2
      exit 1
    fi
    if [[ ! "$commit" =~ ^[0-9a-f]{7,}$ ]]; then
      echo "commit '$commit' is not at least 7 hexadecimal characters" >&2
      exit 1
    fi

    # Find the highest final release among the tags on stdin.
    highest=""
    while IFS= read -r tag || [[ -n "$tag" ]]; do
      tag=${tag#refs/tags/}
      # Final releases only: a pre-release does not end the work toward its version.
      [[ "$tag" =~ ^heptapedal/v($core)$ ]] || continue
      v=${BASH_REMATCH[1]}
      if [[ -z "$highest" ]] || newer "$v" "$highest"; then highest=$v; fi
    done

    # The next version: the patch after that release, unless the committed version is higher.
    next=$committed
    if [[ -n "$highest" ]]; then
      IFS=. read -r major minor patch <<< "$highest"
      after="$major.$minor.$((patch + 1))"
      if newer "$after" "$committed"; then next=$after; fi
    fi

    # Print the names. "g" keeps the commit part from being all digits: one starting with 0
    # would not be a valid version.
    short=${commit:0:7}
    echo "version=$next-dev.g$short"
    echo "image_tag=sha-$short"
    # The moving names do not depend on releases, so "the latest from main" needs no tags.
    echo "moving_version=0.0.0-main"
    echo "moving_image_tag=main"
    ;;

  # --- release: after a release tag --------------------------------------------------------------
  release)
    # Take the version out of the tag, refusing any other form.
    [[ $# -eq 2 ]] || usage
    tag=${2#refs/tags/}
    if [[ ! "$tag" =~ ^heptapedal/v($core(-$identifier(\.$identifier)*)?)$ ]]; then
      echo "'$tag' is not a release tag: want heptapedal/vX.Y.Z or heptapedal/vX.Y.Z-<pre>" >&2
      exit 1
    fi
    version=${BASH_REMATCH[1]}

    # Print the names; a version with a pre-release part makes a pre-release.
    echo "version=$version"
    echo "image_tag=$version"
    if [[ "$version" == *-* ]]; then echo "prerelease=true"; else echo "prerelease=false"; fi
    ;;

  *) usage ;;
esac
