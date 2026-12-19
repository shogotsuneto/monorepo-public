#!/usr/bin/env bash
# Makes the copy of heptapedal's application chart that is published
# (specs/016-heptapedal-publish/contracts/publishing.md):
#
#   stamp_chart.sh CHART_DIR OUT_DIR VERSION IMAGE_REPOSITORY IMAGE_TAG
#
# Copies CHART_DIR to OUT_DIR (which must not exist) and writes the version, the appVersion and the
# image the chart installs. The committed chart keeps its values for the local cluster. Each line
# must be found exactly once, so a change to the chart that this script cannot follow fails here
# (and in stamp_chart_test, which runs on the real chart) instead of publishing a chart that points
# at the local image. Exits 1 on any problem.
set -euo pipefail
if [[ $# -ne 5 ]]; then
  echo "usage: stamp_chart.sh CHART_DIR OUT_DIR VERSION IMAGE_REPOSITORY IMAGE_TAG" >&2
  exit 1
fi
chart=$1 out=$2 version=$3 repository=$4 tag=$5

if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$ ]]; then
  echo "'$version' is not a version" >&2
  exit 1
fi
if [[ ! "$repository" =~ ^[a-z0-9./_-]+$ || ! "$tag" =~ ^[0-9A-Za-z._-]+$ ]]; then
  echo "unexpected characters in the image repository '$repository' or tag '$tag'" >&2
  exit 1
fi
if [[ -e "$out" ]]; then
  echo "$out exists already" >&2
  exit 1
fi
cp -R "$chart" "$out"
chmod -R u+w "$out"

# set_line FILE NAME PATTERN NEW_LINE [BLOCK]: replace the one line matching PATTERN; with BLOCK,
# only inside the top-level block of that name.
set_line() {
  local file=$1 name=$2 pattern=$3 new=$4 block=${5:-} count
  count=$(awk -v pattern="$pattern" -v new="$new" -v block="$block" '
    BEGIN { inside = (block == "") }
    block != "" && /^[^ #]/ { inside = ($0 == block ":") }
    inside && $0 ~ pattern { print new; n++; next }
    { print }
    END { print n + 0 > "/dev/stderr" }
  ' "$file" 2>&1 > "$file.new")
  if [[ "$count" != 1 ]]; then
    echo "$(basename "$file"): want exactly one line for $name, found $count" >&2
    exit 1
  fi
  mv "$file.new" "$file"
}
set_line "$out/Chart.yaml" version '^version: ' "version: $version"
set_line "$out/Chart.yaml" appVersion '^appVersion: ' "appVersion: \"$tag\""
set_line "$out/values.yaml" image.repository '^  repository: ' "  repository: $repository" image
set_line "$out/values.yaml" image.tag '^  tag: ' "  tag: \"$tag\"" image
set_line "$out/values.yaml" image.pullPolicy '^  pullPolicy: ' "  pullPolicy: IfNotPresent" image
