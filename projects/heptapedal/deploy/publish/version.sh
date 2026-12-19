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

number='(0|[1-9][0-9]*)'
core="$number\\.$number\\.$number"
usage() {
  echo "usage: version.sh dev COMMITTED_VERSION COMMIT < tags | version.sh release TAG" >&2
  exit 2
}

# newer A B: true when version A (X.Y.Z) is above B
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
  dev)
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
    highest=""
    while IFS= read -r tag || [[ -n "$tag" ]]; do
      tag=${tag#refs/tags/}
      # Final releases only: a pre-release does not end the work toward its version.
      [[ "$tag" =~ ^heptapedal/v($core)$ ]] || continue
      v=${BASH_REMATCH[1]}
      if [[ -z "$highest" ]] || newer "$v" "$highest"; then highest=$v; fi
    done
    next=$committed
    if [[ -n "$highest" ]]; then
      IFS=. read -r major minor patch <<< "$highest"
      after="$major.$minor.$((patch + 1))"
      if newer "$after" "$committed"; then next=$after; fi
    fi
    short=${commit:0:7}
    echo "version=$next-dev.$short"
    echo "image_tag=sha-$short"
    # The moving names do not depend on releases, so "the latest from main" needs no tags.
    echo "moving_version=0.0.0-main"
    echo "moving_image_tag=main"
    ;;
  release)
    [[ $# -eq 2 ]] || usage
    tag=${2#refs/tags/}
    # The pre-release part is limited to what is valid both in a version and in an image tag.
    if [[ ! "$tag" =~ ^heptapedal/v($core(-[0-9A-Za-z]+(\.[0-9A-Za-z]+)*)?)$ ]]; then
      echo "'$tag' is not a release tag: want heptapedal/vX.Y.Z or heptapedal/vX.Y.Z-<pre>" >&2
      exit 1
    fi
    version=${BASH_REMATCH[1]}
    echo "version=$version"
    echo "image_tag=$version"
    if [[ "$version" == *-* ]]; then echo "prerelease=true"; else echo "prerelease=false"; fi
    ;;
  *) usage ;;
esac
