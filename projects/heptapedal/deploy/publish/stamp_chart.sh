#!/usr/bin/env bash
# Makes the copy of heptapedal's application chart that is published
# (specs/016-heptapedal-publish/contracts/publishing.md, with the frontend's image from
# specs/021-heptapedal-web-deploy/contracts/publishing.md):
#
#   stamp_chart.sh CHART_DIR OUT_DIR VERSION IMAGE_REPOSITORY IMAGE_TAG WEB_IMAGE_REPOSITORY
#
# Copies CHART_DIR to OUT_DIR (which must not exist) and writes the version, the appVersion and the
# images the chart installs: the core's and the frontend's, with the same tag (the frontend stays
# off, web.enabled). The committed chart keeps its values for the local cluster. Each line
# must be found exactly once, so a change to the chart that this script cannot follow fails here
# (and in stamp_chart_test, which runs on the real chart) instead of publishing a chart that points
# at the local image. Exits 1 on any problem.
set -euo pipefail

# --- Check the arguments -------------------------------------------------------------------------
if [[ $# -ne 6 ]]; then
  echo "usage: stamp_chart.sh CHART_DIR OUT_DIR VERSION IMAGE_REPOSITORY IMAGE_TAG WEB_IMAGE_REPOSITORY" >&2
  exit 1
fi
chart=$1 out=$2 version=$3 repository=$4 tag=$5 web_repository=$6

# A version as Helm accepts it: numbers and pre-release parts of digits without a leading zero
# (the same rule as version.sh).
number='(0|[1-9][0-9]*)'
identifier='(0|[1-9][0-9]*|[0-9]*[A-Za-z][0-9A-Za-z]*)'
if [[ ! "$version" =~ ^$number\.$number\.$number(-$identifier(\.$identifier)*)?$ ]]; then
  echo "'$version' is not a version" >&2
  exit 1
fi
if [[ ! "$repository" =~ ^[a-z0-9./_-]+$ || ! "$web_repository" =~ ^[a-z0-9./_-]+$ \
  || ! "$tag" =~ ^[0-9A-Za-z._-]+$ ]]; then
  echo "unexpected characters in the image repositories '$repository', '$web_repository' or tag '$tag'" >&2
  exit 1
fi
if [[ -e "$out" ]]; then
  echo "$out exists already" >&2
  exit 1
fi

# --- Copy the chart ------------------------------------------------------------------------------
cp -R "$chart" "$out"
chmod -R u+w "$out"

# --- Write the seven values into the copy --------------------------------------------------------

# set_line FILE NAME PATTERN NEW_LINE [BLOCK]: replace the one line matching PATTERN; with BLOCK,
# only inside the top-level block of that name.
set_line() {
  local file=$1 name=$2 pattern=$3 new=$4 block=${5:-} count
  # awk writes the edited file to FILE.new and the number of lines it replaced to stderr, which
  # becomes count. Line by line:
  #   - without BLOCK every line counts as inside; with it, each top-level key (a line starting
  #     with neither a space nor "#") starts a block, and only "BLOCK:" is the one we want;
  #   - inside it, a line matching PATTERN is replaced by NEW_LINE and counted;
  #   - every other line is copied as it is.
  count=$(awk -v pattern="$pattern" -v new="$new" -v block="$block" '
    BEGIN { inside = (block == "") }
    block != "" && /^[^ #]/ { inside = ($0 == block ":") }
    inside && $0 ~ pattern { print new; n++; next }
    { print }
    END { print n + 0 > "/dev/stderr" }
  ' "$file" 2>&1 > "$file.new")
  # Zero lines means the chart changed shape; two means the value is ambiguous. Either way, stop.
  if [[ "$count" != 1 ]]; then
    echo "$(basename "$file"): want exactly one line for $name, found $count" >&2
    exit 1
  fi
  mv "$file.new" "$file"
}

# The version and appVersion in Chart.yaml; the image the chart installs in values.yaml.
set_line "$out/Chart.yaml" version '^version: ' "version: $version"
set_line "$out/Chart.yaml" appVersion '^appVersion: ' "appVersion: \"$tag\""
set_line "$out/values.yaml" image.repository '^  repository: ' "  repository: $repository" image
set_line "$out/values.yaml" image.tag '^  tag: ' "  tag: \"$tag\"" image
set_line "$out/values.yaml" image.pullPolicy '^  pullPolicy: ' "  pullPolicy: IfNotPresent" image
# The frontend's, under web: (its image keys are the block's only lines indented by four).
set_line "$out/values.yaml" web.image.repository '^    repository: ' "    repository: $web_repository" web
set_line "$out/values.yaml" web.image.tag '^    tag: ' "    tag: \"$tag\"" web
set_line "$out/values.yaml" web.image.pullPolicy '^    pullPolicy: ' "    pullPolicy: IfNotPresent" web
