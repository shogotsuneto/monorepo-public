# Tasks: Build heptapedal's Application Image with Bazel

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md),
[contracts/image.md](contracts/image.md), [quickstart.md](quickstart.md)

**Tests**: yes (constitution VI): check scripts get unit tests seen to fail first.

## Phase 1: Setup

- [X] T001 Allow `gcr.io` in `.devcontainer/init-firewall.sh` and name it in `README.md` (done with
  the maintainer, who recreated the container)
- [X] T002 Open the draft pull request and ask for the go-ahead
- [X] T003 Add rules_oci, rules_pkg and the base image (`oci.pull`, by digest, two platforms) to
  `MODULE.bazel` (research R1, R2)

## Phase 2: Foundational — the sqlx command

- [X] T004 Extend the version check in `tools/repo/` (`check_wasm_lockfile.sh`, which reads both lockfiles) so that `sqlx-cli` must be at `sqlx`'s version
  in `Cargo.lock`: unit test cases first, seen to fail (research R3)
- [X] T005 Add `tools/sqlx/` (`Cargo.toml`, `src/main.rs`, `BUILD.bazel`), the workspace member and
  dependency in the root `Cargo.toml`, the manifest in `MODULE.bazel`; run `tools/repo/repin.sh`;
  commit the lockfiles

## Phase 3: User Story 1 — the image is made from what the tests ran (P1)

**Independent Test**: quickstart, "In the agent container or CI".

- [X] T006 [US1] Write `projects/heptapedal/build/check_image_test.sh` with fixtures for every line
  of contracts/image.md (missing file, wrong mode, wrong user, port, setting, command; site names not
  matching `hash.txt`), run against a stub `check_image.sh`, and see it fail
- [X] T007 [US1] Write `projects/heptapedal/build/check_image.sh`: reads an OCI layout, unpacks its
  layers, checks contracts/image.md, reuses `check_site.sh`, and starts the three programs with the
  image's loader and libraries (research R5); T006 passes
- [X] T008 [P] [US1] Add `projects/heptapedal/build/opt.bzl` (`opt_files`, research R4) and the
  `migrations` filegroup in `projects/heptapedal/crates/agent-auth/BUILD.bazel`
- [X] T009 [US1] Add `image`, `image_load` and `image_test` to `projects/heptapedal/BUILD.bazel`
  (contracts/image.md)
- [X] T010 [US1] Break and revert, one at a time, as in quickstart step 2; record the results
- [X] T011 [US1] Measure `bazel test //...` from a clean cache and after a one-line change; record in
  research.md

## Phase 4: User Story 2 — the local cluster (P1)

**Independent Test**: the host check.

- [X] T012 [US2] Add `projects/heptapedal/deploy/builder/Dockerfile` (Debian 13, C toolchain,
  bazelisk at the repository's Bazel version) and `deploy/build-image.sh`, which the Makefile calls
  on both systems (research R6)
- [X] T013 [US2] Rewrite the application part of `images` in `projects/heptapedal/deploy/Makefile`:
  Bazel directly on Linux, in the builder container on macOS; copy the archive to an ignored
  directory; `kind load image-archive`; restart the deployments if they exist (research R9). Options
  for published artifacts unchanged (FR-007)
- [X] T014 [US2] Remove `projects/heptapedal/docker/app/` and `projects/heptapedal/.dockerignore`;
  ignore the archive directory (FR-008)
- [ ] T015 [maintainer] [US2] Paste the host blocks of quickstart.md on macOS and report; the agent
  fixes what it finds (SC-002, SC-003)

## Phase 5: User Story 3 — documents (P2)

- [X] T016 [P] [US3] Update `projects/heptapedal/deploy/README.md`, `README.md` and `CLAUDE.md`, the
  comments in the app chart's values and migrate jobs, and the Makefile's header: how the image is
  built, the builder on macOS; remove the "not available from this repository" notes (SC-005)
- [X] T017 [P] [US3] Update the roadmap row in the root `README.md` and the layout if it lists tools

## Phase 6: Polish

- [ ] T018 Run quickstart's first part; `bazel build --config=lint //...`; check pointer comments
- [ ] T019 Confirm this file matches what was done; open the issue named below; write the pull
  request description; mark it ready

Work after the merge (an issue, not a task): CI time of an ordinary pull request with `main`'s cache
(SC-004).

## Dependencies

T003 → T005 → T009; T006 → T007 → T009; T008 → T009; T009 → T010, T011, T013; T012 → T013 → T015.
