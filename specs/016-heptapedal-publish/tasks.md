# Tasks: Publish heptapedal's Image and Chart, and Make Releases

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md),
[contracts/publishing.md](contracts/publishing.md), [quickstart.md](quickstart.md)

**Tests**: yes (constitution VI): both scripts get unit tests seen to fail first.

## Phase 1: Setup

- [X] T001 Open the draft pull request and ask for the go-ahead

## Phase 2: Foundational — versions and the stamped chart

- [X] T002 Write `projects/heptapedal/deploy/publish/version_test.sh` for every rule of
  contracts/publishing.md (no tags, a final tag, several tags out of order, pre-release tags ignored
  for `<next>`, a committed version above the tags, other projects' tags, malformed tags and
  versions), with `deploy/publish/BUILD.bazel`, against a stub, and see it fail
- [X] T003 Write `projects/heptapedal/deploy/publish/version.sh` until T002 passes (research R1)
- [X] T004 Write `projects/heptapedal/deploy/publish/stamp_chart_test.sh`: on the real chart the
  five values are written and nothing else differs; the source directory is untouched; a chart
  without one of the lines is refused; see it fail against a stub
- [X] T005 Write `projects/heptapedal/deploy/publish/stamp_chart.sh` until T004 passes; add
  `sources:` to `deploy/charts/heptapedal-app/Chart.yaml` (research R2)

## Phase 3: User Story 1 — every merge publishes what was tested (P1)

- [X] T006 [US1] Add `build:release` to `.bazelrc`; keep the browser half at its defaults in
  `projects/heptapedal/build/site.bzl`; run `bazel test --config=release
  //projects/heptapedal:image_test`; record sizes in research R3 (FR-012)
- [X] T007 [US1] Add the source label to the image and `image_push` to
  `projects/heptapedal/BUILD.bazel`; extend `check_image.sh` and its test for the label, test first
  (research R2)
- [X] T008 [US1] Write `.github/workflows/heptapedal-publish.yml` (research R2, R4, R5, R7); it is
  written under `projects/heptapedal/deploy/publish/workflows/`, from where the maintainer moves
  it to `.github/workflows/` and pushes (the agent's token cannot push workflow files)

## Phase 4: User Story 2 — a release is one tag (P2)

- [X] T009 [US2] Write `.github/workflows/heptapedal-release.yml` (research R4, R5); same handling
  as T008

## Phase 5: User Story 3 — documents (P3)

- [X] T010 [US3] Point `APP=remote` at the new names and the moving version in
  `projects/heptapedal/deploy/Makefile` and `helmfile.yaml.gotmpl`; add the `app-archive` target
  the TLS check uses (research R8, R9)
- [X] T011 [P] [US3] Rewrite "Trying the published artifacts" and "Cutting a release" in
  `projects/heptapedal/deploy/README.md`; update `projects/heptapedal/README.md`, `CLAUDE.md` and
  the root `README.md` (roadmap row, releases) (SC-005)

## Phase 6: User Story 4 — the TLS check (P3)

- [X] T012 [US4] Confirm in the library's source how `PGSSLMODE` is read and fix quickstart's block
  if needed (research R9)
- [X] T013 [maintainer] [US4] Paste quickstart's host block and report; the agent records the result
  in research R9 and handles a failure (SC-006)

## Phase 7: Polish

- [X] T014 `bazel test //...`, `bazel build --config=lint //...`, quickstart's first part
- [X] T015 Confirm this file matches what was done; open the issue named below; write the pull
  request description; mark it ready

Work after the merge (an issue, not a task): the environment, the first publication and its time
(SC-001), `APP=remote` from the new packages (SC-002), a pre-release tag and the refusal to replace
it (quickstart, "After the merge"): issue #30.

## Dependencies

T002–T005 before T008 and T009. T006 and T007 before T008. T010 before T013. T011 after T008–T010.
