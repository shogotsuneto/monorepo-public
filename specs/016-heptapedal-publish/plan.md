# Implementation Plan: Publish heptapedal's Image and Chart, and Make Releases

**Branch**: `feature/016-heptapedal-publish` | **Date**: 2026-12-19 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/016-heptapedal-publish/spec.md`

## Summary

Two workflows, on `main` and on tags `heptapedal/v*`, publish the application image and its chart to
GitHub's container registry under new, private package names. Both build with a `release`
configuration (link-time optimization for the server programs), run `image_test` on that build, push
the image with a Bazel target (`oci_push`) and the chart with `helm`. Everything that decides
something lives in two scripts with unit tests: one computes versions from the tags, the other
writes the version and the image reference into a copy of the chart. The workflows only call them.
The local cluster's option for published artifacts points at the new names. The TLS check is one
paste-in block the maintainer runs with the locally built image, before the merge.

## Technical Context

**Language/Version**: Bash, GitHub Actions YAML, Starlark (Bazel 9.3.3), Make

**Primary Dependencies**: rules_oci 2.3.5 (`oci_push`, already a dependency); on the runner: `helm`,
`docker` and `gh` as GitHub's image provides them

**Storage**: N/A

**Testing**: `bazel test //...` (unit tests of the two scripts; the push target builds); the
workflows themselves can only run after the merge

**Target Platform**: GitHub-hosted runners (Linux x86-64); published image: `linux/amd64`

**Project Type**: CI workflows and release tooling

**Performance Goals**: SC-001 (a development version within 15 minutes of a merge)

**Constraints**: nothing a pull request triggers may publish (constitution IV); no stored secret;
workflow files are pushed by a person; the agent container has no `helm` or `docker`

**Scale/Scope**: two workflow files, two scripts with tests, one Bazel target, one configuration,
documents

## Constitution Check

- **I. Bazel decides**: the image that is published is the Bazel target, pushed by a Bazel target.
  The chart is packaged by `helm`, the tool that defines the format; what goes into it is decided by
  a tested script.
- **II. One version**: no new dependency. `helm`, `docker` and `gh` on the runner are not pinned
  (research R6).
- **III. Projects are separate**: scripts and the push target live in `projects/heptapedal/`; the
  workflows are named after the project and filter on its paths and its tag prefix.
- **IV. Public**: the workflows run on `main` and on release tags only, with `packages: write` (and
  `contents: write` for the release page) declared per job, and name an environment the maintainer
  limits to `main` and the release tags. `ci.yml` is not changed and keeps `contents: read`. The
  packages are private by the maintainer's choice; nothing in the design depends on that.
- **V. No generated code**: the stamped chart is made in the run and not committed.
- **VI. Test first**: both scripts get unit tests seen to fail first.
- **Development workflow**: no bot pull request is introduced (spec, Clarifications).
- **Roles**: manual work is listed in the spec and named with the go-ahead.

No deviation.

## Project Structure

```text
.bazelrc                                  # build:release (LTO, one codegen unit)
.github/workflows/heptapedal-publish.yml  # main: development versions   (pushed by a person)
.github/workflows/heptapedal-release.yml  # tags heptapedal/v*: releases (pushed by a person)
projects/heptapedal/
├── BUILD.bazel                           # image_push; the image's source label
├── build/site.bzl                        # the browser half keeps its own optimization (R3)
├── deploy/publish/version.sh (+ test)    # versions from tags
├── deploy/publish/stamp_chart.sh (+ test)# a copy of the chart at a version, pointing at an image
├── deploy/publish/BUILD.bazel
├── deploy/charts/heptapedal-app/Chart.yaml  # sources: the repository (links the package)
├── deploy/Makefile, helmfile.yaml.gotmpl # APP=remote: the new names and the moving version
└── deploy/README.md, README.md, CLAUDE.md
README.md                                 # roadmap row, releases
```

**Structure Decision**: logic in scripts under `deploy/publish/`, tested by Bazel; workflows thin.

## Complexity Tracking

None.
